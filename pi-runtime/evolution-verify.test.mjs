import { test } from 'node:test'
import assert from 'node:assert/strict'
import { runBench } from './evolution-bench.mjs'
import { decide } from './evolution-approval.mjs'
import { measurement } from './evolution-provider.mjs'
import { verifyRun } from './evolution-verify.mjs'
import { contextsFor, fingerprint, makeSelector, POLICY, SETTINGS } from './evolution-policy.mjs'

const at = Date.now()
const entry = {
  id: 'evo-js', scope: 'project', category: 'workflow', title: 'JS 验证', content: '检查输入',
  domain: 'javascript', tags: ['JavaScript'], status: 'verified', updatedAt: new Date(at).toISOString(),
}

test('a changed query can add new entries without repeating core preferences', () => {
  const core = { ...entry, id: 'core', scope: 'global', title: '中文回答', category: 'preference', tags: ['core'] }
  const select = makeSelector({ memories: [core] }, [entry])
  const first = select('你好', at)
  assert.deepEqual(first.selected.map(x => x.id), ['core'])
  const next = select('JavaScript', at, first.selected)
  assert.deepEqual(next.selected.map(x => x.id), ['evo-js'])
  assert.equal(select('JavaScript', at, first.selected.concat(next.selected)).cost, 0)
})

test('rebuild the exact three-arm request plan and token sums without network or raw answers', async () => {
  const snapshot = { block: 'legacy', memories: [] }
  const usage = []
  const send = async () => ({
    content: [{ type: 'text', text: '2' }],
    usage: { input: 80, output: 1, cacheRead: 4, cacheWrite: 0 },
  })
  const entries = [entry]
  const result = await runBench({ contexts: contextsFor(snapshot, entries, at), complete: measurement(send, usage) })
  assert.equal(result.controls.length, 16)
  const run = {
    ...result, model: 'offline', policy: POLICY, settings: SETTINGS, entries, at, usage,
    digest: fingerprint(snapshot, entries), decision: decide({ ...result, entries }),
  }
  assert.ok(await verifyRun(run, snapshot, 'offline'))
  assert.ok(!await verifyRun(run, snapshot, 'elsewhere'))
  run.usage[0].input++
  assert.ok(!await verifyRun(run, snapshot, 'offline'))
  run.usage[0].input--
  run.evidence.cases[0].trial.contextHash = 'changed'
  assert.ok(!await verifyRun(run, snapshot, 'offline'))
})
