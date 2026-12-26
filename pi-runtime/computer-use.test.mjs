import assert from 'node:assert/strict'
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import test from 'node:test'
import { createComputerUseExtension, createLazyOcuClient } from './computer-use.mjs'

function makeFakeProxy(dir) {
  const script = join(dir, 'fake-proxy.mjs')
  writeFileSync(
    script,
    `
import readline from 'node:readline'
const timers = new Map()
const send = (id, body) => process.stdout.write(JSON.stringify({ jsonrpc: '2.0', id, ...body }) + '\\n')
readline.createInterface({ input: process.stdin }).on('line', (line) => {
  const msg = JSON.parse(line)
  if (msg.method === 'notifications/cancelled') {
    const t = timers.get(msg.params?.requestId)
    if (t) { clearTimeout(t); timers.delete(msg.params.requestId) }
    return
  }
  if (msg.method === 'initialize') {
    return send(msg.id, { result: { protocolVersion: '2025-03-26', capabilities: { tools: {} } } })
  }
  if (msg.method === 'tools/list') {
    return send(msg.id, { result: { tools: [{ name: 'echo', inputSchema: { type: 'object', properties: {} } }] } })
  }
  if (msg.method === 'tools/call') {
    if (msg.params.name === 'slow') {
      const t = setTimeout(() => {
        timers.delete(msg.id)
        send(msg.id, { result: { content: [{ type: 'text', text: 'done' }] } })
      }, 5000)
      timers.set(msg.id, t)
      return
    }
    if (msg.params.name === 'crash') process.exit(2)
    return send(msg.id, { result: { content: [{ type: 'text', text: JSON.stringify({ pid: process.pid, args: msg.params.arguments }) }] } })
  }
}).on('close', () => process.exit(0))
`,
  )
  return script
}

test('lazy client spawns on demand, handles abort and crash respawn, and exits after idle', async () => {
  const dir = mkdtempSync(join(tmpdir(), 'piazza-lazy-ocu-'))
  try {
    const proxy = makeFakeProxy(dir)
    const client = createLazyOcuClient({
      command: process.execPath,
      args: [proxy],
      env: {},
      cwd: dir,
      idleMs: 180,
    })
    assert.equal(client.isRunning(), false)

    const first = await client.callTool('echo', { k: 1 })
    assert.equal(client.isRunning(), true)
    const firstPid = JSON.parse(first.content[0].text).pid

    // Abort in-flight call cleanly without tearing down healthy proxy.
    const ac = new AbortController()
    setTimeout(() => ac.abort(), 50)
    await assert.rejects(() => client.callTool('slow', {}, { signal: ac.signal }), /aborted/i)
    assert.equal(client.isRunning(), true)

    // Wait past idle timeout -> child auto-exits.
    await new Promise((r) => setTimeout(r, 360))
    assert.equal(client.isRunning(), false)

    // Next call seamlessly spawns a fresh process.
    const second = await client.callTool('echo', { k: 2 })
    const secondPid = JSON.parse(second.content[0].text).pid
    assert.notEqual(secondPid, firstPid)

    // Crash rejects current call and recovers on subsequent call.
    await assert.rejects(() => client.callTool('crash', {}), /退出/)
    assert.equal(client.isRunning(), false)
    const third = await client.callTool('echo', { k: 3 })
    assert.equal(JSON.parse(third.content[0].text).args.k, 3)

    await client.close()
    assert.equal(client.isRunning(), false)
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
})

test('extension falls back to registerMcpServer when tool-catalog.json is absent', () => {
  const dir = mkdtempSync(join(tmpdir(), 'piazza-ocu-fallback-'))
  const prevDir = process.env.PIAZZA_OCU_RUNTIME_DIR
  const prevEnabled = process.env.PIAZZA_OCU_ENABLED
  try {
    writeFileSync(join(dir, 'proxy.mjs'), '')
    writeFileSync(join(dir, 'tools.mjs'), '')
    process.env.PIAZZA_OCU_RUNTIME_DIR = dir
    process.env.PIAZZA_OCU_ENABLED = '1'
    const tools = []
    const mcp = []
    createComputerUseExtension()({
      registerTool(def) { tools.push(def) },
      registerMcpServer(name, cfg) { mcp.push({ name, cfg }) },
      on() {},
    })
    assert.equal(tools.length, 0)
    assert.equal(mcp.length, 1)
    assert.equal(mcp[0].name, 'computer-use')
  } finally {
    if (prevDir === undefined) delete process.env.PIAZZA_OCU_RUNTIME_DIR
    else process.env.PIAZZA_OCU_RUNTIME_DIR = prevDir
    if (prevEnabled === undefined) delete process.env.PIAZZA_OCU_ENABLED
    else process.env.PIAZZA_OCU_ENABLED = prevEnabled
    rmSync(dir, { recursive: true, force: true })
  }
})
