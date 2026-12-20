import assert from 'node:assert/strict'
import { test } from 'node:test'
import { report } from './report.mjs'
import { timeline } from '../../pi-runtime/evolution-replay-report.mjs'

const source = 'f'.repeat(40)
const run = cases => ({
  id: 'a'.repeat(64), systemHash: 'b'.repeat(64), suiteHash: 'c'.repeat(64),
  modelName: 'DeepSeek Flash', provider: 'magpie', at: 1_800_000_000_000, rounds: 3,
  learned: [{ commit: source, problem: 'hidden problem', fix: 'hidden fix' }], cases,
})

test('compare historic cohorts separately when the memory or matched tasks change', () => {
  const latest = run([bug(1, 1, 3)])
  const text = timeline([run([bug(1, 1, 1, false)]), { ...latest, systemHash: 'd'.repeat(64) }, latest])
  assert.equal(text.match(/条件有变/g).length, 2)
  assert.ok(text.includes('| 同条件 | 1 |'))
  assert.doesNotMatch(text, /hidden problem/)
})

function arm(contextHash, success) {
  return {
    success: Boolean(success), passed: success ? 5 : 3, failedTests: success ? [] : [3, 4],
    durationMs: 1000, tokens: 120, input: 40, output: 20, cacheRead: 50, cacheWrite: 10,
    contextHash, responseHash: 'hidden response',
  }
}

function bug(i, baseline, trial, matched = true) {
  const commit = i.toString(16).padStart(7, '0')
  return {
    id: 'case' + i, commit, title: '案例' + i, file: 'private-file', parent: 'parent',
    total: 5, brokenPassed: 2, fixedPassed: 5, lessons: matched ? [source] : [],
    attempts: [1, 2, 3].map(round => ({
      round, baseline: arm('base', round <= baseline), trial: arm(matched ? 'extra' : 'base', round <= trial),
    })),
  }
}

test('one vote per commit, matched evidence excludes same-prompt noise', () => {
  const text = report(run([bug(1, 1, 2), bug(2, 2, 3), bug(3, 3, 0, false)]))
  assert.match(text, /DeepSeek Flash/)
  assert.match(text, /2\/3 题命中/)
  assert.match(text, /按题通过 1\/2 → 2\/2，新增 1，回退 0，持平 1。双侧 McNemar 精确检验 p = 1/)
  assert.match(text, /3\/3 对请求的通过结果不同/)
  assert.match(text, /案例1 \| 0000001 \| 2 → 5 \/ 5 \| ffffffffff \| 1\/3 \| 2\/3 \| 新增/)
  assert.match(text, /全部 \| 基线 \| 6\/9 \(66.7%\) \| 900 \| 450 \| 50.0% \| 180 \| 1080 \| 9.00 秒 \| 1.00 秒/)
  assert.match(text, /命中 \| 试验 \| 5\/6 \(83.3%\)/)
  assert.doesNotMatch(text, /hidden|private-file/)
})

test('three attempts per bug must not inflate the significance of two wins', () => {
  const text = report(run([bug(1, 0, 3), bug(2, 0, 3)]))
  assert.match(text, /p = 0.5/)
  assert.match(text, /本轮没有足够证据/)
  assert.doesNotMatch(text, /显著提高/)
})

test('significant gain or decline remains scoped to the matched commits', () => {
  const six = (a, b) => report(run(Array.from({ length: 6 }, (_, i) => bug(i, a, b))))
  assert.match(six(0, 2), /显著提高/)
  assert.match(six(0, 2), /p = 0.03125/)
  assert.match(six(3, 1), /显著下降/)
  assert.match(six(3, 1), /回退 6/)
})

test('all controls cannot yield a learning claim', () => {
  const text = report(run([bug(1, 0, 3, false)]))
  assert.match(text, /没有命中经验/)
  assert.doesNotMatch(text, /p =|NaN|Infinity/)
})

test('a high baseline limits the detectable gain and repeated hits are not distinct lessons', () => {
  const text = report(run([bug(1, 2, 3), bug(2, 3, 3)]))
  assert.match(text, /基线按题全通过/)
  assert.match(text, /共使用 1 条不同来源/)
  assert.match(report(run([bug(1, 1, 3)])), /基线未通过的题少于 6 道/)
})

test('refuse duplicate, incomplete, leaked or non-reproducing inputs', () => {
  const b = bug(1, 2, 3)
  assert.throws(() => report(run([b, b])), /重复/)
  assert.throws(() => report(run([{ ...b, commit: source.slice(0, 7) }])), /重叠/)
  assert.throws(() => report(run([{ ...b, fixedPassed: 4 }])), /复现/)
  assert.throws(() => report(run([{ ...b, brokenPassed: 5 }])), /复现/)
  assert.throws(() => report(run([{ ...b, lessons: [] }])), /配对/)
  assert.throws(() => report(run([{ ...b, attempts: b.attempts.slice(0, 2) }])), /配对/)
  b.attempts[2].baseline.contextHash = 'unexpected'
  assert.throws(() => report(run([b])), /配对/)
})
