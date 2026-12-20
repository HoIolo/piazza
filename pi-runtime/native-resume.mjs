import { AsyncLocalStorage } from 'node:async_hooks'
import { statSync } from 'node:fs'
import { resolve } from 'node:path'
import { historyRevision } from './native-history.mjs'

// Retain parsed entries only. Pi still tears down the previous session and
// recreates its services, model, extensions and project trust context.
const maxBytes = 512 * 1024 * 1024
const timeoutMs = 120_000

function snapshot(manager) {
  try {
    if (!manager.isPersisted()) return
    const file = manager.getSessionFile()
    const size = statSync(file).size
    if (size < 1024 * 1024 || size > maxBytes) return
    // Reopening follows the last persisted entry, not an in-memory rewind.
    if (manager.getEntries().at(-1)?.id !== manager.getLeafId()) return
    const revision = historyRevision(manager, manager.getBranch())
    if (revision) return { file: resolve(file), revision }
  } catch {
    // Files may be removed between clicks. Use the SDK's normal open path.
  }
}

export function installNativeResume(SessionManager, runtime, onExpire) {
  const requests = new AsyncLocalStorage()
  const open = SessionManager.open
  let cached
  let expiry
  function clear() {
    clearTimeout(expiry)
    cached = undefined
  }

  function swap(request) {
    const saved = cached?.file === request.file ? cached : undefined
    if (saved) clear()
    const manager = runtime.session.sessionManager
    const previous = snapshot(manager)
    if (previous && previous.file !== request.file) {
      clear()
      cached = { ...previous, manager }
      expiry = setTimeout(() => {
        clear()
        onExpire?.()
      }, timeoutMs)
      expiry.unref()
    }
    if (saved && saved.revision === request.revision &&
      snapshot(saved.manager)?.revision === saved.revision) return saved.manager
  }

  // Pi 1.6 exposes no factory for loading the manager on switch. Intercept
  // only the single matching open inside an explicit native switch RPC.
  SessionManager.open = function (path, ...args) {
    const request = requests.getStore()
    if (this === SessionManager && request?.active && typeof path === 'string' &&
      request.file === resolve(path) &&
      args.every(arg => arg === undefined)) {
      request.active = false
      const saved = swap(request)
      if (saved) return saved
    }
    return open.call(this, path, ...args)
  }

  return function switchSession(command, forward) {
    const request = {
      file: resolve(command.sessionPath), revision: command.ifRevision,
      active: true,
    }
    return requests.run(request, forward)
  }
}
