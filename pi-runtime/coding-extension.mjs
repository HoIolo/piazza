import { codingBatch } from './coding-batch.mjs'
import { codingRequest } from './coding-progress.mjs'
import { readWindows } from './coding-repeat.mjs'

// A separate controller per agent session. Pi builds new definitions on reload.
export function codingExtension(pi, getSession) {
  const batch = codingBatch()
  let queries, windows
  function invalidate() {
    batch.stop()
    windows = undefined
  }
  function reset() {
    invalidate()
    queries = undefined
  }
  pi.on('session_start', reset)
  pi.on('session_compact', reset)
  pi.on('agent_end', reset)
  pi.on('before_agent_start', event => {
    reset()
    if (typeof event.prompt !== 'string' || !codingRequest(event.prompt.slice(0, 2048))) return
    try { queries = batch.attach(getSession()) } catch { reset() }
  })
  pi.on('turn_start', () => {
    if (!queries) return
    batch.start()
    windows ??= readWindows()
    windows.advance()
  })
  pi.on('tool_call', event => {
    if (!windows) return
    if (!event.toolCallId || event.parentToolCallId || !queries.has(event.toolName)) return invalidate()
    batch.record(event.toolCallId, event.toolName)
  })
  pi.on('tool_result', event => {
    if (!windows) return
    if (event.isError || event.parentToolCallId || !batch.contains(event.toolCallId, event.toolName)) return invalidate()
    if (event.toolName !== 'read') return
    try { return windows.observe(event) } catch { invalidate() }
  })
}
