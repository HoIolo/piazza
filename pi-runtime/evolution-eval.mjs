import { createHash } from 'node:crypto'

const resources = ['toolCalls', 'durationMs', 'tokens']
const counters = ['toolCalls', 'tokens', 'corrections']
const maxRegression = 1.05
const minSavings = 0.9

// Bind evidence to the exact selected policy and content. Object key order is
// immaterial, but changing the order of entries changes the rendered prompt.
export function recallKey(selected) {
  const stable = JSON.stringify(selected, (_, value) => {
    if (!value || typeof value !== 'object' || Array.isArray(value)) return value
    return Object.fromEntries(Object.keys(value).sort().map((key) => [key, value[key]]))
  })
  return createHash('sha256').update(stable).digest('hex')
}

function shadow(data) {
  return data?.mode === 'shadow' || data?.source === 'shadow' || data?.shadow === true
}

function validRun(run) {
  if (shadow(run) || typeof run?.success !== 'boolean') return false
  if (!Number.isFinite(run.durationMs) || run.durationMs < 0) return false
  return counters.every((key) => Number.isSafeInteger(run[key]) && run[key] >= 0)
}

function validate(pairs, reasons) {
  const seen = new Set()
  if (!Array.isArray(pairs)) {
    reasons.add('invalid_pairs')
    return []
  }
  const valid = []
  for (const pair of pairs) {
    const id = typeof pair?.caseId === 'string' && pair.caseId.trim()
    if (!id || shadow(pair) || !validRun(pair.baseline) || !validRun(pair.trial)) {
      reasons.add('invalid_pair')
    } else if (seen.has(id)) {
      reasons.add('duplicate_case')
    } else {
      seen.add(id)
      valid.push(pair)
    }
  }
  return valid
}

function totals(pairs, side) {
  const sum = { successes: 0, toolCalls: 0, durationMs: 0, tokens: 0, corrections: 0 }
  for (const pair of pairs) {
    const run = pair[side]
    sum.successes += Number(run.success)
    sum.corrections += run.corrections
    for (const key of resources) sum[key] += run[key]
  }
  return sum
}

function regressions(pairs, baseline, trial) {
  const reasons = []
  // A newly solved task cannot cancel a regression on another task.
  if (pairs.some((p) => p.baseline.success && !p.trial.success)) reasons.push('success_regression')
  if (pairs.some((p) => p.trial.corrections > p.baseline.corrections)) {
    reasons.push('correction_regression')
  }
  for (const key of resources) {
    if (trial[key] > baseline[key] * maxRegression) reasons.push(key + '_regression')
  }
  return reasons
}

function clearGain(pairs, baseline, trial) {
  if (trial.successes > baseline.successes) return true
  // Never award savings from ending early on failures, or from one huge outlier.
  const solved = pairs.filter((p) => p.baseline.success && p.trial.success)
  const before = totals(solved, 'baseline')
  const after = totals(solved, 'trial')
  if (after.corrections < before.corrections) return true
  return resources.some((key) => {
    const wins = solved.filter((p) => p.trial[key] < p.baseline[key]).length
    return wins > pairs.length / 2 && after[key] <= before[key] * minSavings
  })
}

// Exact two-sided McNemar test. Only discordant held-out tasks contribute.
// Log probabilities keep the binomial tail usable beyond 1024 cases.
function exactP(gained, lost) {
  const n = gained + lost
  if (Math.abs(gained - lost) < 2) return 1
  let logMass = -n * Math.LN2
  let tail = Math.exp(logMass)
  for (let i = 1; i <= Math.min(gained, lost); i++) {
    logMass += Math.log((n - i + 1) / i)
    tail += Math.exp(logMass)
  }
  return Math.min(1, 2 * tail)
}

function summarize(valid, clean) {
  const count = valid.length
  const baselineSuccesses = valid.filter((p) => p.baseline.success).length
  const trialSuccesses = valid.filter((p) => p.trial.success).length
  const gained = valid.filter((p) => !p.baseline.success && p.trial.success).length
  const lost = valid.filter((p) => p.baseline.success && !p.trial.success).length
  const netGain = gained - lost
  const pValue = clean ? exactP(gained, lost) : null
  const significantGain = clean && netGain > 0 && pValue <= 0.05
  return { count, baselineSuccesses, trialSuccesses, gained, lost, netGain, pValue, significantGain }
}

export function pairedStats(pairs) {
  const reasons = new Set()
  const valid = validate(pairs, reasons)
  return summarize(valid, reasons.size === 0)
}

// Call with paired, independently scored held-out cases for one recallKey only.
// Ordinary shadow runs have no observed trial outcome and cannot establish gain.
export function evaluatePairs(pairs, { minPairs = 10 } = {}) {
  const reasons = new Set()
  const valid = validate(pairs, reasons)
  const stats = summarize(valid, reasons.size === 0)
  const count = valid.length
  if (!Number.isSafeInteger(minPairs) || minPairs < 1) reasons.add('invalid_min_pairs')
  else if (count < minPairs) reasons.add('too_few_pairs')
  const baseline = totals(valid, 'baseline')
  const trial = totals(valid, 'trial')
  if ([...Object.values(baseline), ...Object.values(trial)].some((v) => v > Number.MAX_SAFE_INTEGER)) {
    reasons.add('invalid_totals')
  }
  for (const reason of regressions(valid, baseline, trial)) reasons.add(reason)
  if (!clearGain(valid, baseline, trial)) reasons.add('no_clear_gain')
  return { pass: reasons.size === 0, reasons: [...reasons], count, baseline, trial, stats }
}

// A tie is not a reason to roll back. Cost regressions need a repeatable sample.
export function shouldRollback(pairs) {
  const { reasons, count } = evaluatePairs(pairs, { minPairs: 3 })
  if (reasons.includes('success_regression') || reasons.includes('correction_regression')) return true
  return count >= 3 && resources.some((key) => reasons.includes(key + '_regression'))
}
