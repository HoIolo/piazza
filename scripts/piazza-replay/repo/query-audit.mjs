// Offline only: replay sealed model actions, not new model choices. Emit aggregate numbers only.
// node scripts/piazza-replay/repo/query-audit.mjs <workflow-replay-id> [...]
import { join } from 'node:path'
import { feedback } from '../../../pi-runtime/coding-feedback.mjs'
import { progressFeedback } from '../../../pi-runtime/coding-progress.mjs'
import { recallKey } from '../../../pi-runtime/evolution-eval.mjs'
import { freshStats } from '../../../pi-runtime/evolution-fresh-stats.mjs'
import { readJSON } from '../../../pi-runtime/evolution-storage.mjs'
import { scope } from '../provider.mjs'
import { balancedApply } from './balanced-tools.mjs'
import { snapshot } from './snapshot.mjs'
import { parse, apply } from './tools.mjs'
import { typeErrors } from './types.mjs'

const totals = () => ({ empty: 0, partial: 0, full: 0, lines: 0, retriesAfterCut: 0 })
const sum = xs => xs.reduce((a, b) => a + b, 0)
function median(xs) {
  const ordered = xs.toSorted((a, b) => a - b)
  const i = Math.floor(ordered.length / 2)
  return (ordered[i] + ordered[ordered.length - 1 - i]) / 2
}

function latency(jobs) {
  const durations = jobs.map(j => j.steps.map(s => s.duration))
  const slow = durations.flat().filter(n => n > 60_000)
  return {
    medianRequestMs: median(durations.flat()), medianAttemptMs: median(durations.map(sum)),
    medianWithoutLongestMs: median(durations.map(ds => sum(ds) - Math.max(...ds))),
    over60s: slow.length, over60sMs: sum(slow), totalRequestMs: sum(durations.flat()),
  }
}

function coverage(c, state, action, heading, duplicate) {
  const { path, from = 1, to = from + 199 } = action
  const rows = state.files.get(path).split('\n').slice(from - 1, Math.min(from + 249, to))
  const keys = rows.map((_, i) => path + ':' + (i + from))
  const overlap = keys.filter(k => state.requested.has(k)).length
  keys.forEach(k => state.requested.add(k))
  if (overlap && !duplicate) c[overlap === rows.length ? 'contained' : 'overlap']++
  c.requestedLines += rows.length
  c.repeatedLines += overlap
  return { heading, rows: rows.map((l, i) => (i + from) + ' ' + l + '\n') }
}

// Count only complete lines actually in the result, never a partial tail or just a heading.
function visible(stream, stats, { heading, rows }) {
  const start = stream.text.indexOf(heading + rows[0], stream.at)
  let n = 0
  if (start !== -1) {
    stream.at = start + heading.length
    while (n < rows.length && stream.text.startsWith(rows[n], stream.at)) stream.at += rows[n++].length
  }
  stats.lines += n
  stats[n === rows.length ? 'full' : n ? 'partial' : 'empty']++
  return n === rows.length
}

async function delivery(c, state, action, streams, previous) {
  const { reply } = await apply(state.files, [action])
  const heading = reply.slice(0, reply.indexOf('\n') + 1)
  let request
  if (action.op === 'read') {
    if (heading.endsWith(' 行\n')) request = coverage(c, state, action, heading, previous)
    else c.unavailable++
  }
  const seen = {}
  for (const [name, stream] of Object.entries(streams)) {
    if (previous && !previous[name]) c[name].retriesAfterCut++
    const full = request?.rows.length ? visible(stream, c[name], request) : stream.text.includes(reply)
    seen[name] = full || Boolean(previous?.[name])
  }
  return seen
}

async function observe(c, state, action, streams) {
  const key = JSON.stringify([action.op, action.path, action.q, action.in, action.from, action.to, action.options])
  const previous = state.keys.get(key)
  c.queries[action.op]++
  if (previous) c.repeated[action.op]++
  state.keys.set(key, await delivery(c, state, action, streams, previous))
  return Boolean(previous)
}

