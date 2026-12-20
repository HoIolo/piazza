const queries = new Set(['read', 'find', 'grep', 'ls'])
const source = /\.(?:[cm]?[jt]sx?|css|scss|rs|py|go|java|kt|c|cpp|h|hpp|cs|swift|vue|svelte|html|json|toml|ya?ml|md|txt|sh|ps1)$/i

function keyOf(name, input, ctx) {
  if (name === 'read' && !source.test(input.path)) return
  const args = Object.keys(input).sort().map(k => [k, input[k]])
  const key = JSON.stringify([name, ctx?.cwd, args])
  if (key.length <= 4096) return key
}

// Only called from the original definition's execute, downstream of Pi's
// validation and approval hooks. Never keep a completed read or shell result.
function matches(first, signal, ctx) {
  return first.signal === signal && first.model === ctx?.model
}

function executeOnce(running, name, args, run) {
  const [, input, signal, , ctx] = args
  if (signal?.aborted) return run()
  let key
  try { key = keyOf(name, input, ctx) } catch { return run() }
  if (!key) return run()
  const first = running.get(key)
  if (first) {
    if (!matches(first, signal, ctx)) return run()
    return first.result.then(value => structuredClone(value))
  }
  if (running.size >= 32) return run()
  const result = Promise.resolve(run()).finally(() => running.delete(key))
  running.set(key, { result, signal, model: ctx?.model })
  return result
}

export function codingBatch() {
  const wrapped = new WeakSet()
  let active
  function bind(definition, name) {
    if (wrapped.has(definition)) return
    const original = definition.execute
    if (typeof original !== 'function') return
    definition.execute = function (...args) {
      const run = () => original.apply(this, args)
      if (!active || active.calls.get(args[0]) !== name) return run()
      return executeOnce(active.running, name, args, run)
    }
    wrapped.add(definition)
  }
  function attach(session) {
    const available = new Set()
    for (const { name, sourceInfo } of session.getAllTools()) {
      if (!queries.has(name) || sourceInfo?.source !== 'builtin') continue
      const definition = session.getToolDefinition(name)
      if (!definition || definition.name !== name) continue
      bind(definition, name)
      available.add(name)
    }
    return available
  }
  return {
    attach,
    start() { active = { calls: new Map(), running: new Map() } },
    stop() { active = undefined },
    record(id, name) { active?.calls.set(id, name) },
    contains(id, name) { return active?.calls.get(id) === name },
  }
}
