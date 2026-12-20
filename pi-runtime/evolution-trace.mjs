import { recallKey } from './evolution-eval.mjs'
import { roleFor, topicKeys, workflow } from './evolution-workflow.mjs'
import { toolAction } from './coding-feedback.mjs'

const write = new Set(['write', 'edit'])
const read = new Set(['read', 'grep', 'search', 'find', 'ls'])

// Untrusted tool parameters stay in this worker. Only coarse roles and counts
// can leave the collector. A command is never treated as proof of an edit.
function file(action) {
  if (action.path) return action.path
  if (action.op !== 'search' || !action.q || action.q.length > 512) return
  return action.q.match(/(?:^|\s)([\w./\\-]+\.[a-z]{1,5})$/i)?.[1]
}

function queryKey(action) {
  if (!read.has(action.op)) return
  const fields = [action.op, action.path, action.q, action.from, action.to, action.options]
  const key = JSON.stringify(fields)
  if (key.length <= 2048) return recallKey(key)
}

function start(state, event, run) {
  const act = toolAction(event.toolName, event.args)
  const name = file(act)
  const role = roleFor(name)
  const key = queryKey(act)
  if (key) {
    if (state.seen.has(key)) state.repeats++
    else if (state.seen.size < 96) state.seen.add(key)
  }
  if (write.has(act.op)) state.seen.clear()
  if (!role) return
  state.open.set(event.toolCallId, { role, op: act.op, path: recallKey(name), step: run.stats.modelCalls })
}

function successful(e) {
  return e.isError === false && !e.result?.isError && !e.result?.structuredContent?.exit_code
}

function end(state, e) {
  const action = state.open.get(e.toolCallId)
  state.open.delete(e.toolCallId)
  if (!action || !successful(e)) return
  const { role, op, path, step } = action
  if (read.has(op) && !state.files.size) state.located.add(role)
  if (!write.has(op)) return
  state.edited.add(role)
  if (state.files.size < 64) state.files.add(path)
  state.firstEdit ??= step
}

function collect(state, event, run) {
  if (!event?.toolCallId) return
  if (event.type === 'tool_execution_start') start(state, event, run)
  if (event.type === 'tool_execution_end') end(state, event)
}

function finish(state, run) {
  const { stats } = run
  if (state.repeats) stats.repeatedSearches = state.repeats
  if (!state.files.size) return
  stats.editFiles = state.files.size
  stats.firstEdit = state.firstEdit
  if (stats.outcome !== 'verified' || stats.parallelChecks || !state.located.size) return
  const current = run.checksAfterEdit
  const failed = stats.evidence.filter(e => e.status === 'failed')
  if (!current.length || stats.toolErrors > failed.length) return
  const flow = workflow({
    subjects: state.subjects, located: [...state.located], edited: [...state.edited],
    verified: current, recovered: run.rechecked, multi: state.files.size > 1,
  })
  if (flow) stats.workflow = flow
}

export function createTrace(prompt) {
  const state = {
    subjects: topicKeys(typeof prompt === 'string' ? prompt : ''), open: new Map(),
    seen: new Set(), repeats: 0, files: new Set(), located: new Set(), edited: new Set(),
  }
  return {
    event: (event, run) => collect(state, event, run),
    finish: run => finish(state, run),
  }
}
