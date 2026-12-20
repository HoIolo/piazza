import { existsSync, readFileSync } from 'node:fs'
import { setTimeout as delay } from 'node:timers/promises'
import { fileURLToPath } from 'node:url'
import { CuaDriver, EmbeddedCuaDriverHost } from '@trycua/cua-driver'

const binaryPath = fileURLToPath(new URL('./bin/cua-driver.exe', import.meta.url))
const settings = process.env.PIAZZA_CUA_CURSOR_SETTINGS

function preference() {
  try {
    const config = JSON.parse(readFileSync(settings, 'utf8').replace(/^\uFEFF/, ''))
    return config.computerUse?.visualCursor !== false
  } catch {
    return process.env.PIAZZA_OCU_VISUAL_CURSOR !== '0'
  }
}

async function checked(driver, session, tool, args, signal) {
  const result = await driver.callTool(tool, JSON.stringify({ ...args, session }), { signal })
  if (result.isError) throw Error(tool)
  return JSON.parse(result.structuredJson || '{}')
}

// The in-process SDK has no Windows cursor UI loop. Keep one private child per MCP
// connection and make no system-wide changes. Older hosts still own their pointer.
export async function openCursorHost(session, signal) {
  if (process.platform !== 'win32' || !settings || !existsSync(binaryPath)) return
  let host, driver, enabled
  async function close() {
    driver?.uniffiDestroy?.()
    if (host) {
      try { await host.stop() } finally { host.uniffiDestroy() }
    }
  }
  async function sync(abortSignal) {
    const wanted = preference()
    if (enabled === wanted) return
    await checked(driver, session, 'set_agent_cursor_enabled', { enabled: wanted }, abortSignal)
    // The daemon applies overlay changes on its UI thread, after acknowledging the RPC.
    for (let attempt = 0; attempt < 20; attempt++) {
      const state = await checked(driver, session, 'get_agent_cursor_state', {}, abortSignal)
      if (state.enabled === wanted && !state.badge?.show_session_label &&
          state.motion?.idle_hide_ms === 1200) {
        enabled = wanted
        return
      }
      await delay(16, undefined, { signal: abortSignal })
    }
    throw Error('Cua cursor configuration timed out')
  }
  try {
    host = EmbeddedCuaDriverHost.withOptions({
      binaryPath, hostBundleId: 'com.piazza.desktop', environment: [],
      inheritStderr: false, captureStderr: false, noOverlay: false,
      approveSessionPolicy: false, approveCapabilityManifest: false,
      dangerouslyBypassApprovals: false, startupTimeoutMs: 5000n,
    })
    const connection = await host.start({ signal })
    driver = CuaDriver.connect(connection.socketPath)
    const configure = (tool, args) => checked(driver, session, tool, args, signal)
    await configure('start_session', {})
    await configure('set_agent_cursor_theme', { theme_id: 'cua.default', reduced_motion: 'auto' })
    await configure('set_agent_cursor_badge', { show_session_label: false })
    await configure('set_agent_cursor_motion', {
      idle_hide_ms: 1200, dwell_after_click_ms: 0, glide_duration_ms: 0,
    })
    await sync(signal)
    return { driver, sync, close }
  } catch {
    await close().catch(() => {})
    signal.throwIfAborted()
    // Only fall back before dispatching any user action. Never replay a failed action.
    console.error('Cua cursor unavailable. Using Piazza preview cursor.')
  }
}
