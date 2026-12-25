// Probe the actual Windows overlay without interacting with any user window.
import assert from 'node:assert/strict'
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { resolve, join } from 'node:path'
import { pathToFileURL } from 'node:url'

const root = resolve(process.argv[2] || 'src-native/resources', 'ocu-runtime')
const dir = mkdtempSync(join(tmpdir(), 'piazza-cursor-'))
const settings = join(dir, 'settings.json')
process.env.PIAZZA_CUA_CURSOR_SETTINGS = settings
process.env.DO_NOT_TRACK = '1'
const { openCursorHost } = await import(pathToFileURL(join(root, 'cursor-host.mjs')).href)

async function check() {
  const session = 'Piazza'
  const signal = AbortSignal.timeout(15000)
  const host = await openCursorHost(session, signal)
  assert(host, 'private Windows cursor host did not start')
  try {
    for (const visualCursor of [true, false, true]) {
      writeFileSync(settings, JSON.stringify({ computerUse: { visualCursor } }))
      await host.sync(signal)
      const result = await host.driver.callTool('get_agent_cursor_state', JSON.stringify({ session }), { signal })
      const state = JSON.parse(result.structuredJson)
      assert.equal(state.enabled, visualCursor)
      assert.equal(state.badge.show_session_label, false)
      assert.equal(state.theme.id, 'cua.default')
      assert.equal(state.motion.idle_hide_ms, 1200)
    }
  } finally {
    await host.close()
  }
  console.log('Windows Cua cursor OK: native theme, settings toggle, shutdown')
}

try {
  if (process.platform === 'win32') await check()
} finally {
  rmSync(dir, { recursive: true, force: true })
}
