import assert from 'node:assert/strict'
import { test } from 'node:test'
import { recallKey } from './evolution-eval.mjs'
import { freshReport } from './evolution-fresh-report.mjs'
import { freshStats } from './evolution-fresh-stats.mjs'

const source = '1'.repeat(40)
const secret = 'private-evidence-never-print'
const arms = ['original', 'harness', 'experience']
const sign = body => ({ ...body, id: recallKey(body) })

function item(n, matched) {
  const ordinary = recallKey(['task', n])
  return {
    title: '真实问题 ' + n, issue: secret, commit: String(n).repeat(40), parent: 'a'.repeat(40),
    source: matched ? source : undefined, workflow: matched ? { commit: source, note: secret } : undefined,
    ordinary, augmented: matched ? recallKey(['experience', n]) : ordinary,
    pre: { total: 4, passed: 2, success: false, failedTests: [1, 3] },
    post: { total: 4, passed: 4, success: true, failedTests: [] },
  }
}

function step(hash, patch = {}) {
  return {
    duration: 200, actions: [{ op: 'read', path: secret }], text: secret, failures: [],
    requestHash: hash, resultHash: recallKey('result'), wrote: false, failed: false,
    repeats: 0, done: false, guidance: false, checked: false,
    usage: { input: 2, output: 11, cacheWrite: 3, cacheRead: 15 }, ...patch,
  }
}

function job(index, arm, round, task) {
  const hash = arm === 'experience' ? task.augmented : task.ordinary
  const first = step(hash, { guidance: arm !== 'original' })
  const last = step(recallKey(['end', hash]), { done: true, checked: true, wrote: true })
  const success = index === 0 ? arm === 'experience' || (arm === 'harness' && round === 1) : arm === 'harness'
  const result = {
    success, completed: true, errors: [], located: [secret], paths: [secret, 'another'],
    failedTests: success ? [] : [2, 3], total: 4, passed: success ? 4 : 2, regressions: success ? [] : [2],
  }
  return { round, index, arm, steps: [first, last], result }
}

function body() {
  const cases = [item(2, true), item(3, false)]
  const design = { version: 'workflow-v1', rounds: 2, settings: { steps: 10, checks: 2 }, arms, cases }
  const jobs = cases.flatMap((t, i) => arms.flatMap(a => [1, 2].map(n => job(i, a, n, t))))
  return { design, jobs }
}

test('pairing uses all issues for feedback and only matched issues for experience', () => {
  const sample = body()
  sample.jobs.reverse()
  const result = freshStats(sign(sample))
  assert.deepEqual(result.mechanism, { cases: 2, n: 4, before: 0, after: 3, gained: 3, lost: 0 })
  assert.deepEqual(result.effect, { cases: 1, n: 2, before: 1, after: 2, gained: 1, lost: 0 })
  assert.deepEqual(result.control, { cases: 1, n: 2, before: 2, after: 0, gained: 0, lost: 2 })
  const g = result.groups[1]
  assert.deepEqual([g.fixed, g.broken, g.regressions, g.prior], [7, 8, 1, 8])
  assert.deepEqual([g.input, g.cache, g.output, g.wait], [160, 120, 88, 400])
  const report = freshReport(sign(sample))
  assert.match(report, /75.00%/)
  assert.match(report, /12 次修复尝试/)
  assert.doesNotMatch(report, new RegExp(secret + '|NaN|undefined'))
})

test('first accepted writes, latest checks, rejected batches and cumulative repeats stay distinct', () => {
  const sample = body()
  const [one, two] = sample.jobs
  const hash = one.steps[0].requestHash
  one.steps = [
    step(hash, { checked: true }), step(hash, { failed: true }), step(hash, { repeats: 2 }),
    step(hash, { wrote: true, repeats: 2 }), step(hash, { checked: true, repeats: 2 }),
    step(hash, { wrote: true, repeats: 2, done: true }),
  ]
  two.steps = [step(hash, { done: true })]
  Object.assign(two.result, { paths: [], failedTests: [1, 3], regressions: [] })
  const r = freshStats(sign(sample))
  const g = r.groups[0]
  assert.deepEqual([g.repeats, g.never, g.first, g.early, g.refused, g.writes], [2, 1, 2, 3, 1, 4])
  assert.deepEqual([g.checked, g.finalCheck, g.checks], [3, 2, 4])
  assert.equal(r.tasks[0].original[0].verified, 5)
  assert.equal(r.tasks[0].original[1].verified, 0)
})

test('type errors preclude success, and unsafe titles never reach Markdown', () => {
  const sample = body()
  sample.design.cases[0].title = 'bad|table\n' + secret
  const result = sample.jobs[2].result
  Object.assign(result, { success: false, errors: [{ file: secret, code: 2345 }] })
  const group = freshStats(sign(sample)).groups[1]
  assert.deepEqual([group.passed, group.behavior, group.typed], [2, 3, 1])
  assert.doesNotMatch(freshReport(sign(sample)), /bad\|table|private-evidence|\b2345\b/)
})

test('unsealed, incomplete, contradictory or contaminated evidence cannot be reported', () => {
  const tampered = sign(body())
  tampered.jobs[0].steps[0].text = 'changed'
  assert.throws(() => freshReport(tampered), /mismatch/)
  for (const alter of [
    r => r.jobs.pop(),
    r => { r.jobs[0].round = 2 },
    r => { r.jobs[0].result.success = true },
    r => { r.jobs[0].result.regressions = [] },
    r => { r.jobs[0].steps[0].usage.input = -1 },
    r => { r.jobs[5].steps[0].requestHash = r.jobs[0].steps[0].requestHash },
    r => { r.jobs[0].steps[1].done = false },
    r => { r.design.cases[1].commit = source },
  ]) {
    const run = body()
    alter(run)
    assert.throws(() => freshReport(sign(run)), /Invalid workflow/)
  }
})
