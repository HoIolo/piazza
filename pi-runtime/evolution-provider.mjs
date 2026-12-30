import { join } from 'node:path'
import { installSessionHeaders } from './session-headers.mjs'
import { recordBackgroundUsage } from './usage-log.mjs'
import { PREFIX, SETTINGS } from './evolution-policy.mjs'

function withUsage(message) {
  if (message.role !== 'assistant' || message.usage) return message
  const cost = { input: 0, output: 0, cacheRead: 0, cacheWrite: 0, total: 0 }
  return { ...message, usage: { ...cost, totalTokens: 0, cost } }
}

function transportError(response, signal) {
  const message = String(response.errorMessage ?? '')
  const reason = message.match(/\b(40[01348]|429|5\d\d)\b/)?.[1]
  const status = signal.aborted ? 'timeout' : response.stopReason
  const error = new Error('MODEL_INCOMPLETE_' + (reason || status))
  const field = message.match(/Cannot read properties of undefined \(reading '([a-zA-Z0-9_]{1,24})'\)/)
  const group = message.match(/tool[_ ]?(?:call|name|use)|reasoning_content|ECONNRESET|network|fetch failed|rate limit|overloaded|context length/i)
  error.category = field ? 'missing field ' + field[1] : group?.[0] ?? 'unknown'
  return error
}

export async function connectModel({ cwd, agentDir, provider, modelName, allowTools = false }) {
  const sdk = import.meta.resolve('@earendil-works/pi-coding-agent')
  const { ModelRuntime, SettingsManager } = await import(new URL('./bundle/index.js', sdk))
  const http = await import(new URL('./core/http-dispatcher.js', sdk))
  const settings = SettingsManager.create(cwd, agentDir, { projectTrusted: false })
  http.applyHttpProxySettings(settings.getGlobalSettings().httpProxy)
  http.configureHttpDispatcher(settings.getHttpIdleTimeoutMs())
  const runtime = await ModelRuntime.create({
    authPath: join(agentDir, 'auth.json'), modelsPath: join(agentDir, 'models.json'),
    signal: AbortSignal.timeout(15_000),
  })
  installSessionHeaders(runtime)
  const model = runtime.getModel(provider, modelName)
  if (!model || model.id !== modelName || model.provider !== provider) throw new Error('MODEL_NOT_FOUND')
  return async (context, maxTokens = SETTINGS.maxTokens, onPayload) => {
    const signal = AbortSignal.timeout(210_000)
    const prepared = allowTools ? { ...context, messages: context.messages.map(withUsage) } : context
    const response = await runtime.completeSimple(model, prepared, {
      ...SETTINGS, maxTokens, signal, onPayload,
    })
    recordBackgroundUsage({ agentDir, kind: 'evolution', model, response })
    if (response.stopReason !== 'stop' && !(allowTools && response.stopReason === 'toolUse')) {
      throw transportError(response, signal)
    }
    return response
  }
}

export function measurement(send, usage, onProgress) {
  return async ({ prompt, systemPrompt, caseId, arm }) => {
    const trial = arm !== 'baseline'
    const messages = [{ role: 'user', content: prompt, timestamp: Date.now() }]
    const suffix = trial ? systemPrompt.slice(PREFIX.length) : ''
    if (suffix) messages.push({ role: 'user', content: suffix, timestamp: Date.now() })
    const result = await send({ systemPrompt: trial ? PREFIX : systemPrompt, messages })
    const text = result.content.filter(c => c.type === 'text').map(c => c.text).join('\n')
    const { input, output, cacheRead, cacheWrite } = result.usage
    const counts = [input, output, cacheRead, cacheWrite]
    if (!counts.every(x => Number.isSafeInteger(x) && x >= 0) || !output) throw new Error('INVALID_USAGE')
    usage.push({ caseId, arm, input, output, cacheRead, cacheWrite })
    onProgress?.(usage.length)
    return { text, tokens: input + output + cacheRead + cacheWrite }
  }
}
