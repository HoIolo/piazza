// Run after scripts/prepare-pi-runtime.mjs. An optional second argument points to
// the old runtime for byte comparisons. Never use real session or memory files.
import assert from 'node:assert/strict'
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { pathToFileURL } from 'node:url'

const runtime = resolve(process.argv[2] || 'src-native/resources/pi-runtime')
const legacy = process.argv[3] && resolve(process.argv[3])
const load = (dir, name) => import(pathToFileURL(join(dir, name + '.mjs')).href)
const { writeProjectHandoff, saveMemoryEntry } = await load(runtime, 'memory-store')
const { recentRows, projectDir } = await load(runtime, 'evolution-storage')
const { memorySnapshot } = await load(runtime, 'memory-prompt')
const tmp = mkdtempSync(join(tmpdir(), 'piazza-check-'))
const root = join(tmp, 'memory')
const cwd = join(tmp, 'demo')
const session = 'isolated-test-session'
const event = { messageType: 'user', prompt: 'Rust 字体 atlas-unique', systemPrompt: 'original system' }
const settings = { memory: { enabled: true, autoExtract: 'off', autoDream: false } }
const persist = () => writeFileSync(join(tmp, 'settings.json'), JSON.stringify(settings))
const ctx = {
  model: { provider: 'test', id: 'offline' },
  sessionManager: { isPersisted: () => true, getSessionId: () => session },
}
process.env.PIAZZA_MEMORY_DIR = root
process.env.PIAZZA_MEMORY_ENABLED = '1'
process.env.PIAZZA_MEMORY_AUTO_EXTRACT = 'off'
process.env.PIAZZA_MEMORY_AUTO_DREAM = 'off'
process.env.PIAZZA_EVOLUTION_MODE = 'shadow'

async function instantiate(path) {
  const { createMemoryExtension } = await load(path, 'memory')
  const events = new Map()
  const api = { on(name, handler) { events.set(name, handler) }, registerTool() {} }
  const options = { cwd, agentDir: tmp, settingsManager: { getSettings: () => settings, getGlobalSettings: () => settings } }
  await createMemoryExtension(options)(api)
  const emit = (type, data) => events.get(type)?.({ type, ...data }, ctx)
  await emit('session_start', { reason: 'startup' })
  assert.ok(!events.has('context'))
  return emit
}

async function compare(emit, old) {
  const result = await emit('before_agent_start', event)
  const expected = event.systemPrompt + '\n\n' + memorySnapshot(root, cwd, session).block
  assert.deepEqual(result, { systemPrompt: expected })
  if (old) assert.deepEqual(result, await old('before_agent_start', event))
  return result
}

async function time(emit, old) {
  const samples = new Map([[emit, []], [old, []]])
  for (let i = 0; i < 250; ++i) {
    for (const target of (i % 2 ? [emit, old] : [old, emit])) {
      if (!target) continue
      const start = performance.now()
      await target('before_agent_start', event)
      if (i >= 50) samples.get(target).push(performance.now() - start)
    }
  }
  for (const [target, ms] of samples) {
    if (!target) continue
    ms.sort((a, b) => a - b)
    console.log(target === emit ? 'shadow' : 'legacy', 'before_agent_start (ms)',
      { n: ms.length, p50: ms[99].toFixed(3), p95: ms[189].toFixed(3) })
  }
}

async function exercise(emit, old) {
  await compare(emit, old)
  await emit('agent_end')
  await emit('session_shutdown')
  assert.deepEqual(recentRows(projectDir(root, cwd)), [])
  settings.rsiEnabled = true
  persist()
  saveMemoryEntry(root, cwd, { title: '字体', content: '测试字形', category: 'workflow', tags: ['Rust'] })
  saveMemoryEntry(root, cwd, { scope: 'global', title: '输出', content: '按需输出', category: 'preference' })
  await compare(emit, old)
  saveMemoryEntry(root, cwd, { title: '溢出', content: '条'.repeat(4000) })
  writeProjectHandoff(root, cwd, '交接'.repeat(1200), session)
  for (const target of [emit, old]) await target?.('session_compact', {})
  const { systemPrompt } = await compare(emit, old)
  assert.match(systemPrompt, /其余索引/)
  assert.match(systemPrompt, /压缩交接快照/)
  await time(emit, old)
  const tool = { toolName: 'bash', toolCallId: '1' }
  await emit('tool_execution_start', { ...tool, args: { command: 'cargo test' } })
  await emit('tool_execution_end', { ...tool, isError: false, result: { structuredContent: { exit_code: 0 } } })
  const message = { role: 'assistant', stopReason: 'stop', usage: { input: 99, cacheRead: 60 } }
  await emit('message_end', { message })
  await emit('agent_end', { messages: [message] })
  await emit('session_shutdown')
  await emit('before_agent_start', { ...event, messageType: 'custom' })
  await emit('agent_end')
  settings.memory.enabled = false
  assert.equal(await emit('before_agent_start', event), undefined)
  await emit('agent_end')
  await emit('session_shutdown')
  const rows = recentRows(projectDir(root, cwd))
  assert.equal(rows.length, 1)
  assert.equal(rows[0].mode, 'shadow')
  assert.equal(rows[0].outcome, 'verified')
  assert.equal(rows[0].cacheRead, 60)
  assert.equal(rows[0].hits.length, 1)
  assert.doesNotMatch(JSON.stringify(rows), /isolated-test-session|atlas-unique|测试字形|cargo test/)
}

try {
  await exercise(await instantiate(runtime), legacy && await instantiate(legacy))
  console.log('Success: staged memory, snapshot, compaction, usage, persistence and disabled mode')
} finally {
  rmSync(tmp, { recursive: true, force: true })
}
