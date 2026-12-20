import { createTrace } from './evolution-trace.mjs'

// Never traverse transcript history, message content or tool output.
const TOOLS = new Set([
  'bash', 'powershell', 'read', 'write', 'edit', 'grep', 'find', 'ls',
  'memory_read', 'memory_search', 'memory_write', 'memory_delete', 'session_search',
  'ask_user_question', 'run_steps', 'run_script',
])
const READ_ONLY = new Set(['read', 'grep', 'find', 'ls', 'memory_read', 'memory_search', 'session_search'])
const CORRECTION = /不对[，。！\s]|不对$|搞错了|搞反了|不是这个意思|不是这样|还是不行|仍然失败|没有解决|没修好|没生效|(?<!是)不是[^。！？\n]{1,40}(?:的问题|而是|[，,]\s*是)|\b(?:still (?:fails?|broken|doesn't work)|that's wrong|not what i (?:asked|meant))\b/i

function toolBucket(name) {
  if (TOOLS.has(name)) return name
  if (typeof name !== 'string') return 'other'
  if (/^mcp__computer[_-]use__run_steps$/.test(name)) return 'run_steps'
  if (/^mcp__computer[_-]use__run_script$/.test(name)) return 'run_script'
  if (/^mcp__computer[_-]use__/.test(name)) return 'computer_use'
  return name.startsWith('mcp__') ? 'mcp' : 'other'
}

const SHELL_CHECKS = [
  ['test', /^(?:(?:cargo|dotnet|go) test|node --test|(?:python3? -m )?pytest)(?: |$)/],
  ['build', /^(?:cargo|dotnet|go) build(?: |$)/],
  ['typecheck', /^cargo check(?: |$)/],
  ['lint', /^cargo clippy(?: |$)/],
]

function checkKind(key, runner) {
  if (!['npm', 'pnpm', 'yarn', 'bun'].includes(runner)) return SHELL_CHECKS.find(([, re]) => re.test(key))?.[0]
  const [, verb, arg] = key.split(' ', 3)
  if (runner === 'npm' && !['run', 'test'].includes(verb)) return
  const task = verb === 'run' ? arg : verb
  if (['test', 'build', 'typecheck', 'lint'].includes(task)) return task
}

// Match a single local validation command. No shell expressions, wrappers or output parsing.
function checkCommand(tool, command) {
  if (tool !== 'bash' && tool !== 'powershell') return
  if (typeof command !== 'string' || command.length > 512 || /[^\w.\-/:= \\]/.test(command)) return
  const key = command.trim().replace(/ +/g, ' ')
  if (/ (?:-h|-V|-v|--(?:help|version|dry-run|no-run|list\S*|collect-only|if-present|passWithNoTests|showConfig|watch\S*))(?:[ =]|$)/.test(key)) return
  const [runner] = key.split(' ', 1)
  const kind = checkKind(key, runner)
  if (kind) return { key, kind, runner }
}

function count(value) {
  return Number.isFinite(value) && value >= 0 ? Math.round(value) : 0
}

function startRun(prompt, now) {
  const stats = {
    durationMs: 0, modelCalls: 0, toolCalls: 0, toolErrors: 0, toolDurationMs: 0, tools: {},
    inputTokens: 0, outputTokens: 0, cacheRead: 0, cacheWrite: 0,
    correction: typeof prompt === 'string' && CORRECTION.test(prompt.slice(0, 2048)),
    evidence: [], outcome: 'unknown', recovered: false,
  }
  return {
    stats, started: now(), pending: new Map(), failures: new Set(), trace: createTrace(prompt),
    checksAfterEdit: [], rechecked: false,
    revision: 0, verified: -1, stopReason: undefined, activeChecks: 0,
  }
}

function trackToolStart(run, e) {
  const { stats, pending } = run
  const tool = toolBucket(e.toolName)
  stats.toolCalls++
  stats.tools[tool] = (stats.tools[tool] ?? 0) + 1
  const check = checkCommand(tool, e.args?.command)
  // A successful check before another write or arbitrary script no longer covers the final state.
  const mayChange = !check && !READ_ONLY.has(tool)
  if (mayChange) {
    run.revision++
    run.checksAfterEdit.length = 0
  }
  if (typeof e.toolCallId === 'string' && e.toolCallId) {
    // Completion order for parallel checks cannot establish a workflow.
    if (check && ++run.activeChecks > 1) stats.parallelChecks = true
    pending.set(e.toolCallId, { tool, check, mayChange, revision: run.revision })
  }
}

function exitStatus(stats, e) {
  const code = e.result?.structuredContent?.exit_code
  if (e.isError === true || e.result?.isError === true || (Number.isInteger(code) && code !== 0)) {
    stats.toolErrors++
    return 'failed'
  }
  return code === 0 && e.isError === false ? 'passed' : 'unknown'
}

function trackToolEnd(run, e) {
  const { stats, pending, failures } = run
  const start = pending.get(e.toolCallId)
  if (!start || start.tool !== toolBucket(e.toolName)) return
  pending.delete(e.toolCallId)
  // A concurrent check can have started while this edit was still running.
  if (start.mayChange) run.revision++
  stats.toolDurationMs += count(e.durationMs)
  const status = exitStatus(stats, e)
  if (!start.check) return
  run.activeChecks--
  if (status === 'unknown') {
    run.verified = -1
    return
  }
  const { key, kind, runner } = start.check
  if (status === 'failed') failures.add(key)
  else {
    if (failures.delete(key)) run.rechecked = true
    if (start.revision === run.revision) run.checksAfterEdit.push(kind)
    run.verified = Math.max(run.verified, start.revision)
  }
  if (stats.evidence.length === 16) stats.evidence.shift()
  stats.evidence.push({ tool: start.tool, kind, runner, status })
}

function trackAssistant(run, message) {
  if (message?.role !== 'assistant') return
  const { stats } = run
  const usage = message.usage
  stats.modelCalls++
  stats.inputTokens += count(usage?.input)
  stats.outputTokens += count(usage?.output)
  stats.cacheRead += count(usage?.cacheRead)
  stats.cacheWrite += count(usage?.cacheWrite)
  run.stopReason = message.stopReason
}

function lastReason(run, e) {
  const last = e?.messages?.at?.(-1)
  return last?.role === 'assistant' ? last.stopReason : run.stopReason
}

function outcome(run, e) {
  const reason = lastReason(run, e)
  if (e?.aborted || reason === 'aborted') return 'aborted'
  if (['error', 'length'].includes(reason) || run.failures.size) return 'failed'
  if (run.pending.size || (reason && reason !== 'stop')) return 'unknown'
  return run.verified === run.revision ? 'verified' : 'unknown'
}

export function createMetrics({ now = Date.now } = {}) {
  let run
  return {
    start({ prompt } = {}) {
      run = startRun(prompt, now)
    },
    event(e) {
      if (!run) return
      run.trace.event(e, run)
      if (e?.type === 'tool_execution_start') trackToolStart(run, e)
      if (e?.type === 'tool_execution_end') trackToolEnd(run, e)
      if (e?.type === 'message_end') trackAssistant(run, e.message)
    },
    finish(e) {
      if (!run) return null
      const { stats } = run
      stats.durationMs = count(now() - run.started)
      stats.outcome = outcome(run, e)
      stats.recovered = stats.outcome === 'verified' && stats.toolErrors > 0
      run.trace.finish(run)
      run = undefined
      return stats
    },
  }
}
