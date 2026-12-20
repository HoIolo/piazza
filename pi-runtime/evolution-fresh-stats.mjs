import { recallKey } from './evolution-eval.mjs'
import { containsSensitiveSecret } from './memory-store.mjs'

const arms = ['original', 'harness', 'experience']
const valid = n => Number.isSafeInteger(n) && n >= 0
const hex = s => typeof s === 'string' && /^[a-f0-9]{64}$/.test(s)
const commit = s => typeof s === 'string' && /^[a-f0-9]{40}$/.test(s)
const sum = (list, fn) => list.reduce((n, item) => n + Number(fn(item)), 0)
const check = value => { if (!value) throw Error('Invalid workflow record') }
const title = text => typeof text === 'string' && /^[\p{L}\p{N} ·_-]{1,90}$/u.test(text) &&
  !containsSensitiveSecret(text) ? text : '—'

function validateScore(r, total, typeErrors) {
  check(valid(total) && total > 0 && r.total === total)
  check(Array.isArray(r.failedTests) && r.failedTests.every(n => valid(n) && n > 0 && n <= total))
  check(r.failedTests.length === new Set(r.failedTests).size && r.passed === total - r.failedTests.length)
  check(r.success === (r.passed === total && typeErrors === 0))
}

function validateTask(t, targets) {
  check(commit(t.commit) && commit(t.parent))
  check(t.commit !== t.parent)
  check(hex(t.ordinary) && hex(t.augmented) && (t.ordinary !== t.augmented) === Boolean(t.source))
  if (t.source) check(commit(t.source) && !targets.has(t.source) && t.workflow?.commit === t.source)
  else check(t.source == null && !t.workflow)
  validateScore(t.pre, t.post.total, 0)
  validateScore(t.post, t.post.total, 0)
  check(!t.pre.success && t.post.success)
}

function validateStep(s, arm, previous) {
  const { input, cacheRead, cacheWrite, output } = s.usage
  check([s.duration, input, cacheRead, cacheWrite, output, s.repeats].every(valid))
  check([s.checked, s.done, s.guidance, s.wrote, s.failed].every(x => typeof x === 'boolean'))
  check(hex(s.requestHash) && hex(s.resultHash) && s.repeats >= previous)
  check(Array.isArray(s.actions) && Array.isArray(s.failures))
  if (s.guidance) check(arm !== 'original' && !s.done)
  if (s.failed) check(!s.checked && !s.wrote)
}

function validateAttempt({ arm, steps, result: r }, t, limits) {
  check(r && steps.length > 0 && steps.length <= limits.steps)
  const tail = steps.at(-1)
  check(tail.done === r.completed && (tail.done || steps.length === limits.steps))
  steps.forEach((s, i) => validateStep(s, arm, steps[i - 1]?.repeats ?? 0))
  check(!steps.slice(0, -1).some(s => s.done))
  check(Array.isArray(r.errors) && Array.isArray(r.paths) && Array.isArray(r.located))
  validateScore(r, t.post.total, r.errors.length)
  const broken = t.pre.failedTests
  if (!r.paths.length) check(!r.errors.length && recallKey(r.failedTests) === recallKey(broken))
  check(recallKey(r.regressions) === recallKey(r.failedTests.filter(n => !broken.includes(n))))
  check(sum(steps, s => s.checked) <= limits.checks)
}

function attempt(job, t, limits) {
  validateAttempt(job, t, limits)
  const { arm, round, steps, result: r } = job
  const broken = t.pre.failedTests
  const fixed = broken.filter(n => !r.failedTests.includes(n)).length
  const first = steps.findIndex(s => s.wrote)
  const last = steps.findLastIndex(s => s.wrote)
  const verify = steps.findIndex((s, i) => first >= 0 && i >= first && s.checked)
  check(!r.paths.length || first >= 0)
  return {
    arm, round, first: first + 1, verified: verify + 1, finalCheck: last >= 0 && steps.slice(last).some(s => s.checked),
    files: r.paths.length, located: r.located.length, passed: r.passed, total: r.total, success: r.success,
    fixed, broken: broken.length, regressions: r.regressions.length, prior: t.pre.passed, errors: r.errors.length,
    writes: sum(steps, s => s.wrote), refused: sum(steps, s => s.failed), repeats: steps.at(-1).repeats,
    hints: sum(steps, s => s.guidance), steps: steps.length, checks: sum(steps, s => s.checked),
    operations: sum(steps, s => s.actions.length), retries: sum(steps, s => s.failures.length),
    wait: sum(steps, s => s.duration), cache: sum(steps, s => s.usage.cacheRead),
    input: sum(steps, s => s.usage.input + s.usage.cacheRead + s.usage.cacheWrite),
    output: sum(steps, s => s.usage.output),
  }
}

