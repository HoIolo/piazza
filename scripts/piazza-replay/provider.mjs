import { homedir } from 'node:os'
import { join } from 'node:path'
import { repo } from './fixture.mjs'
import { resolveMemoryRoot, containsSensitiveSecret } from '../../pi-runtime/memory-store.mjs'
import { projectDir } from '../../pi-runtime/evolution-storage.mjs'
import { modelKey } from '../../pi-runtime/evolution-policy.mjs'

export function scope(provider, modelName) {
  if (!provider || !modelName) throw new Error('Specify --provider and --model')
  const agentDir = join(process.env.PIAZZA_DATA_DIR || join(homedir(), '.piazza'), 'agent')
  const root = resolveMemoryRoot(agentDir)
  const dir = projectDir(root, repo)
  return { cwd: repo, agentDir, provider, modelName, root, dir, model: modelKey(provider, modelName) }
}

export function checkText(text) {
  if (containsSensitiveSecret(text) || /\b(?:https?:\/\/[^\s/]+@|[a-z]:[\\/]Users[\\/]|\/Users\/)/i.test(text)) {
    throw new Error('Sensitive input blocked')
  }
}

export function deepseekPayload(data) {
  const payload = { ...data, temperature: 0, max_tokens: 16384, thinking: { type: 'disabled' } }
  delete payload.max_completion_tokens
  delete payload.reasoning_effort
  return payload
}

export async function connect(options, replay = false) {
  const { connectModel } = await import('../../src-native/resources/pi-runtime/evolution-provider.mjs')
  const send = await connectModel(options)
  return async ({ systemPrompt, messages }, maxTokens) => {
    if (containsSensitiveSecret(systemPrompt)) throw new Error('Sensitive memory blocked')
    checkText(messages.map(m => m.content).join('\n'))
    const start = performance.now()
    const wire = replay && options.modelName === 'DeepSeek Flash' ? deepseekPayload : undefined
    const response = await send({ systemPrompt, messages: messages.map(m => ({ ...m, timestamp: 1 })) }, maxTokens, wire)
    const durationMs = Math.round(performance.now() - start)
    const { input, output, cacheRead, cacheWrite } = response.usage
    const values = [input, output, cacheRead, cacheWrite]
    if (!values.every(x => Number.isSafeInteger(x) && x >= 0) || !output) throw new Error('Missing usage')
    const text = response.content.filter(c => c.type === 'text').map(c => c.text).join('\n').trim()
    if (!text) throw new Error('Missing answer')
    const tokens = input + output + cacheRead + cacheWrite
    return { text, input, output, cacheRead, cacheWrite, tokens, durationMs }
  }
}
