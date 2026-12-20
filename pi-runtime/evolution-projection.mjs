import { PREFIX, makeSelector } from './evolution-policy.mjs'

function fits(recall, hits, used) {
  return recall.cost > 0 && used + recall.cost <= 700 && recall.hits.every(id => !hits.includes(id))
}

// Transient LLM projection. No history writes or SDK context hook in shadow.
// Preserve prior insertion points to keep the prefix identical on tool loops.
export function createProjection(pi) {
  let proof, select, unsubscribe, pending
  const anchors = []
  const reset = () => {
    unsubscribe?.()
    unsubscribe = proof = select = pending = undefined
    anchors.length = 0
  }

  function project({ messages }) {
    if (!proof || !Array.isArray(messages)) return
    if (pending) {
      const user = messages.findLast(m => m.role === 'user')
      if (!Number.isFinite(user?.timestamp)) return
      anchors.push({ ...pending, timestamp: user.timestamp })
      pending = undefined
    }
    if (!anchors.length) return
    const result = messages.slice()
    for (const anchor of anchors) {
      const i = result.findIndex(m => m.role === 'user' && m.timestamp === anchor.timestamp)
      if (i < 0) continue
      result.splice(i + 1, 0, {
        role: 'user', content: [{ type: 'text', text: anchor.suffix }], timestamp: anchor.timestamp,
      })
    }
    return { messages: result }
  }

  function apply(run, snapshot, query, now) {
    if (proof !== run.id) {
      reset()
      proof = run.id
      select = makeSelector(snapshot, run.entries)
    }
    pending = undefined
    const hits = anchors.flatMap(a => a.hits)
    const used = anchors.reduce((n, a) => n + a.cost, 0)
    const recall = select(query, now, anchors.flatMap(a => a.selected))
    if (fits(recall, hits, used)) {
      if (!unsubscribe) unsubscribe = pi.on('context', project)
      pending = { hits: recall.hits, cost: recall.cost, suffix: recall.suffix, selected: recall.selected }
    }
    const block = snapshot.handoff ? PREFIX + '\n\n' + snapshot.handoff : PREFIX
    return { block, hits: hits.concat(pending?.hits ?? []), cost: used + (pending?.cost ?? 0) }
  }
  return { reset, apply }
}
