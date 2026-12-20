import assert from 'node:assert/strict'
import { test } from 'node:test'
import { cases } from './evolution-cases.mjs'
import { evaluatePairs, recallKey } from './evolution-eval.mjs'
import { renderReport } from './evolution-report.mjs'

const now = Date.UTC(2026, 11, 19)
const week = 7 * 86_400_000
const data = { now, mode: 'shadow', modelName: 'pi/mock-v1' }
const secret = 'UNPRINTABLE_PRIVATE_VALUE'

function run(gained) {
  const counter = { durationMs: 1000, toolCalls: 0, tokens: 120, corrections: 0 }
  const pairs = cases.map(({ caseId }, i) => ({
    caseId,
    baseline: { ...counter, success: i >= gained },
    trial: { ...counter, success: true, durationMs: 900 },
  }))
  const checks = pairs.map(({ caseId, baseline }) => ({
    caseId, testCount: 4, prompt: secret, trialEntries: [secret],
    baseline: { success: baseline.success, passed: baseline.success ? 4 : 3 },
    trial: { success: true, passed: 4, text: secret },
  }))
  const usage = pairs.flatMap(({ caseId }) => [
    { caseId, arm: 'baseline', input: 60, cacheWrite: 10, cacheRead: 30, output: 20 },
    { caseId, arm: 'trial', input: 20, cacheWrite: 10, cacheRead: 70, output: 20 },
  ])
  return {
    id: secret, project: secret, at: now, pairs, usage, digest: recallKey('strategy'),
    decision: evaluatePairs(pairs), evidence: { cases: checks, suiteHash: recallKey('suite') },
  }
}

test('empty reports and two adjacent 7 day windows leave unknown and aborted outcomes separate', () => {
  const row = { toolCalls: 4, cacheRead: 50, inputTokens: 40, cacheWrite: 10, session: secret }
  const rows = [
    { ...row, at: now + 1, outcome: 'failed' },
    { ...row, at: now, outcome: 'verified' },
    { ...row, at: now - 10, outcome: 'aborted' },
    { ...row, at: now - week + 1, outcome: 'unknown', correction: true },
    { ...row, at: now - week, outcome: 'failed' },
    { ...row, at: now - 2 * week + 1 },
    { ...row, at: now - 2 * week, outcome: 'verified' },
  ]
  const candidates = [{ status: 'eligible', content: secret }, { status: 'pending' }]
  const report = renderReport({ ...data, candidates, rows })
  assert.ok(report.includes('pi/mock-v1 · 影子模式 · 可评估候选 1/2 条'))
  assert.ok(report.includes('尚无成对实测'))
  assert.ok(report.includes('最近 7 天 | 3 | 1 | 0 | 1 | 1 | 1 | 4.0 | 50.0%'))
  assert.ok(report.includes('此前 7 天 | 2 | 0 | 1 | 0 | 1 | 0 | 4.0 | 50.0%'))
  assert.ok(!report.includes(secret))
  assert.ok(renderReport({ mode: 'off' }).includes('已关闭'))
})

test('latest round includes scores and resource use without answer or session details', () => {
  const report = renderReport({ ...data, runs: [run(6)], mode: 'active' })
  assert.ok(report.includes('已启用'))
  assert.ok(report.includes('本轮修复题通过率有统计显著提升'))
  assert.ok(report.includes('同题 | 16 | 10 → 16 | 6 | 0 | 6 | 0.0313 | 16'))
  assert.ok(report.includes('16.00 秒 → 14.40 秒'))
  assert.ok(report.includes('缓存命中率 30.0% → 70.0%'))
  assert.ok(report.includes('循环下标 | 3/4 | 4/4 | 新增 | 1'))
  assert.ok(!report.includes(secret))
})

test('repeating the same questions cannot turn a fluctuation into a significant gain', () => {
  const runs = [run(3), run(3), run(3), run(3)]
  runs[0].settings = { temperature: 1 }
  runs[1].evidence.suiteHash = 'different-suite'
  runs[2].pairs[0].caseId = secret
  runs[3].decision = { pass: false, reasons: ['no_significant_gain'] }
  const report = renderReport({ ...data, runs })
  assert.equal(report.split('不可比').length - 1, 3)
  assert.equal(report.split('13 → 16 | 3 | 0 | 3 | 0.250').length - 1, 4)
  assert.ok(report.includes('尚无充分证据'))
  assert.ok(report.includes('通过率增益不显著'))
  assert.ok(!report.includes(secret))
})

test('blocked decisions, missing data and unrecognized task labels fail closed', () => {
  const item = run(6)
  item.decision = { pass: false, reasons: ['unproven_candidate', secret] }
  item.evidence.cases[0].caseId = secret
  item.evidence.cases.push({ skipped: 'identical_context', caseId: secret })
  item.usage = []
  const report = renderReport({ ...data, modelName: '# ' + secret, runs: [item] })
  assert.ok(report.includes('尚无充分证据'))
  assert.ok(report.includes('候选命中或增益不足'))
  assert.ok(report.includes('缓存命中率 — → —'))
  assert.ok(report.includes('上下文相同，跳过'))
  assert.ok(!report.includes(secret))
})

test('full pass ties and all additional gate reasons render conservatively for model names with spaces', () => {
  const fixture = run(0)
  fixture.decision = { pass: false, reasons: [
    'no_significant_gain', 'unproven_candidate', 'incomplete_suite', 'inconsistent_evidence',
  ] }
  const report = renderReport({ ...data, modelName: 'DeepSeek Flash', runs: [fixture] })
  assert.ok(report.includes('DeepSeek Flash · 影子模式'))
  assert.ok(report.includes('16 → 16 | 0 | 0 | 0 | 1.00 |'))
  assert.ok(report.includes('尚无充分证据'))
  for (const message of ['通过率增益不显著', '候选命中或增益不足', '未完成整套题', '证据不一致']) {
    assert.ok(report.includes(message))
  }
  const modelName = 'sk-' + 'X'.repeat(28)
  assert.ok(!renderReport({ ...data, modelName }).includes(modelName))
})

test('isolated candidate effects use only the latest matched subset, never legacy pairs', () => {
  const fixture = run(6)
  assert.ok(renderReport({ ...data, runs: [fixture] }).includes('无法证明候选经验本身的贡献'))
  const latest = run(6)
  latest.controls = run(1).pairs.slice(0, 4)
  latest.controls[1].trial.success = false
  latest.decision = { pass: false, reasons: ['no_candidate_gain'] }
  const report = renderReport({ ...data, runs: [{ ...fixture, controls: fixture.pairs }, latest] })
  assert.ok(report.includes('移除 → 保留候选经验（4 题），通过 3 → 3，新增 1，退化 1，p = 1.00'))
  assert.ok(report.includes('候选经验的独立增益不足'))
  assert.ok(!report.includes('本轮有显著正向差异'))
  const positive = renderReport({ ...data, runs: [{ ...fixture, controls: fixture.pairs }] })
  assert.ok(positive.includes('p = 0.0313。本轮有显著正向差异'))
})
