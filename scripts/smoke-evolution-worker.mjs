// Offline Pi RPC smoke test, using a dedicated agent directory and a loopback stub.
import assert from 'node:assert/strict'
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { existsSync, mkdtempSync, mkdirSync, rmSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:http'
import { tmpdir } from 'node:os'
import { delimiter, join, resolve } from 'node:path'
import { createInterface } from 'node:readline'
import { setTimeout as pause } from 'node:timers/promises'
import { pathToFileURL } from 'node:url'

const runtime = resolve(process.argv[2] || 'src-native/resources/pi-runtime')
const { projectDir, recentRows } = await import(pathToFileURL(join(runtime, 'evolution-storage.mjs')).href)
const { modelKey } = await import(pathToFileURL(join(runtime, 'evolution-policy.mjs')).href)
const base = mkdtempSync(join(tmpdir(), 'piazza-pi-'))
const cwd = join(base, 'repo')
const agent = join(base, 'agent')
const root = join(agent, 'memory')
const requests = []
const path = 'src/store/demo.test.mjs'
const plan = [
  null, null, ['read', { path, offset: 1, limit: 40 }], ['read', { path, offset: 16, limit: 40 }],
  ['read', { path, offset: 16, limit: 40 }],
  ['edit', { path, edits: [{ oldText: 'false', newText: 'true' }] }],
  ['bash', { command: 'node --test ' + path }],
]
const server = createServer(async (req, res) => {
  let body = ''
  for await (const chunk of req) body += chunk
  requests.push(JSON.parse(body))
  res.writeHead(200, { 'Content-Type': 'text/event-stream' })
  const frame = (delta, finish_reason, usage) => {
    const event = { id: 'local', object: 'chat.completion.chunk', created: 42, model: 'fixture',
      choices: [{ index: 0, delta, finish_reason }], usage }
    res.write('data: ' + JSON.stringify(event) + '\n\n')
  }
  const call = plan[requests.length]
  if (call) {
    const fn = { name: call[0], arguments: JSON.stringify(call[1]) }
    const tool_calls = (requests.length === 2 ? [0, 1] : [0]).map(index =>
      ({ index, type: 'function', id: 'op' + requests.length + '_' + index, function: fn }))
    frame({ role: 'assistant', tool_calls }, null)
  } else frame({ role: 'assistant', content: 'ok' }, null)
  frame({}, call ? 'tool_calls' : 'stop', { prompt_tokens: 120, completion_tokens: 1, total_tokens: 121 })
  res.end('data: [DONE]\n\n')
})

function start() {
  mkdirSync(agent)
  mkdirSync(cwd)
  const stub = {
    api: 'openai-completions', baseUrl: 'http://127.0.0.1:' + server.address().port + '/v1',
    apiKey: 'offline-fixture', models: [{ id: 'fixture', name: 'fixture', reasoning: false, contextWindow: 32768 }],
  }
  writeFileSync(join(agent, 'models.json'), JSON.stringify({ providers: { loopback: stub } }))
  mkdirSync(join(cwd, 'src/store'), { recursive: true })
  const body = "import assert from 'node:assert/strict'\nassert.ok(false)\n"
  const lines = Array.from({ length: 60 }, (_, i) => '// marker-' + (i + 3) + '- ' + 'body '.repeat(12))
  writeFileSync(join(cwd, path), body + lines.join('\n'))
  const env = {
    ...process.env, PI_CODING_AGENT_DIR: agent, PIAZZA_DATA_DIR: base, PIAZZA_MEMORY_DIR: root,
    PIAZZA_MEMORY_ENABLED: '1', PIAZZA_MEMORY_AUTO_EXTRACT: 'off', PIAZZA_MEMORY_AUTO_DREAM: 'off',
    PIAZZA_EVOLUTION_MODE: 'shadow', PIAZZA_OCU_ENABLED: '0', NO_PROXY: '127.0.0.1,localhost',
  }
  // The Windows WSL launcher can exist even if no Linux distro is available.
  if (process.platform === 'win32') {
    const dirs = process.env.PATH.split(delimiter)
    const git = dirs.find(path => existsSync(join(path, 'git.exe')))
    const bin = git && resolve(git, '../bin')
    if (bin && existsSync(join(bin, 'bash.exe'))) {
      const key = Object.keys(env).find(k => k.toLowerCase() === 'path')
      env[key] = [bin, ...dirs].join(delimiter)
    }
  }
  const args = [join(runtime, 'worker.mjs'), '--provider', 'loopback', '--model', 'fixture', '--project-trust', 'never']
  return spawn(process.execPath, args, { cwd, env, windowsHide: true, stdio: ['pipe', 'pipe', 'pipe'] })
}

async function check(child) {
  child.stderr.resume()
  let ended = 0
  createInterface({ input: child.stdout }).on('line', line => {
    const item = JSON.parse(line)
    if (item.type === 'agent_end') ended++
  })
  const dir = projectDir(root, cwd)
  async function ask(message, expected) {
    child.stdin.write(JSON.stringify({ id: 'smoke' + expected, type: 'prompt', message }) + '\n')
    for (let i = 0; i < 250 && child.exitCode === null && ended < expected; i++) await pause(100)
    assert.equal(ended, expected)
    await pause(200)
  }
  await ask('JavaScript unique-fixture-marker', 1)
  assert.equal(requests.length, 1)
  assert.match(JSON.stringify(requests[0].messages), /piazza-memory/)
  assert.deepEqual(recentRows(dir), [])
  const set = value => writeFileSync(join(agent, 'settings.json'), JSON.stringify({ rsiEnabled: value }))
  set(true)
  await ask('修复会话列表里的气泡重复问题', 2)
  const rows = recentRows(dir)
  console.log('On', { requests: requests.length, rows: rows.length, tools: rows[0]?.tools, outcome: rows[0]?.outcome })
  assert.equal(requests.length, 7)
  const last = i => JSON.stringify(requests[i].messages.at(-1))
  const firstBatch = JSON.stringify(requests[2].messages.slice(-2))
  assert.match(firstBatch, /与本批同一文件/)
  assert.equal(firstBatch.match(/marker-16-/g).length, 1)
  assert.doesNotMatch(last(3), /marker-16-/)
  assert.match(last(3), /marker-38-.*marker-55-.*offset=56/)
  assert.match(last(4), /marker-16-.*marker-55-/)
  assert.doesNotMatch(JSON.stringify(requests), /piazza-recall|收束定位|先检查|请结束宽泛检索/)
  assert.deepEqual(requests[2].tools, requests[6].tools)
  assert.deepEqual(requests[3].messages, requests[4].messages.slice(0, requests[3].messages.length))
  assert.equal(requests.at(-1).messages[0].content, requests[0].messages[0].content)
  assert.equal(rows.length, 1)
  assert.equal(rows[0].model, modelKey('loopback', 'fixture'))
  assert.equal(rows[0].mode, 'shadow')
  assert.equal(rows[0].modelCalls, 6)
  assert.equal(rows[0].tools.read, 4)
  assert.equal(rows[0].outcome, 'verified')
  assert.deepEqual(rows[0].workflow.edited, ['test'])
  assert.deepEqual(rows[0].workflow.verified, ['test'])
  assert.doesNotMatch(JSON.stringify(rows), /unique-fixture-marker|demo.test|node --test|气泡重复问题/)
  set(false)
  await ask('hello', 3)
  assert.equal(recentRows(dir).length, 1)
  assert.equal(requests.length, 8)
  console.log('Verified default off, shadow only, verified workflow and live opt-out')
}

let child
try {
  server.listen(0, '127.0.0.1')
  await once(server, 'listening')
  child = start()
  await check(child)
} finally {
  if (child && child.exitCode === null) {
    const closed = once(child, 'close')
    child.kill()
    await closed
  }
  server.close()
  rmSync(base, { recursive: true, force: true, maxRetries: 3 })
}
