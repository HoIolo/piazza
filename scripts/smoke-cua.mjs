// Exercise the lazy Cua Driver extension and native Cua SDK without a model or user credentials.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { pathToFileURL } from 'node:url'

const resources = resolve(process.argv[2] || 'src-native/resources')
const pi = join(resources, 'pi-runtime')
const ocu = join(resources, 'ocu-runtime')
const load = path => import(pathToFileURL(join(pi, path)).href)
const { createComputerUseExtension } = await load('computer-use.mjs')

const tools = []
const mcpServers = []
const handlers = new Map()
let lazyClient = null
const host = {
  registerTool(def) { tools.push(def) },
  registerMcpServer(name, config) { mcpServers.push({ name, config }) },
  on(name, handler) { handlers.set(name, handler) },
}

process.env.PIAZZA_OCU_RUNTIME_DIR = ocu
process.env.PIAZZA_OCU_ENABLED = '0'
createComputerUseExtension({ idleMs: 350, onClient: c => { lazyClient = c } })(host)
assert.equal(tools.length, 0)
assert.equal(mcpServers.length, 0)
assert.equal(handlers.size, 0)

process.env.PIAZZA_OCU_ENABLED = '1'
createComputerUseExtension({ idleMs: 350, onClient: c => { lazyClient = c } })(host)
assert.equal(mcpServers.length, 0, 'lazy OCU extension should not eagerly register a startup MCP server')
assert(lazyClient, 'lazy OCU client should be created')
assert.equal(lazyClient.isRunning(), false, 'proxy.mjs must not spawn at session startup')

const start = handlers.get('before_agent_start')
const user = { messageType: 'user', systemPrompt: 'base' }
const { systemPrompt } = start(user)
assert.match(systemPrompt, /run_steps/)
assert.match(systemPrompt, /run_script/)
assert.equal(start({ ...user, systemPrompt }), undefined)
assert.equal(start({ messageType: 'toolResult' }), undefined)
assert.equal(start({ message: { customType: 'piazza-resume' }, systemPrompt: 'base' }).systemPrompt, systemPrompt)

const names = tools.map(t => t.name)
for (const short of ['list_windows', 'get_window_state', 'verify_state', 'run_steps', 'run_script']) {
  const full = `mcp__computer_use__${short}`
  const def = tools.find(t => t.name === full)
  assert(def, full)
  assert.equal(def.exposure, 'direct')
}
assert(!names.includes('mcp__computer_use__js'))

async function checked(shortName, args) {
  const def = tools.find(t => t.name === `mcp__computer_use__${shortName}`)
  assert(def, shortName)
  const result = await def.execute('smoke', args, AbortSignal.timeout(15000))
  assert(!result.isError, result.content[0]?.text)
  return result.content
}

try {
  // Verify the static tool-catalog.json matches live proxy.mjs tools/list on this platform.
  const staticCatalog = JSON.parse(readFileSync(join(ocu, 'tool-catalog.json'), 'utf8'))
  const liveTools = await lazyClient.listTools({ signal: AbortSignal.timeout(15000) })
  assert.equal(lazyClient.isRunning(), true, 'proxy.mjs should be running after first demand call')
  assert.deepEqual(
    liveTools.map(t => t.name),
    staticCatalog.map(t => t.name),
    'tool-catalog.json drifted from live proxy.mjs tools/list',
  )
  try {
    const state_key = 'sample'
    await checked('run_script', { state_key, script: 'return {n:6}' })
    const text = await checked('run_script', { state_key, script: 'return piazzaState.n * 7' })
    assert.match(text[0].text, /\b42\b/)
    const reset = await checked('run_script', { state_key, reset_state: true, script: 'return piazzaState === null' })
    assert.match(reset[0].text, /return value: true/)
    // Verify idle auto-exit shuts down proxy.mjs cleanly after idleMs.
    await new Promise(resolve => setTimeout(resolve, 750))
    assert.equal(lazyClient.isRunning(), false, 'proxy.mjs should auto-exit after idle timeout')
    console.log('Cua Driver lazy OK (idle auto-exit verified):', liveTools.map(t => t.name).join(', '))
  } catch (error) {
    // GitHub's headless macOS runner has no Window Server session for the cursor overlay.
    // The lazy client and native SDK already loaded above; only the live tool call is unavailable.
    const headlessMac = process.platform === 'darwin' &&
      String(error?.message).includes('macOS agent cursor overlay is unavailable')
    if (!headlessMac) throw error
    console.log('Cua Driver lazy loaded; skipped live tool check without a macOS Window Server session')
  }
} finally {
  await handlers.get('session_shutdown')?.()
  assert.equal(lazyClient.isRunning(), false)
}
