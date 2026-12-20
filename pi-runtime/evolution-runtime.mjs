import { randomUUID } from 'node:crypto'
import { join } from 'node:path'
import { setImmediate as defer } from 'node:timers/promises'
import { recallKey } from './evolution-eval.mjs'
import { createMetrics } from './evolution-metrics.mjs'
import { matchWorkflow } from './evolution-optin.mjs'
import { lessonFromTurn } from './evolution-outcomes.mjs'
import { pickLesson } from './evolution-lessons.mjs'
import { classifyTask } from './evolution-candidates.mjs'
import { eligibleEntries, makeSelector, modelKey, POLICY } from './evolution-policy.mjs'
import { createProjection } from './evolution-projection.mjs'
import { appendObservation, projectDir, readJSON } from './evolution-storage.mjs'

function modeFor(dir) {
  const env = process.env.PIAZZA_EVOLUTION_MODE
  if (env === 'off' || env === 'shadow') return { mode: env }
  return readJSON(join(dir, 'policy.json')) ?? { mode: 'shadow' }
}

function catalog(dir, model) {
  return readJSON(join(dir, 'candidates-' + model + '.json'))
}

function shadowLessons(dir, model, latest, at) {
  const history = readJSON(join(dir, 'replay', 'lessons-' + model + '.json'))
  const extra = readJSON(join(dir, 'repo-replay', 'lessons-' + model + '.json'))
  const local = Array.isArray(latest?.lessons) ? latest.lessons.slice(0, 48) : []
  const prior = Array.isArray(history?.lessons) && history.model === model ? history.lessons.slice(0, 24) : []
  const more = Array.isArray(extra?.lessons) && extra.model === model ? extra.lessons.slice(0, 24) : []
  return local.filter(x => x.session && x.at >= at - 14 * 86400000 && x.at <= at).concat(prior, more)
}

function shadowSelector(dir) {
  const selectors = new WeakMap()
  return (snapshot, model, at) => {
    const cached = selectors.get(snapshot)
    if (cached?.model === model && at < cached.until) return cached.select
    const latest = catalog(dir, model)
    const list = Array.isArray(latest?.candidates) ? latest.candidates.slice(0, 24) : []
    const entries = eligibleEntries(list).filter(x => Date.parse(x.updatedAt) >= at - 14 * 86400000)
    const memory = makeSelector(snapshot, entries, { long: true })
    const lessons = shadowLessons(dir, model, latest, at)
    const select = (query, now, session) => {
      const eligible = lessons.filter(x => x.session !== session && (!x.session || x.at >= now - 14 * 86400000))
      const matched = pickLesson(eligible, query)
      const origin = matched && (matched.item.session ? 'local' : 'git')
      const flow = matchWorkflow(latest, query, now, session)
      return { ...memory(query, now), experience: matched?.id, origin, kind: matched?.kind, flow }
    }
    selectors.set(snapshot, { select, model, until: at + 15 * 60000 })
    return select
  }
}

function makeWriter(dir, gate) {
  const selector = shadowSelector(dir)
  return async (turn, stats, at, last) => {
    await defer()
    if (gate && !gate.after()) return
    const { snapshot, query, session, model, mode, proof } = turn
    const start = performance.now()
    const key = recallKey([dir, session])
    const hit = turn.hit ?? selector(snapshot, model, at)(query, at, key)
    const recallMs = turn.recallMs ?? Math.round((performance.now() - start) * 1000) / 1000
    const row = {
      v: 1, id: randomUUID(), at, session: key, model, mode, proof,
      policy: mode === 'shadow' ? 'piazza-workflow-shadow-v4' : POLICY, workflowHit: hit.flow,
      domain: classifyTask(query), hits: hit.hits, bytes: hit.cost,
      experience: hit.experience, experienceOrigin: hit.origin, experienceKind: hit.kind,
      lesson: mode === 'shadow' ? lessonFromTurn({ messages: [last] }, stats) ?? undefined : undefined,
      legacyBytes: Buffer.byteLength(snapshot.block), recallMs, ...stats,
    }
    await appendObservation(dir, row)
    if (stats.evidence.length || stats.correction) {
      const { scheduleCandidates } = await import('./evolution-background.mjs')
      await scheduleCandidates(dir, model)
    }
  }
}

async function approved(dir, state, turn, now) {
  if (state.mode !== 'active' || state.model !== turn.model) return
  const { activeProof } = await import('./evolution-approval.mjs')
  return activeProof(dir, state, turn.snapshot, turn.model, now)
}

function userTurn(event, session, model) {
  return session && model?.id && model?.provider && event?.messageType !== 'custom' &&
    typeof event?.prompt === 'string'
}

function observe(pi, metrics, pending, reset, enabled) {
  for (const name of ['tool_execution_start', 'tool_execution_end', 'message_end']) {
    pi.on(name, event => {
      if (!enabled()) return
      try { metrics.event(event) } catch { reset() }
    })
  }
  pi.on('session_shutdown', async () => {
    reset()
    await Promise.allSettled([...pending])
  })
}

export function createEvolution(pi, root, cwd, { shadowOnly = false, gate } = {}) {
  const dir = cwd?.trim() && projectDir(root, cwd)
  const projection = createProjection(pi)
  const writer = makeWriter(dir, gate)
  const metrics = createMetrics()
  const pending = new Set()
  let current

  function reset() {
    current = undefined
    projection.reset()
  }

  async function begin(event, snapshot, session, model) {
    current = undefined
    if (!dir || !userTurn(event, session, model) || (gate && !gate.before())) return reset()
    const state = modeFor(dir)
    if (state.mode === 'off') return reset()
    const query = event.prompt.slice(0, 2048)
    const key = modelKey(model.provider, model.id)
    const turn = { query, snapshot, session, model: key, mode: 'shadow' }
    const now = Date.now()
    const run = shadowOnly ? undefined : await approved(dir, state, turn, now)
    if (run) {
      const start = performance.now()
      turn.hit = projection.apply(run, snapshot, query, now)
      turn.recallMs = Math.round((performance.now() - start) * 1000) / 1000
      turn.proof = run.id
      turn.mode = 'active'
    } else projection.reset()
    current = turn
    metrics.start({ prompt: query })
    return turn.hit?.block
  }

  function end(event) {
    const turn = current
    current = undefined
    if (!turn || pending.size >= 8) return
    try {
      const stats = metrics.finish(event)
      const task = writer(turn, stats, Date.now(), event?.messages?.at(-1)).catch(() => {}).finally(() => pending.delete(task))
      pending.add(task)
    } catch { /* Never block the session on optional telemetry. */ }
  }

  observe(pi, metrics, pending, reset, () => current)
  return {
    reset, end, compact: () => projection.reset(),
    async start(...args) {
      try { return await begin(...args) } catch { reset() }
    },
  }
}
