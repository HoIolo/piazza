import { test } from 'node:test'
import assert from 'node:assert/strict'
import { evaluatePairs, pairedStats, recallKey, shouldRollback } from './evolution-eval.mjs'

function fixture(change = {}, count = 10) {
  return Array.from({ length: count }, (_, i) => {
    const baseline = { success: true, toolCalls: 10, tokens: 100, corrections: 0, durationMs: 1000 }
    return { caseId: 'task-' + i, baseline, trial: { ...baseline, ...change } }
  })
}

test('recall key is stable across object ordering and changes with content, version and ranking', () => {
  const a = { rev: 2, rules: [{ title: '字体', id: 'a' }, { id: 'b' }] }
  const b = { rules: [{ id: 'a', title: '字体' }, { id: 'b' }], rev: 2 }
  const key = recallKey(a)
  assert.match(key, /^[0-9a-f]{64}$/)
  assert.equal(key, recallKey(b))
  assert.equal(recallKey(a.rules), recallKey(b.rules))
  assert.notEqual(key, recallKey({ ...a, rev: 3 }))
  b.rules[0].title = '渲染'
  assert.notEqual(key, recallKey(b))
  assert.notEqual(key, recallKey({ ...a, rules: [...a.rules].reverse() }))
})

test('requires enough different paired tasks with no invalid or shadow data', () => {
  const pairs = fixture({ toolCalls: 9 })
  assert.ok(evaluatePairs(pairs).pass)
  assert.ok(!evaluatePairs(pairs.slice(1)).pass)
  assert.ok(evaluatePairs(pairs.slice(1), { minPairs: 9 }).pass)
  for (const minPairs of [0, -2, 1.5, NaN, Infinity, '0', null]) {
    assert.ok(!evaluatePairs(pairs, { minPairs }).pass)
  }
  const duplicate = evaluatePairs([...pairs, { ...pairs[0], caseId: ' task-0 ' }])
  assert.ok(!duplicate.pass && duplicate.reasons.includes('duplicate_case'))
  assert.equal(duplicate.count, 10)
  for (const invalid of [undefined, null, {}, [], [{ success: true }]]) {
    assert.ok(!evaluatePairs(invalid).pass)
    assert.ok(!shouldRollback(invalid))
  }
  const extra = { ...pairs[0], caseId: 'extra' }
  for (const record of [
    { ...extra, trial: null }, { ...extra, baseline: null }, { ...extra, caseId: ' ' },
    { ...extra, mode: 'shadow' }, { ...extra, trial: { ...extra.trial, source: 'shadow' } },
  ]) {
    assert.ok(!evaluatePairs([...pairs, record]).pass)
  }
})

test('missing and invalid metrics are never coerced to zero or truthy success', () => {
  for (const change of [
    { durationMs: -1 }, { durationMs: NaN }, { durationMs: Infinity }, { tokens: undefined },
    { tokens: 2.5 }, { success: 'yes' }, { corrections: null }, { toolCalls: -1 },
    { toolCalls: '1' }, { tokens: Number.MAX_SAFE_INTEGER },
  ]) {
    const pairs = fixture({ durationMs: 600.5, ...change })
    assert.ok(!evaluatePairs(pairs).pass)
  }
})

test('ties and tiny savings cannot qualify, broad savings can', () => {
  assert.ok(!evaluatePairs(fixture()).pass)
  assert.ok(!evaluatePairs(fixture({ tokens: 91 })).pass)
  const result = evaluatePairs(fixture({ durationMs: 900, tokens: 105 }))
  assert.deepEqual(result.reasons, [])
  assert.ok(result.pass)
  assert.equal(result.trial.durationMs, 9000)
  assert.equal(result.baseline.successes, 10)
  assert.equal(result.trial.tokens, 1050)
  const outlier = fixture()
  outlier[0].baseline.tokens = 10000
  assert.ok(!evaluatePairs(outlier).pass)
  const failures = fixture({ toolCalls: 1, success: false })
  for (const p of failures) p.baseline.success = false
  assert.ok(!evaluatePairs(failures).pass)
})

test('quality gains count, but cannot hide newly failed cases or corrections', () => {
  const pairs = fixture()
  pairs[0].baseline.success = false
  assert.ok(evaluatePairs(pairs).pass)
  pairs[1].trial.success = false
  assert.ok(evaluatePairs(pairs).reasons.includes('success_regression'))
  assert.ok(shouldRollback([pairs[1]]))
  const fewer = fixture()
  fewer[0].baseline.corrections = 2
  assert.ok(evaluatePairs(fewer).pass)
  fewer[1].trial.corrections = 1
  assert.ok(evaluatePairs(fewer).reasons.includes('correction_regression'))
  assert.ok(shouldRollback([fewer[1]]))
})

test('resource regressions block promotion, rollback waits for three paired tasks', () => {
  assert.ok(!shouldRollback(fixture()))
  for (const change of [{ durationMs: 1051 }, { tokens: 106 }, { toolCalls: 11 }]) {
    const pairs = fixture({ durationMs: 800, toolCalls: 5, ...change })
    assert.ok(!evaluatePairs(pairs).pass)
    assert.ok(!shouldRollback(pairs.slice(0, 2)))
    assert.ok(shouldRollback(pairs.slice(0, 3)))
  }
})

test('paired significance depends on recovered and lost cases, not unchanged successes', () => {
  const pairs = fixture()
  assert.equal(pairedStats(pairs).pValue, 1)
  for (let i = 0; i < 5; i++) pairs[i].baseline.success = false
  assert.equal(pairedStats(pairs).significantGain, false)
  pairs[5].baseline.success = false
  const stats = evaluatePairs(pairs).stats
  assert.equal(stats.netGain, 6)
  assert.equal(stats.significantGain, true)
  assert.ok(Math.abs(stats.pValue - 0.03125) < 1e-9)
  pairs[6].trial.success = false
  const mixed = pairedStats(pairs)
  assert.equal(mixed.lost, 1)
  assert.ok(Math.abs(mixed.pValue - 0.125) < 1e-9)
  assert.equal(pairedStats([...pairs, pairs[0]]).pValue, null)
})
