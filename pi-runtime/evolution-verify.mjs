import { runBench } from './evolution-bench.mjs'
import { decide } from './evolution-approval.mjs'
import { recallKey } from './evolution-eval.mjs'
import { contextsFor, fingerprint, POLICY, SETTINGS } from './evolution-policy.mjs'

function plan(trace) {
  const { order, trialEntries, caseId, promptHash, testHash, testCount } = trace
  return { order, trialEntries, caseId, promptHash, testHash, testCount,
    contexts: order.map(arm => trace[arm]?.contextHash) }
}

function usageMatches(run) {
  const expected = run.evidence.cases.flatMap(c => c.order.map(arm => [c.caseId, arm]))
  if (run.usage.length !== expected.length) return false
  return expected.every(([caseId, arm], i) => {
    const u = run.usage[i]
    if (u.caseId !== caseId || u.arm !== arm) return false
    const pair = arm === 'control' ? run.controls.find(p => p.caseId === caseId) :
      run.pairs.find(p => p.caseId === caseId)
    return u.input + u.output + u.cacheRead + u.cacheWrite === pair[arm === 'control' ? 'baseline' : arm].tokens
  })
}

// Check the local record and rebuild only the request plan. No inference, no
// regrading from hashes. Test scores cannot be recovered from answer hashes.
export async function verifyRun(run, snapshot, model) {
  if (!run || run.model !== model || run.policy !== POLICY) return false
  if (run.digest !== fingerprint(snapshot, run.entries)) return false
  if (recallKey(SETTINGS) !== recallKey(run.settings) || !usageMatches(run)) return false
  const res = await runBench({
    contexts: contextsFor(snapshot, run.entries, run.at),
    complete: async () => ({ text: '', tokens: 1 }),
  })
  return recallKey(res.evidence.cases.map(plan)) === recallKey(run.evidence.cases.map(plan)) &&
    recallKey(decide(run)) === recallKey(run.decision)
}
