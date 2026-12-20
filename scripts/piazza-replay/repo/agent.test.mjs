import assert from 'node:assert/strict'
import { test } from 'node:test'
import { settings, solve } from './agent.mjs'
import { score } from './score.mjs'
import { changes, protocol } from './tools.mjs'
import { echoBugs } from './fixtures-echo.mjs'
import { reproduce } from './sandbox.mjs'
import { snapshot } from './snapshot.mjs'
import { recallKey } from '../../../pi-runtime/evolution-eval.mjs'

const [task] = echoBugs
const item = { task, parent: task.commit + '^', text: '\n\n模拟早期经验', systemPrompt: '冻结记忆\n' + protocol }
const usage = { input: 200, output: 30, cacheRead: 100, cacheWrite: 0 }
const respond = (...actions) => ({ text: JSON.stringify(actions), usage })
const finish = { op: 'finish' }
const offline = () => assert.fail('the completed trace must replay without any model calls or writes')
const checkpoint = steps => JSON.parse(JSON.stringify(steps))

test('the opening message is issue-only, with an optional suffix and no solution or tests', async () => {
  for (const arm of ['baseline', 'trial']) {
    const steps = []
    const prompt = task.issue + (arm === 'trial' ? item.text : '')
    const diff = await solve(item, arm, steps, (system, log) => {
      assert.equal(system, item.systemPrompt)
      assert.deepEqual(log, [prompt])
      return respond(finish)
    }, () => {})
    assert.equal(steps.length, 1)
    assert.equal(steps[0].requestHash, recallKey([item.systemPrompt, [prompt]]))
    assert.deepEqual(diff, [])
  }
})

test('interrupted work resumes only missing calls and reconstructs the same virtual files offline', async () => {
  const original = snapshot(item.parent).files
  const path = 'src/store/chat/reducer.ts'
  const line = '// virtual edit'
  const steps = []
  let saved
  const first = async () => {
    if (steps.length) throw Error('fixture interruption')
    return respond({ op: 'edit', path, from: 1, to: 0, text: line }, { op: 'read', path, from: 1, to: 1 })
  }
  await assert.rejects(solve(item, 'trial', steps, first, () => { saved = checkpoint(steps) }), /interruption/)
  assert.equal(saved.length, 1)
  let calls = 0
  const resume = (_, log) => {
    calls++
    assert.equal(log.length, 3)
    assert.match(log[2], /1 \/\/ virtual edit/)
    return respond(finish)
  }
  const diff = await solve(item, 'trial', saved, resume, () => {})
  assert.equal(calls, 1)
  assert.deepEqual(diff, [[path, line + '\n' + original.get(path)]])
  assert.deepEqual(snapshot(item.parent).files, original)
  assert.deepEqual(await solve(item, 'trial', checkpoint(saved), offline, offline), diff)
  await assert.rejects(solve(item, 'baseline', saved, offline, offline), /Input changed/)
  const altered = checkpoint(saved)
  altered[0].text = respond({ op: 'find', q: 'chat' }).text
  await assert.rejects(solve(item, 'trial', altered, offline, offline), /Tool result changed/)
})

test('transport retries preserve the request, while malformed replies count against the budget', async () => {
  const steps = []
  let calls = 0, writes = 0
  const send = (_, log) => {
    if (++calls === 1) throw Error('MODEL_INCOMPLETE_timeout')
    assert.equal(log.length, steps.length * 2 + 1)
    return { text: 'invalid', usage }
  }
  assert.deepEqual(await solve(item, 'baseline', steps, send, () => writes++), [])
  assert.equal(calls, settings.steps + 1)
  assert.equal(writes, settings.steps)
  assert.deepEqual(steps[0].failures, ['MODEL_INCOMPLETE_timeout'])
  assert.ok(steps.every(step => !step.done && !step.actions.length))
  assert.deepEqual(await solve(item, 'baseline', checkpoint(steps), offline, offline), [])
})

test('a real historical patch is graded by behavior and type checks; reading alone never repairs a bug', async () => {
  const { before, after, pre, post } = await reproduce(task)
  const audit = { parent: before.commit, commit: after.commit, pre }
  const diff = changes(before.files, after.files)
  const names = diff.map(([path]) => path)
  assert.equal(names.length, 2)
  const trace = [{ done: true, actions: [{ op: 'read', path: names[0] }, finish] }]
  const unchanged = await score(task, audit, [], trace)
  assert.equal(unchanged.success, false)
  assert.deepEqual(unchanged.failedTests, pre.failedTests)
  assert.deepEqual(unchanged.located, [names[0]])
  assert.deepEqual(unchanged.edited, [])
  const repaired = await score(task, audit, diff, trace)
  assert.equal(repaired.passed, post.total)
  assert.equal(repaired.success, true)
  assert.equal(repaired.patchHash, recallKey(diff))
  assert.deepEqual(repaired.edited, names)
  assert.deepEqual(repaired.regressions, [])
  assert.deepEqual(repaired.errors, [])
  const typed = await score(task, audit, [...diff, ['src/bad.ts', 'export const test: number = "oops"']], trace)
  assert.equal(typed.passed, post.total)
  assert.equal(typed.success, false)
  assert.ok(typed.errors.some(x => x.file === 'src/bad.ts' && x.code === 2322))
})