function median(values) {
  if (!values.length) return null
  const sorted = values.toSorted((a, b) => a - b)
  const mid = Math.floor(values.length / 2)
  return (sorted[mid] + sorted[values.length - 1 - mid]) / 2
}

function summarize(rows) {
  const count = fn => sum(rows, fn)
  const total = key => count(r => r[key])
  const first = key => median(rows.map(x => x[key]).filter(x => x > 0))
  return {
    n: rows.length, passed: total('success'), behavior: count(r => r.total === r.passed),
    typed: count(r => r.errors > 0), multi: count(r => r.files >= 2), changed: count(r => r.files > 0),
    located: count(r => r.located >= 2), fixed: total('fixed'), broken: total('broken'),
    regressions: total('regressions'), prior: total('prior'), writes: total('writes'), refused: total('refused'),
    first: first('first'), early: count(r => r.first > 0 && r.first <= 4), never: count(r => !r.first),
    verified: first('verified'), checked: count(r => r.verified > 0), finalCheck: total('finalCheck'),
    repeats: total('repeats'), hints: total('hints'), checks: total('checks'), steps: total('steps'),
    operations: total('operations'), retries: total('retries'), input: total('input'), cache: total('cache'),
    output: total('output'), wait: median(rows.map(x => x.wait)),
  }
}

function compare(tasks, a, b) {
  const pairs = tasks.flatMap(t => t[a].map((x, i) => [x.success, t[b][i].success]))
  const count = side => sum(pairs, p => p[side])
  return {
    cases: tasks.length, n: pairs.length, before: count(0), after: count(1),
    gained: sum(pairs, ([x, y]) => !x && y), lost: sum(pairs, ([x, y]) => x && !y),
  }
}

function byTask(jobs, task, settings) {
  check(jobs.length === 6)
  const ordinary = jobs.find(j => j.arm === 'original')?.steps[0]?.requestHash
  const augmented = jobs.find(j => j.arm === 'experience')?.steps[0]?.requestHash
  check((ordinary !== augmented) === Boolean(task.source))
  const result = { title: title(task.title), commit: task.commit, source: task.source, pre: task.pre.passed, total: task.post.total }
  for (const arm of arms) {
    result[arm] = [1, 2].map(round => {
      const job = jobs.find(j => j.arm === arm && j.round === round)
      check(job)
      const row = attempt(job, task, settings)
      check(job.steps[0].requestHash === (arm === 'experience' ? augmented : ordinary))
      return row
    })
  }
  return result
}

export function freshStats(run) {
  const { id, ...body } = run
  if (id !== recallKey(body)) throw Error('Evidence mismatch')
  const { design, jobs } = body
  const { cases, settings } = design
  check(design.version === 'workflow-v1' && design.rounds === 2 && recallKey(design.arms) === recallKey(arms))
  check(settings.steps === 10 && settings.checks === 2)
  const targets = new Set(cases.map(t => t.commit))
  check(cases.length && targets.size === cases.length && jobs.length === cases.length * 6)
  const tasks = cases.map((t, index) => {
    validateTask(t, targets)
    return byTask(jobs.filter(j => j.index === index), t, settings)
  })
  const matched = tasks.filter(t => t.source)
  const control = tasks.filter(t => !t.source)
  const groups = arms.map(arm => ({ arm, ...summarize(tasks.flatMap(t => t[arm])) }))
  return {
    tasks, groups, mechanism: compare(tasks, 'original', 'harness'),
    effect: compare(matched, 'harness', 'experience'), control: compare(control, 'harness', 'experience'),
  }
}
