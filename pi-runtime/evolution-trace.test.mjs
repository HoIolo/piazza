import { test } from 'node:test'
import assert from 'node:assert/strict'
import { join } from 'node:path'
import { tmpdir } from 'node:os'
import { mkdtempSync, rmSync } from 'node:fs'
import { createMetrics } from './evolution-metrics.mjs'
import { createEvolution } from './evolution-runtime.mjs'
import { recentWorkflows, workflowText } from './evolution-workflow.mjs'
import { gate, matchWorkflow, optedIn } from './evolution-optin.mjs'
import { recentRows, readJSON, projectDir, saveJSON } from './evolution-storage.mjs'
import { modelKey } from './evolution-policy.mjs'

const prompt = '修复会话消息回显重复，private-task'
const source = 'src/store/private-path.ts'
function act(emit) {
  let id = 0
  return (toolName, value, exit = 0) => {
    const args = toolName === 'bash' ? { command: value } : { path: value }
    const pair = { toolName, toolCallId: 'hidden-' + id++ }
    emit({ type: 'tool_execution_start', args, ...pair })
    const result = { structuredContent: { exit_code: exit }, content: 'sensitive-text' }
    emit({ type: 'tool_execution_end', result, isError: Boolean(exit), ...pair })
  }
}

function sample(more = () => {}) {
  const m = createMetrics()
  m.start({ prompt })
  const tool = act(e => m.event(e))
  tool('read', source)
  tool('read', source)
  tool('bash', 'cargo build')
  tool('edit', source)
  tool('write', 'src/rpc/channel.ts')
  tool('bash', 'npm run typecheck', 2)
  tool('bash', 'npm run typecheck')
  more(tool)
  return m.finish({ messages: [{ role: 'assistant', stopReason: 'stop' }] })
}

test('learn only from final verified edits and keep no query, filename, command, or result', () => {
  const stats = sample()
  assert.deepEqual(stats.workflow, {
    subjects: ['session', 'echo'], located: ['state'], edited: ['state', 'channel'],
    verified: ['typecheck'], multi: true, recovered: true,
  })
  assert.equal(stats.repeatedSearches, 1)
  assert.equal(stats.editFiles, 2)
  assert.match(workflowText(stats.workflow), /状态管理.*通信层.*类型检查失败后复查通过/)
  assert.doesNotMatch(JSON.stringify(stats), /hidden-|private|sensitive|channel\.ts|npm run/)
  assert.equal(sample(t => t('edit', source)).workflow, undefined)
  assert.equal(sample(t => t('bash', 'npm run lint', 1)).workflow, undefined)
  assert.equal(sample(t => t('edit', source, 2)).workflow, undefined)
})

test('match only previous verified sessions and reject expired, corrected, or unrelated flows', () => {
  const at = Date.now()
  const row = { ...sample(), at, mode: 'shadow', session: 'a', id: 'first' }
  const workflows = recentWorkflows([row], at)
  assert.equal(workflows.length, 1)
  assert.equal(matchWorkflow({ workflows }, prompt, at, 'a'), undefined)
  assert.equal(matchWorkflow({ workflows }, '修复会话断开连接', at, 'b'), undefined)
  assert.ok(matchWorkflow({ workflows }, prompt, at, 'b'))
  assert.equal(matchWorkflow({ workflows }, prompt, at + 15 * 86400000, 'b'), undefined)
  assert.deepEqual(recentWorkflows([row, { session: 'a', at, correction: true }], at), [])
  assert.deepEqual(recentWorkflows([{ ...row, outcome: 'unknown' }], at), [])
})

test('global boolean opt-in gates collection and is checked again before persistence', async t => {
  const root = mkdtempSync(join(tmpdir(), 'workflow-'))
  t.after(() => rmSync(root, { force: true, recursive: true }))
  const hooks = new Map()
  const pi = { on: (k, fn) => hooks.set(k, fn) }
  const config = join(root, 'settings.json')
  const manager = { getGlobalSettings: () => readJSON(config), getSettings: () => ({ rsiEnabled: true }) }
  const rt = createEvolution(pi, root, root, { shadowOnly: true, gate: gate(root, manager) })
  const dir = projectDir(root, root)
  const model = { provider: 'unit', id: 'mock' }
  const send = async (revoke = false) => {
    assert.equal(await rt.start({ prompt }, { memories: [], block: 'legacy' }, 'a', model), undefined)
    const tool = act(e => hooks.get(e.type)(e))
    tool('read', source)
    tool('edit', source)
    tool('bash', 'npm test')
    if (revoke) saveJSON(config, { rsiEnabled: false })
    rt.end({ messages: [{ role: 'assistant', stopReason: 'stop' }] })
    await hooks.get('session_shutdown')()
  }
  for (const s of [{}, { rsiEnabled: 'true' }, { rsiEnabled: true, memory: { enabled: false } }]) {
    assert.equal(optedIn(s), false)
    saveJSON(config, s)
    await send()
  }
  saveJSON(config, { rsiEnabled: true })
  await send(true)
  assert.deepEqual(recentRows(dir), [])
  saveJSON(config, { rsiEnabled: true })
  await send()
  assert.equal(recentRows(dir).length, 1)
  const stored = readJSON(join(dir, 'candidates-' + modelKey(model.provider, model.id) + '.json'))
  assert.deepEqual(stored.workflows[0].verified, ['test'])
  assert.doesNotMatch(JSON.stringify(stored), /private|npm test|sensitive/)
})