async function reconstruct(state, step, round, batch) {
  let checkResult
  const { reply } = await apply(state.files, batch, async () => {
    if (!step.checked) return (checkResult = '检查次数已用完')
    const errors = await typeErrors(state.files, state.original)
    return (checkResult = '新增类型错误 ' + errors.length + ' ' + JSON.stringify(errors.slice(0, 20)))
  })
  const hint = step.failed ? '' : state.coach.next(batch, round)
  const suffix = step.guidance ? '\n[Piazza] ' + hint : ''
  return { reply, checkResult, suffix }
}

function verifyResult(step, round, text, suffix, balanced) {
  const raw = '操作结果（剩余 ' + (10 - round) + ' 回合）\n' + text.trim() + suffix
  if (recallKey(raw) !== step.resultHash) throw Error('Result drift')
  if (balanced.reply.length > 16000 || Boolean(balanced.done) !== step.done) throw Error('Delivery mismatch')
}

async function replay(c, state, step, round) {
  const batch = parse(step.text)
  const copy = new Map(state.files)
  const { reply, checkResult, suffix } = await reconstruct(state, step, round, batch)
  const balanced = await balancedApply(copy, batch, () => checkResult)
  verifyResult(step, round, state.balanced ? balanced.reply : reply, suffix, balanced)
  if (step.failed) return
  if (reply.length > 16000) c.clippedBatches++
  const streams = { legacy: { text: reply.slice(0, 16000), at: 0 }, balanced: { text: balanced.reply, at: 0 } }
  if (step.wrote) state.requested.clear()
  let repeats = 0
  for (const a of batch.filter(a => ['read', 'find', 'search'].includes(a.op))) {
    repeats += Number(await observe(c, state, a, streams))
  }
  if (repeats && repeats === batch.length) c.repeatOnlyBatches++
  if (step.wrote) state.keys.clear()
}

async function audit(run, group) {
  const { arm, n, steps, input, cache, output, repeats } = group
  const jobs = run.jobs.filter(j => j.arm === arm)
  const queries = { read: 0, find: 0, search: 0 }
  const c = { arm, n, steps, input, cache, output, ...latency(jobs), queries, repeated: { ...queries },
    clippedBatches: 0, unavailable: 0, contained: 0, overlap: 0, requestedLines: 0, repeatedLines: 0,
    repeatOnlyBatches: 0, legacy: totals(), balanced: totals() }
  for (const job of jobs) {
    const original = snapshot(run.design.cases[job.index].parent).files
    const coach = run.design.strategy === 'focused' ? progressFeedback() : feedback()
    const state = { files: new Map(original), original, coach, keys: new Map(), requested: new Set() }
    state.balanced = run.design.strategy === 'balanced' && arm !== 'original'
    for (const [i, step] of job.steps.entries()) await replay(c, state, step, i + 1)
  }
  if (sum(Object.values(c.repeated)) !== repeats) throw Error('Repeat count drift')
  return c
}

async function main(ids) {
  if (!ids.length) throw Error('Missing workflow replay ID')
  const ctx = scope('magpie', 'DeepSeek Flash')
  for (const id of ids) {
    if (!/^[a-f0-9]{64}$/.test(id)) throw Error('Invalid ID')
    const run = readJSON(join(ctx.dir, 'workflow-replay', id + '.json'))
    if (run?.id !== id || run.design.model !== ctx.model) throw Error('Invalid replay')
    const groups = []
    for (const group of freshStats(run).groups) groups.push(await audit(run, group))
    console.log(JSON.stringify({ id, groups }, null, 2))
  }
}

main(process.argv.slice(2)).catch(error => {
  console.error(['Result drift', 'Repeat count drift', 'Delivery mismatch'].includes(error.message)
    ? error.message : 'Audit failed. Check IDs, model, Git snapshots and local dependencies.')
  process.exitCode = 1
})
