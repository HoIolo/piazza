import assert from 'node:assert/strict'
import { test } from 'node:test'
import { createMetrics } from './evolution-metrics.mjs'

function fixture(prompt = '检查测试是否通过') {
  let clock = 300
  const metrics = createMetrics({ now: () => (clock += 45) })
  metrics.start({ prompt, model: 'private/model-id' })
  const start = (toolCallId, command, toolName = 'bash') => {
    metrics.event({ type: 'tool_execution_start', toolCallId, toolName, args: { command } })
  }
  const end = (toolCallId, exit, toolName = 'bash', isError = false) => {
    metrics.event({
      type: 'tool_execution_end', toolCallId, toolName, isError, durationMs: 8.4,
      result: {
        structuredContent: { exit_code: exit, output: 'private output' },
        content: [{ type: 'text', text: 'all tests passed' }, { type: 'image', data: 'private image' }],
      },
    })
  }
  const message = (stopReason, usage) => metrics.event({
    type: 'message_end', message: { role: 'assistant', stopReason, usage, content: 'private assistant' },
  })
  return { ...metrics, startTool: start, endTool: end, message }
}

test('only tracks counters and sanitized evidence, never rescans history or model text', () => {
  const m = fixture('我感觉不是字号的问题，是字体渲染的问题。private prompt')
  m.message('toolUse', { input: 80, output: 40, cacheRead: 100, cacheWrite: 20, reasoning: 22 })
  m.startTool('private-id', 'cargo test --manifest-path private/Cargo.toml', 'powershell')
  m.startTool('b', 'private args', 'mcp__private_account__private_name')
  m.endTool('b', 0, 'mcp__private_account__private_name')
  m.endTool('private-id', 0, 'powershell')
  m.startTool('c', 'cargo test --manifest-path private/Cargo.toml')
  m.endTool('c', 0)
  m.message('stop', { input: 5, output: 17, cacheRead: 4, cacheWrite: 1 })
  const messages = [{ get role() { throw Error('must not read older messages') } }, { role: 'assistant', stopReason: 'stop' }]
  const result = m.finish({ type: 'agent_end', messages })
  assert.deepEqual(result, {
    durationMs: 45, modelCalls: 2, toolCalls: 3, toolErrors: 0, toolDurationMs: 24,
    tools: { powershell: 1, mcp: 1, bash: 1 },
    inputTokens: 85, outputTokens: 57, cacheRead: 104, cacheWrite: 21,
    correction: true, recovered: false, outcome: 'verified',
    evidence: ['powershell', 'bash'].map(tool => ({ tool, kind: 'test', runner: 'cargo', status: 'passed' })),
  })
  assert.doesNotMatch(JSON.stringify(result), /private|Cargo.toml|all tests/)
  assert.equal(m.finish(), null)
})

test('only paired shell checks with structured zero exit codes constitute verification', () => {
  for (const [command, tool, code] of [
    ['npm test', 'mcp__shell__bash', 0], ['npm test', 'bash', undefined], ['npm test', 'exec_command', 0],
    ['npm test', 'bash', '0'], ['echo npm test', 'bash', 0],
    ['npm test || true', 'bash', 0], ['cargo test --no-run', 'bash', 0],
    ['npm run lint | Select-Object -First 1', 'powershell', 0],
    ['npm test\nexit 0', 'powershell', 0], ['python -m pytest --collect-only', 'bash', 0],
    ['npm test -- --listTests', 'bash', 0], ['node --test --help', 'bash', 0],
  ]) {
    const m = fixture()
    m.startTool('1', command, tool)
    m.endTool('1', code, tool)
    const r = m.finish()
    assert.equal(r.outcome, 'unknown', command)
    assert.deepEqual(r.evidence, [])
  }
})

test('recovery requires the same check, and an unverified follow-up write invalidates it', () => {
  for (const [cmd, state] of [['npm test', 'verified'], ['npm run build', 'failed']]) {
    const m = fixture()
    m.startTool('a', 'npm test')
    m.endTool('a', 1)
    m.startTool('b', cmd)
    m.endTool('b', 0)
    const r = m.finish()
    assert.equal(r.outcome, state)
    assert.equal(r.recovered, state === 'verified')
    assert.equal(r.toolErrors, 1)
    assert.deepEqual(r.evidence.map(e => e.status), ['failed', 'passed'])
  }
  const m = fixture()
  m.startTool('a', 'node --test')
  m.endTool('a', 0)
  m.startTool('b', undefined, 'edit')
  m.endTool('b', undefined, 'edit')
  assert.equal(m.finish().outcome, 'unknown')
})

test('cancellation, truncation and errors override passed checks', () => {
  for (const reason of ['aborted', 'error', 'length']) {
    const m = fixture()
    m.startTool('a', 'npm run typecheck')
    m.endTool('a', 0)
    m.message(reason)
    assert.equal(m.finish().outcome, reason === 'aborted' ? 'aborted' : 'failed')
  }
  const m = fixture()
  m.startTool('a', 'go test ./...')
  m.endTool('a', 0, 'bash', true)
  assert.equal(m.finish().outcome, 'failed')
  m.start()
  assert.equal(m.finish({ aborted: true }).outcome, 'aborted')
})

test('a concurrent edit invalidates a check even if the check finishes later', () => {
  const m = fixture('是不是字体的问题？')
  m.startTool('a', undefined, 'edit')
  m.startTool('b', 'cargo test')
  m.endTool('a', undefined, 'edit')
  m.endTool('b', 0)
  const result = m.finish()
  assert.equal(result.outcome, 'unknown')
  assert.equal(result.correction, false)
})

test('bounded samples, per-run resets, harmless late events and untrusted tool names', () => {
  const m = fixture()
  for (let i = 0; i < 200; i++) {
    m.startTool(String(i), 'npm run lint')
    m.endTool(String(i), 0)
  }
  assert.equal(m.finish().evidence.length, 16)
  m.message('aborted', { input: 900 })
  m.start({ prompt: 'good' })
  m.event({ type: 'message_end', message: { role: 'toolResult', usage: { input: 80 } } })
  m.startTool('z', 'npm test', '__proto__')
  m.endTool('z', 0, '__proto__')
  m.startTool('y', undefined, 'mcp__computer_use__run_steps')
  m.endTool('y', undefined, 'mcp__computer_use__run_steps')
  m.endTool('unpaired', 0)
  const r = m.finish()
  assert.deepEqual(r.tools, { other: 1, run_steps: 1 })
  assert.equal(r.inputTokens, 0)
  assert.equal(r.correction, false)
  assert.equal(r.outcome, 'unknown')
})
