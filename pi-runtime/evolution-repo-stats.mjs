import { recallKey, pairedStats } from './evolution-eval.mjs'

const sum = (rows, fn) => rows.reduce((s, row) => s + Number(fn(row)), 0)
const valid = n => Number.isSafeInteger(n) && n >= 0
const sides = ['baseline', 'trial']

function validateAttempt({ steps, result: r }, item, limit) {
  if (!steps.length || steps.length > limit || !r || !valid(r.passed) || r.total !== item.post.total) return false
  if (r.passed !== r.total - new Set(r.failedTests).size) return false
  if (r.success !== (r.passed === r.total && !r.errors.length)) return false
  return steps.every(s => valid(s.duration) && [s.usage.input, s.usage.cacheRead, s.usage.cacheWrite, s.usage.output].every(valid))
}

function validatePairs(pairs, item, limit) {
  const size = item.source ? 3 : 1
  const rounds = pairs.map(p => p.round).sort().join()
  if (pairs.length !== size || rounds !== (item.source ? '1,2,3' : '1')) return false
  if ((item.ordinary !== item.augmented) !== Boolean(item.source)) return false
  if (item.pre.success || !item.post.success || item.pre.total !== item.post.total) return false
  return pairs.every(p => sides.every(side => validateAttempt(p[side], item, limit)))
}

function summarize(attempts) {
  const steps = attempts.flatMap(t => t.steps)
  const passed = sum(attempts, t => t.result.success)
  const cache = sum(steps, s => s.usage.cacheRead)
  const input = cache + sum(steps, s => s.usage.input + s.usage.cacheWrite)
  const output = sum(steps, s => s.usage.output)
  return {
    count: attempts.length, passed, success: passed > attempts.length / 2, toolCalls: steps.length,
    tokens: input + output, input, cache, output, durationMs: sum(steps, s => s.duration), corrections: 0,
    commands: sum(steps, s => s.actions.length), retries: sum(steps, s => s.failures.length),
    multi: sum(attempts, t => t.result.paths.length > 1),
    located: sum(attempts, t => t.result.located.length > 1),
    typeFailed: sum(attempts, t => t.result.errors.length > 0),
    behaviorPassed: sum(attempts, t => t.result.failedTests.length === 0),
    checks: sum(attempts, t => t.result.passed), of: sum(attempts, t => t.result.total),
    regressions: sum(attempts, t => t.result.regressions.length > 0),
    unfinished: sum(attempts, t => !t.result.completed),
  }
}

function section(cases) {
  const pairs = cases.flatMap(row => row.pairs)
  const arm = side => summarize(pairs.map(p => p[side]))
  const flips = pairs.filter(p => p.baseline.result.success !== p.trial.result.success).length
  return { cases, stats: pairedStats(cases), baseline: arm('baseline'), trial: arm('trial'), flips }
}

export function repoStats(run) {
  const { id, ...record } = run
  if (id !== recallKey(record)) throw Error('Evidence mismatch')
  const { cases } = record.design
  const commits = new Set(cases.map(x => x.commit))
  if (!cases.length || commits.size !== cases.length || cases.some(a => commits.has(a.source))) {
    throw Error('Duplicate or overlapping commits')
  }
  if (run.pairs.some(p => !Number.isInteger(p.index) || !cases[p.index])) throw Error('Unknown case')
  const all = cases.map((item, index) => {
    const pairs = record.pairs.filter(p => p.index === index)
    if (!validatePairs(pairs, item, run.base ? 15 : 10)) throw Error('Invalid case')
    const arm = side => summarize(pairs.map(p => p[side]))
    return { item, pairs, caseId: item.commit, baseline: arm('baseline'), trial: arm('trial') }
  })
  return { all, matched: section(all.filter(row => row.item.source)), control: section(all.filter(row => !row.item.source)) }
}
