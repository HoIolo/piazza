import { randomUUID } from 'node:crypto'

const sessionValue = '{{sessionId}}'

// Pi merges provider, model and per-call headers before transformHeaders. Resolve
// only whole values, leaving secrets, request overrides and other providers alone.
function resolveHeaders(headers, affinity, sessionId) {
  const names = Object.keys(headers)
  const dynamic = names.filter(name => headers[name] === sessionValue)
  const addAffinity = affinity && !names.some(name => name.toLowerCase() === affinity)
  if (!dynamic.length && !addAffinity) return headers
  const resolved = { ...headers }
  for (const name of dynamic) resolved[name] = sessionId
  if (addAffinity) resolved[affinity] = sessionId
  return resolved
}

// The SDK supplies its own sessionId for agent loops (including subagents).
// Title/memory requests share the owning session. A standalone worker has no
// session manager, so retain one id across its retries, never across workers.
export function installSessionHeaders(runtime, sessionManager) {
  let fallback
  for (const method of ['streamSimple', 'stream']) {
    const stream = runtime[method].bind(runtime)
    runtime[method] = (model, context, options = {}) => {
      // Pi calls streamSimple again with the actual destination after routing.
      if (model.api === 'pi-virtual') return stream(model, context, options)
      const sessionId = options.sessionId || sessionManager?.getSessionId() || (fallback ??= randomUUID())
      // Pi suppresses affinity with prompt caching disabled (e.g. compaction)
      // or without a cache key. Honor explicit opt-in without enabling caching.
      const needsAffinity = model.compat?.sendSessionAffinityHeaders === true &&
        (model.api === 'openai-completions' || model.api === 'anthropic-messages') &&
        (!options.sessionId || options.cacheRetention === 'none')
      const affinity = needsAffinity &&
        (model.compat?.sessionAffinityFormat === 'openrouter' ? 'x-session-id' : 'x-session-affinity')
      return stream(model, context, {
        ...options,
        transformHeaders(headers) {
          const resolved = resolveHeaders(headers, affinity, sessionId)
          return options.transformHeaders ? options.transformHeaders(resolved) : resolved
        },
      })
    }
  }
}
