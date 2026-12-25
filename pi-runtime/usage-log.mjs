import { appendFileSync, mkdirSync } from 'node:fs'
import { homedir } from 'node:os'
import { join } from 'node:path'

function count(value) {
  const n = Number(value)
  return Number.isFinite(n) && n > 0 ? Math.round(n) : 0
}

function defaultAgentDir() {
  return process.env.PI_CODING_AGENT_DIR
    || join(process.env.PIAZZA_DATA_DIR || join(homedir(), '.piazza'), 'agent')
}

/**
 * Append a compact JSONL usage record for background LLM calls (memory extract,
 * Dream consolidation, title generation, orchestration router, evolution).
 * Always fails silently so telemetry never interferes with agent execution.
 */
export function recordBackgroundUsage({ agentDir, kind, model, response }) {
  try {
    const dir = agentDir || defaultAgentDir()
    if (!dir || !kind) return
    const usage = response?.usage
    if (!usage || typeof usage !== 'object') return

    const input = count(usage.input ?? usage.inputTokens ?? usage.promptTokens)
    const output = count(usage.output ?? usage.outputTokens ?? usage.completionTokens)
    const cacheRead = count(usage.cacheRead ?? usage.cacheReadInputTokens)
    const cacheWrite = count(usage.cacheWrite ?? usage.cacheCreationInputTokens)
    const reasoning = count(usage.reasoning ?? usage.reasoningTokens)
    const reportedTotal = count(usage.totalTokens ?? usage.total)
    const total = reportedTotal || input + output + cacheRead + cacheWrite
    if (total <= 0) return

    const usageDir = join(dir, 'usage')
    mkdirSync(usageDir, { recursive: true })
    const entry = {
      ts: new Date().toISOString(),
      kind,
      provider: String(model?.provider ?? response?.provider ?? '').trim(),
      model: String(model?.id ?? response?.model ?? '').trim(),
      input,
      output,
      cacheRead,
      cacheWrite,
      reasoning,
      total,
    }
    appendFileSync(join(usageDir, 'background.jsonl'), `${JSON.stringify(entry)}\n`, 'utf8')
  } catch {
    // Usage logging must never interrupt background tasks.
  }
}
