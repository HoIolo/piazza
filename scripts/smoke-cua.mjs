// Exercise the bundled Pi MCP client and native Cua SDK without a model or user credentials.
import assert from 'node:assert/strict'
import { join, resolve } from 'node:path'
import { pathToFileURL } from 'node:url'

const resources = resolve(process.argv[2] || 'src-native/resources')
const pi = join(resources, 'pi-runtime')
const load = path => import(pathToFileURL(join(pi, path)).href)
const { createComputerUseExtension } = await load('computer-use.mjs')
const { McpServerConnection, createDefaultTransport } = await load(
  'node_modules/@earendil-works/pi-coding-agent/dist/extensions/mcp/runtime.js',
)
const registrations = []
const handlers = new Map()
const host = {
  registerMcpServer(name, config) { registrations.push({ name, config }) },
  on(name, handler) { handlers.set(name, handler) },
}
process.env.PIAZZA_OCU_RUNTIME_DIR = join(resources, 'ocu-runtime')
process.env.PIAZZA_OCU_ENABLED = '0'
createComputerUseExtension()(host)
assert.equal(registrations.length, 0)
assert.equal(handlers.size, 0)
process.env.PIAZZA_OCU_ENABLED = '1'
createComputerUseExtension()(host)
assert.equal(registrations.length, 1)
const start = handlers.get('before_agent_start')
const user = { messageType: 'user', systemPrompt: 'base' }
const { systemPrompt } = start(user)
assert.match(systemPrompt, /run_steps/)
assert.match(systemPrompt, /run_script/)
assert.equal(start({ ...user, systemPrompt }), undefined)
assert.equal(start({ messageType: 'toolResult' }), undefined)
assert.equal(start({ message: { customType: 'piazza-resume' }, systemPrompt: 'base' }).systemPrompt, systemPrompt)
const entry = registrations[0]
assert.equal(entry.name, 'computer-use')
const client = new McpServerConnection({
  entry, cwd: pi, createTransport: createDefaultTransport, onTools() {},
})

async function checked(name, args) {
  const result = await client.callTool(name, args, { timeoutMs: 15000 })
  assert(!result.isError, result.content[0]?.text)
  return result.content
}

try {
  await client.getClient()
  const names = client.tools.map(t => t.name)
  for (const name of ['list_windows', 'get_window_state', 'verify_state', 'run_steps', 'run_script']) {
    assert(names.includes(name), name)
  }
  assert(!names.includes('js'))
  try {
    const state_key = 'sample'
    await checked('run_script', { state_key, script: 'return {n:6}' })
    const text = await checked('run_script', { state_key, script: 'return piazzaState.n * 7' })
    assert.match(text[0].text, /\b42\b/)
    const reset = await checked('run_script', { state_key, reset_state: true, script: 'return piazzaState === null' })
    assert.match(reset[0].text, /return value: true/)
    console.log('Cua Driver MCP OK:', names.join(', '))
  } catch (error) {
    // GitHub's headless macOS runner has no Window Server session for the cursor overlay.
    // The MCP client and native SDK already loaded above; only the live tool call is unavailable.
    const headlessMac = process.platform === 'darwin' &&
      String(error?.message).includes('macOS agent cursor overlay is unavailable')
    if (!headlessMac) throw error
    console.log('Cua Driver MCP loaded; skipped live tool check without a macOS Window Server session')
  }
} finally {
  await client.close()
}
