import assert from 'node:assert/strict'
import { test } from 'node:test'
import { mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { recallKey } from '../../pi-runtime/evolution-eval.mjs'
import { contexts } from './plan.mjs'
import { conduct, regrade } from './experiment.mjs'
import { grade } from './judge.mjs'
import { materialize } from './fixture.mjs'
import { chatCases } from './chat.mjs'
import { otherCases } from './other.mjs'
import { deepseekPayload } from './provider.mjs'
import { parseLesson, sources } from './learn.mjs'

test('all held-out functions reproduce their historical defects before any provider is used', async () => {
  const tasks = [...chatCases, ...otherCases].map(materialize)
  const commits = new Set(sources().map(s => s.commit))
  assert.equal(commits.size, 10)
  assert.equal(new Set(tasks.map(t => t.revision)).size, 10)
  let n = 0
  for (const task of tasks) {
    assert.ok(!commits.has(task.revision))
    assert.ok(!(await grade(task, task.broken)).success, task.id)
    assert.ok((await grade(task, task.fixed)).success, task.id)
    n += task.tests.length
  }
  assert.equal(n, 72)
})

test('guest has no node, network or host bindings, no cross-test state and a deadline', async () => {
  const task = { tests: ['pass()', 'pass()'] }
  const result = await grade(task,
    'function pass(){if (globalThis.marker) return false; globalThis.marker=1; return [typeof fetch,typeof require,typeof process].every(x=>x==="undefined")}')
  assert.equal(result.passed, 2)
  assert.equal((await grade(task, 'function pass(){while(true){}}')).passed, 0)
  assert.equal((await grade(task, 'function pass(){return 1}')).passed, 0)
  assert.equal((await grade(task, 'return true')).passed, 0)
})

const task = { id: 'test', issue: '输入框焦点被列表刷新打断', setup: '', broken: 'function f(){return 0}',
  fixed: 'function f(){return 1}', tests: ['f()===1'] }
const learned = [{ commit: 'b'.repeat(40), tags: ['输入框', '列表'], problem: '输入框丢失焦点',
  cause: '列表更新使标识改变', fix: '改用稳定标识', verification: '检查焦点', avoid: '' }]

test('same original memory, issue, function and system with only an appended experience', () => {
  const prompt = 'same original system'
  const { baseline, trial } = contexts(task, prompt, learned)
  assert.equal(trial.systemPrompt, prompt)
  assert.deepEqual({ ...trial, messages: trial.messages.slice(0, -1) }, baseline)
  assert.match(trial.messages.at(-1).content, /列表更新使标识改变/)
  assert.ok(!JSON.stringify(trial).includes(task.fixed))
  assert.ok(!JSON.stringify(trial).includes(task.tests[0]))
  const noHit = contexts(task, prompt, [])
  assert.deepEqual(noHit.baseline, noHit.trial)
  const wire = deepseekPayload({ ...trial, reasoning_effort: 'high', max_completion_tokens: 10 })
  assert.equal(wire.thinking.type, 'disabled')
  assert.deepEqual(wire.messages, trial.messages)
  assert.equal(wire.max_tokens, 16384)
  assert.ok(!('reasoning_effort' in wire))
  assert.throws(() => parseLesson('{"cause":"only"}'))
})

function fixture() {
  const request = contexts(task, 'shared', learned)
  const audit = {
    ...task, title: '临时题', lessons: request.lessons, commit: 'c'.repeat(40),
    baselineHash: recallKey(request.baseline), trialHash: recallKey(request.trial),
    total: 1, fixedPassed: 1, brokenPassed: 0, testHash: recallKey(task.tests),
  }
  return {
    items: [{ task, request, audit }],
    config: { rounds: 3, provider: 'local', modelName: 'test', at: 0, settings: { maxTokens: 100 }, learned },
  }
}

test('scores are reproducible offline, modification is rejected', async t => {
  const dir = mkdtempSync(join(tmpdir(), 'piazza-replay-'))
  t.after(() => rmSync(dir, { recursive: true, force: true }))
  const { items, config } = fixture()
  delete config.at
  const send = async ctx => ({
    text: ctx.messages.length > 1 ? task.fixed : task.broken, tokens: 30, input: 20,
    cacheWrite: 0, cacheRead: 0, output: 10, durationMs: 20,
  })
  const record = await conduct(dir, { items, config }, send)
  assert.equal(await regrade(record, items), 6)
  record.cases[0].attempts[0].trial.answer = task.broken
  await assert.rejects(regrade(record, items), /Record mismatch/)
})
