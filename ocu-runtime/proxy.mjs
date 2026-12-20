// One MCP connection owns one embedded Cua Driver. Keep snapshots and input ordered.
import readline from 'node:readline'
import { CuaDriver } from '@trycua/cua-driver'
import { catalog, toolResult } from './tools.mjs'
import { reader } from './observe.mjs'
import { batch } from './batch.mjs'
import { scriptRunner } from './script.mjs'
import { openCursorHost } from './cursor-host.mjs'
import { disconnect, watch } from './telemetry-tap.mjs'

process.env.DO_NOT_TRACK = '1'
const local = CuaDriver.create({ embedded: true, claudeCodeCompatibility: false })
const tools = await catalog(local)
let overlay
const session = 'Piazza'
const pending = new Map()
let queue = Promise.resolve()
let initialized = false
let closing = false

function send(id, body) {
  process.stdout.write(JSON.stringify({ jsonrpc: '2.0', id, ...body }) + '\n')
}

function call(name, args, signal) {
  return (overlay?.driver ?? local).callTool(name, JSON.stringify({ ...args, session }), { signal })
}

async function dispatch(name, args, { signal, ...meta } = {}) {
  signal.throwIfAborted()
  const finish = watch(name, args, { ...meta, driverCursor: Boolean(overlay) })
  let result
  try {
    result = await call(name, args, signal)
    return result
  } finally {
    finish(result)
  }
}

// Calls are serialized by the queue below. Keep only window preferences and opted-in JSON.
const windows = reader(dispatch)
const script = scriptRunner(dispatch)

async function execute(params, signal) {
  signal.throwIfAborted()
  if (!initialized) {
    overlay = await openCursorHost(session, signal)
    if (!overlay) {
      const start = await call('start_session', {}, signal)
      if (start.isError) return toolResult(start)
      const cursor = await call('set_agent_cursor_enabled', { enabled: false }, signal)
      if (cursor.isError) return toolResult(cursor)
    }
    initialized = true
  } else if (overlay) {
    await overlay.sync(signal)
  }
  signal.throwIfAborted()
  const { name, arguments: args = {} } = params
  if (name === 'get_window_state') return toolResult(await windows.read(args, signal))
  if (name === 'run_script') return toolResult(await script(args, signal))
  if (name === 'run_steps') return toolResult(await batch(args, windows.modeFor(args), dispatch, signal))
  return toolResult(await dispatch(name, args, { signal }))
}

function enqueue(id, params) {
  if (!tools.some(t => t.name === params?.name)) {
    return send(id, { error: { code: -32602, message: 'Unknown Cua Driver tool' } })
  }
  const controller = new AbortController()
  pending.set(id, controller)
  queue = queue.then(async () => {
    try {
      const signal = AbortSignal.any([controller.signal, AbortSignal.timeout(115000)])
      const result = await execute(params, signal)
      if (!controller.signal.aborted) send(id, { result })
    } catch (error) {
      if (!controller.signal.aborted) {
        send(id, { result: { isError: true, content: [{ type: 'text', text: String(error) }] } })
      }
    } finally {
      pending.delete(id)
    }
  })
}

function receive(line) {
  let msg
  try { msg = JSON.parse(line) } catch {
    return send(null, { error: { code: -32700, message: 'Invalid JSON' } })
  }
  const { method, id, params } = msg ?? {}
  if (method === 'notifications/cancelled') pending.get(params?.requestId)?.abort()
  if (id == null || closing) return
  switch (method) {
    case 'initialize':
      return send(id, { result: {
        protocolVersion: params.protocolVersion, capabilities: { tools: {} },
        serverInfo: { name: 'piazza-cua-driver', version: '1.0.0' },
      } })
    case 'ping': return send(id, { result: {} })
    case 'tools/list': return send(id, { result: { tools } })
    case 'tools/call': return enqueue(id, params)
    default: send(id, { error: { code: -32601, message: 'Method not found' } })
  }
}

async function shutdown() {
  if (closing) return
  closing = true
  for (const controller of pending.values()) controller.abort()
  const deadline = setTimeout(() => process.exit(1), 3000)
  await queue
  disconnect()
  await overlay?.close()
  await local.shutdown()
  local.uniffiDestroy?.()
  clearTimeout(deadline)
  process.stdin.destroy()
}

readline.createInterface({ input: process.stdin }).on('line', receive).on('close', shutdown)
process.on('SIGTERM', shutdown)
process.on('SIGINT', shutdown)
