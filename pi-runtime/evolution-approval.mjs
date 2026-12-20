import { basename, join } from 'node:path'
import { readdirSync } from 'node:fs'
import { BENCH_CASES, BENCH_HASH } from './evolution-bench.mjs'
import { cases as tasks } from './evolution-cases.mjs'
import { evaluatePairs, recallKey, shouldRollback } from './evolution-eval.mjs'
import { entryKey, fingerprint, POLICY, SETTINGS } from './evolution-policy.mjs'
import { readJSON, saveJSON } from './evolution-storage.mjs'

const DAY = 86_400_000
const reportFile = (dir, id) => join(dir, 'reports', id + '.json')
const validId = id => typeof id === 'string' && /^[a-f0-9]{64}$/.test(id)
export const stateFile = dir => join(dir, 'policy.json')

function benefit(controls, cases, pairs) {
  const result = evaluatePairs(controls)
  if (!result.pass || !result.stats.significantGain) return false
  if (controls.length !== [...cases.values()].filter(c => c.control).length) return false
  return controls.every(p => {
    const c = cases.get(p.caseId)
    const original = pairs.find(pair => pair.caseId === p.caseId)
    return c?.control && original && recallKey(p.trial) === recallKey(original.trial) &&
      c.trial.contextHash !== c.control.contextHash &&
      supported({ ...c, baseline: c.control }, p)
  })
}

function complete(evidence, count) {
  if (evidence.suiteHash !== BENCH_HASH || evidence.skipped || count !== BENCH_CASES) return false
  if (evidence.cases.length !== BENCH_CASES) return false
  return tasks.every(({ caseId, tests }, i) => {
    const trace = evidence.cases[i]
    return trace.caseId === caseId && trace.testCount === tests.length && trace.testHash === recallKey(tests)
  })
}

export function decide({ pairs, evidence, entries, controls }) {
  const result = evaluatePairs(pairs)
  const { reasons, stats } = result
  if (!stats.significantGain) reasons.push('no_significant_gain')
  if (!complete(evidence, result.count)) reasons.push('incomplete_suite')
  const cases = new Map(evidence.cases.map(c => [c.caseId, c]))
  if (pairs.some(p => !supported(cases.get(p.caseId), p))) reasons.push('inconsistent_evidence')
  if (entries.length && !benefit(controls, cases, pairs)) reasons.push('no_candidate_gain')
  for (const entry of entries) {
    const seen = (controls ?? []).filter(p => cases.get(p.caseId)?.trialEntries.includes(entryKey(entry)))
    if (seen.length < 3 || !seen.some(p => !p.baseline.success && p.trial.success)) {
      reasons.push('unproven_candidate')
      break
    }
  }
  return { ...result, pass: reasons.length === 0 }
}

function supported(trace, pair) {
  return trace?.testCount > 0 && ['baseline', 'trial'].every(arm => {
    const r = trace[arm]
    return r?.success === pair[arm].success && r.success === (r.passed === trace.testCount) &&
      r.failedTests.length === trace.testCount - r.passed && pair[arm].tokens > 0
  })
}

export function saveRun(dir, data) {
  const run = { ...data, project: basename(dir), policy: POLICY, settings: SETTINGS, decision: decide(data) }
  const id = recallKey(run)
  saveJSON(reportFile(dir, id), { id, ...run })
  const state = readJSON(stateFile(dir))
  if (state?.mode === 'active' && state.model === data.model && state.digest === data.digest &&
      (shouldRollback(run.pairs) || shouldRollback(run.controls ?? []))) changeMode(dir, 'shadow', 'regression', id)
  return { id, ...run }
}

export function loadRun(dir, id) {
  if (!validId(id)) return null
  const report = readJSON(reportFile(dir, id))
  if (!report || report.id !== id || report.project !== basename(dir)) return null
  const { id: _, ...body } = report
  return recallKey(body) === id ? report : null
}

export function runsFor(dir, model) {
  let files
  try { files = readdirSync(join(dir, 'reports')) } catch { return [] }
  return files.map(name => loadRun(dir, name.replace(/\.json$/, '')))
    .filter(r => r?.model === model).sort((a, b) => a.at - b.at)
}

export function changeMode(dir, mode, reason = 'manual', id) {
  if (mode !== 'shadow' && mode !== 'off') throw new Error('INVALID_MODE')
  saveJSON(stateFile(dir), { mode, reason, id, at: Date.now() })
}

function fresh(run, now) {
  if (!Number.isSafeInteger(run.at) || now < run.at || now - run.at >= 14 * DAY) return false
  return run.entries.every(x => Date.parse(x.updatedAt) >= now - 14 * DAY)
}

export function validProof(run, snapshot, model, now = Date.now()) {
  if (!run || run.policy !== POLICY || run.model !== model || !fresh(run, now)) return false
  if (recallKey(run.settings) !== recallKey(SETTINGS)) return false
  return run.digest === fingerprint(snapshot, run.entries) && decide(run).pass
}

export function activeProof(dir, state, snapshot, model, now) {
  if (state?.mode !== 'active' || state.model !== model) return
  const run = loadRun(dir, state.id)
  if (!validProof(run, snapshot, model, now) || run.digest !== state.digest) return
  if (!run.entries.length) return run
  const fresh = readJSON(join(dir, 'candidates-' + model + '.json'))
  if (fresh?.at > state.at && run.entries.some(x =>
    !fresh.candidates.some(c => c.id === x.id && c.status === 'eligible'))) return
  return run
}

export function enable(dir, id, snapshot, model, entries) {
  const run = loadRun(dir, id)
  if (!validProof(run, snapshot, model) || run.digest !== fingerprint(snapshot, entries)) return false
  const later = runsFor(dir, model).some(r => r.at > run.at && r.digest === run.digest && !r.decision.pass)
  if (later) return false
  saveJSON(stateFile(dir), { mode: 'active', id, digest: run.digest, model, at: Date.now() })
  return true
}
