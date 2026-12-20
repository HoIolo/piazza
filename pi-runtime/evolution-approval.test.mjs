import { test } from 'node:test'
import assert from 'node:assert/strict'
import { mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { createEvolution } from './evolution-runtime.mjs'
import { modelKey, fingerprint, entryKey, contextsFor, PREFIX } from './evolution-policy.mjs'
import { decide, changeMode, enable, loadRun, saveRun, stateFile, validProof } from './evolution-approval.mjs'
import { projectDir, readJSON, saveJSON, recentRows } from './evolution-storage.mjs'
import { cases } from './evolution-cases.mjs'
import { BENCH_HASH } from './evolution-bench.mjs'
import { recallKey } from './evolution-eval.mjs'
import { measurement } from './evolution-provider.mjs'

const now = Date.now()
const model = modelKey('demo', 'model')
const note = {
  title: '项目实践', id: 'js', tags: ['javascript'], updatedAt: new Date(now).toISOString(),
  content: '检查空列表', scope: 'project', category: 'workflow',
}
const snapshot = { memories: [note], block: 'full' }

function environment(t) {
  const root = mkdtempSync(join(tmpdir(), 'piazza-proof-'))
  t.after(() => rmSync(root, { recursive: true, force: true }))
  const dir = projectDir(root, root)
  const events = new Map()
  const pi = { on(k, f) { events.set(k, f); return () => events.delete(k) } }
  const runtime = createEvolution(pi, root, root)
  const start = (s = snapshot, id = 'model') =>
    runtime.start({ prompt: 'JavaScript' }, s, 'one', { provider: 'demo', id })
  return { root, dir, start, runtime, events }
}

// Synthetic scored fixtures for testing the gate only. Use isolated storage.
function fixture(regression = false, entries = []) {
  const arm = success => ({ success, tokens: 100, durationMs: 40, toolCalls: 0, corrections: 0 })
  const pairs = cases.map(({ caseId }) => ({ caseId, baseline: arm(regression), trial: arm(!regression) }))
  const traces = cases.map(({ caseId, tests }) => {
    const trace = success => ({
      success, passed: tests.length - Number(!success), failedTests: success ? [] : [1],
    })
    return { caseId, testHash: recallKey(tests), testCount: tests.length, trialEntries: entries.map(entryKey),
      baseline: trace(regression), trial: trace(!regression) }
  })
  return {
    model, entries, at: now - 20, digest: fingerprint(snapshot, entries), pairs,
    evidence: { cases: traces, suiteHash: BENCH_HASH, skipped: 0 },
  }
}

test('proof expires and cannot transfer between projects, models or changed content', t => {
  const { dir, root } = environment(t)
  const run = saveRun(dir, fixture())
  assert.ok(validProof(run, snapshot, model))
  assert.ok(!validProof(run, snapshot, model, now + 14 * 86400000))
  assert.ok(!validProof(run, snapshot, 'other'))
  const changed = { ...snapshot, memories: [{ ...note, content: '检查新列表' }] }
  assert.ok(!validProof(run, changed, model))
  const other = projectDir(root, join(root, 'other'))
  saveJSON(join(other, 'reports', run.id + '.json'), run)
  assert.equal(loadRun(other, run.id), null)
  assert.equal(loadRun(dir, '../policy'), null)
  saveJSON(join(dir, 'reports', run.id + '.json'), { ...run, at: now })
  assert.equal(enable(dir, run.id, snapshot, model, []), false)
})

test('never enable implicitly, project only to model context, rollback on regression', async t => {
  const { dir, start, runtime, events } = environment(t)
  const first = saveRun(dir, fixture())
  assert.equal(await start(), undefined)
  assert.ok(!events.has('context'))
  assert.equal(enable(dir, first.id, snapshot, model, []), true)
  assert.equal(await start(snapshot, 'different'), undefined)
  assert.equal(await start(), PREFIX)
  const messages = [{ role: 'user', content: 'JavaScript', timestamp: 1 }]
  const projected = events.get('context')({ messages })
  assert.equal(messages.length, 1)
  assert.match(projected.messages[1].content[0].text, /检查空列表/)
  assert.deepEqual(events.get('context')({ messages }), projected)
  runtime.end({})
  await start()
  assert.deepEqual(events.get('context')({ messages }), projected)
  const next = saveRun(dir, { ...fixture(true), at: now })
  assert.equal(next.decision.pass, false)
  assert.equal(readJSON(stateFile(dir)).mode, 'shadow')
  assert.equal(enable(dir, first.id, snapshot, model, []), false)
  assert.equal(await start(), undefined)
  assert.ok(!events.has('context'))
  changeMode(dir, 'off')
  assert.equal(await start(), undefined)
  runtime.end({})
  await events.get('session_shutdown')()
  const rows = recentRows(dir)
  assert.equal(rows.length, 1)
  assert.equal(rows[0].mode, 'active')
})

test('no learned candidate approval on mere gains from shrinking the context', () => {
  const candidate = { ...note, id: 'candidate', domain: 'javascript', status: 'verified' }
  const data = fixture(false, [candidate])
  assert.ok(decide(data).reasons.includes('no_candidate_gain'))
  data.controls = structuredClone(data.pairs)
  for (const c of data.evidence.cases) c.control = { ...c.baseline, contextHash: 'control' }
  assert.ok(decide(data).pass)
  data.controls.pop()
  assert.equal(decide(data).pass, false)
})

test('provider receives fresh messages, with the same memory projection as live', async () => {
  const contexts = contextsFor({ ...snapshot, memories: [] }, [{ ...note, status: 'verified' }], now)
  const ctx = contexts('fix', 'fix JavaScript')
  assert.equal(ctx.control, PREFIX)
  const usage = []
  const send = async ({ systemPrompt, messages }) => {
    assert.equal(systemPrompt, PREFIX)
    assert.equal(messages.length, usage.length ? 1 : 2)
    return { content: [{ type: 'text', text: '2' }], usage: { input: 1, output: 1, cacheRead: 2, cacheWrite: 0 } }
  }
  for (const arm of ['trial', 'control']) {
    const response = await measurement(send, usage)({ prompt: 'fix JavaScript', arm, systemPrompt: ctx[arm] })
    assert.deepEqual(response, { text: '2', tokens: 4 })
  }
})
