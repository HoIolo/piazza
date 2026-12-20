import { test } from 'node:test'
import assert from 'node:assert/strict'
import { repoStats } from './evolution-repo-stats.mjs'
import { repoReport } from './evolution-repo-report.mjs'
import { recallKey } from './evolution-eval.mjs'
import { diagnostics } from '../scripts/piazza-replay/repo/diagnostics.mjs'

function arm(success, text) {
  const result = {
    success, passed: success ? 5 : 4, total: 5, errors: [], paths: ['a', 'b'], completed: true,
    failedTests: success ? [] : [4], located: ['a'], regressions: [],
  }
  const usage = { input: 10, cacheRead: 100, cacheWrite: 50, output: 40 }
  return { steps: [{ duration: 100, actions: [{ op: 'read' }], failures: [], text, usage }], result }
}

function build() {
  const pre = { success: false, passed: 3, total: 5 }
  const post = { success: true, passed: 5, total: 5 }
  const base = { title: '样例', pre, post, ordinary: 'same' }
  const cases = [
    { ...base, commit: 'b'.repeat(40), source: 'a'.repeat(40), augmented: 'extended', kind: 'review' },
    { ...base, commit: 'c'.repeat(40), augmented: 'same' },
  ]
  const pairs = [1, 2, 3].map(round => ({
    index: 0, round, baseline: arm(round === 1, 'hidden'), trial: arm(round > 1, 'another-hidden'),
  }))
  pairs.push({ index: 1, round: 1, baseline: arm(true), trial: arm(false) })
  return { at: 1000, pairs, design: { cases } }
}
const seal = body => ({ ...body, id: recallKey(body) })

test('a multi-file run counts each matched issue once and separates identical controls and usage', () => {
  const run = seal(build())
  const { matched, control } = repoStats(run)
  assert.equal(matched.stats.count, 1)
  assert.equal(matched.stats.gained, 1)
  assert.equal(matched.stats.pValue, 1)
  assert.equal(control.flips, 1)
  assert.equal(matched.trial.input, 480)
  assert.equal(matched.trial.tokens, 600)
  const text = repoReport(run)
  assert.match(text, /线索 aaaaaaa/)
  assert.doesNotMatch(text, /hidden|undefined|NaN/)
})

test('modified logs, missing pairs and overlapping source commits cannot be reported', () => {
  const run = seal(build())
  run.pairs[0].trial.steps[0].text = 'new'
  assert.throws(() => repoStats(run), /mismatch/)
  const data = build()
  data.pairs.shift()
  assert.throws(() => repoStats(seal(data)), /Invalid/)
  data.design.cases[1].commit = data.design.cases[0].source
  assert.throws(() => repoStats(seal(data)), /overlap/)
})

test('post hoc continuation is labeled, never pooled with the original attempts', () => {
  const body = build()
  const steps = body.pairs[1].trial.steps
  for (let i = 1; i < 15; i++) steps.push(steps[0])
  assert.throws(() => repoStats(seal(body)), /Invalid/)
  const report = repoReport(seal({ ...body, base: 'e'.repeat(64) }))
  assert.match(report, /统一追加/)
  assert.match(report, /不能作为独立实验/)
})

test('diagnostics distinguish initial edits, late first edits and attempts that only read', () => {
  const body = build()
  for (const task of body.design.cases) task.pre.failedTests = [1, 2]
  const early = body.pairs[0].trial.steps
  const late = body.pairs[1].trial.steps
  early[0].actions.push({ op: 'edit' })
  const read = late[0]
  for (let i = 1; i < 10; i++) late.push(read)
  late.push({ ...read, actions: [{ op: 'create' }, { op: 'edit' }] })
  const report = diagnostics(seal({ ...body, base: 'e'.repeat(64) }))
  assert.match(report, /\| 命中 \| 试验 \| 3 \| 0\.1 \| 1\.1 \|/)
  assert.match(report, /\| 命中 \| 试验 \| 1 \| 0 \| 0 \| 1 \| 1 \|/)
  assert.match(report, /\| 命中 \| 基线 \| 0 \| 0 \| 0 \| 0 \| 3 \|/)
})
