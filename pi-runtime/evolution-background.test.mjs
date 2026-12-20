import assert from 'node:assert/strict'
import { mkdtemp, readFile, readdir, rm, utimes, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import { scheduleCandidates } from './evolution-background.mjs'
import { appendObservation } from './evolution-storage.mjs'

const model = 'a'.repeat(64)
const other = 'b'.repeat(64)
const start = Date.now() - 60_000
const snapshot = (dir, key = model) => join(dir, 'candidates-' + key + '.json')
const load = async (dir, key) => JSON.parse(await readFile(snapshot(dir, key), 'utf8'))

async function temporary(t) {
  const dir = await mkdtemp(join(tmpdir(), 'piazza-evolution-'))
  t.after(() => rm(dir, { recursive: true, force: true }))
  return dir
}

function row(index, extra = {}) {
  return {
    v: 1, id: 'id-' + index, session: 'session-' + index, at: start + index, model,
    mode: 'shadow', outcome: 'verified', domain: 'rust',
    evidence: [{ tool: 'bash', kind: 'test', runner: 'cargo', status: 'passed' }],
    ...extra,
  }
}

test('background summaries isolate models, coalesce bursts and never promote candidates', async t => {
  const dir = await temporary(t)
  for (let i = 1; i <= 3; i++) await appendObservation(dir, row(i))
  await appendObservation(dir, row(4, { model: other, domain: 'sqlite' }))
  const first = scheduleCandidates(dir, model)
  assert.equal(first, scheduleCandidates(dir, model))
  assert.equal(await first, true)
  const { at, candidates } = await load(dir)
  assert.ok(Number.isSafeInteger(at) && at >= start)
  assert.equal(candidates.length, 1)
  assert.equal(candidates[0].domain, 'rust')
  assert.equal(candidates[0].support, 3)
  assert.equal(candidates[0].status, 'eligible')
  assert.doesNotMatch(JSON.stringify(candidates), /session-|id-1/)
  assert.equal(await scheduleCandidates(dir, other), true)
  assert.equal((await load(dir, other)).candidates[0].domain, 'sqlite')
  assert.ok((await readdir(dir)).every(name => name.endsWith('.jsonl') || name.startsWith('candidates-')))
})

test('respect persisted throttle and reflect corrections when the next refresh is due', async t => {
  const dir = await temporary(t)
  await writeFile(snapshot(dir), '{"at":1,"candidates":[]}')
  await appendObservation(dir, row(1))
  await appendObservation(dir, row(2, { session: 'session-1', correction: true, evidence: [], outcome: 'unknown' }))
  const age = async minutes => {
    const time = new Date(Date.now() - minutes * 60_000)
    await utimes(snapshot(dir), time, time)
  }
  await age(14)
  assert.equal(await scheduleCandidates(dir, model), false)
  assert.deepEqual(await load(dir), { at: 1, candidates: [] })
  await age(16)
  assert.equal(await scheduleCandidates(dir, model), true)
  const [candidate] = (await load(dir)).candidates
  assert.equal(candidate.support, 0)
  assert.equal(candidate.failures, 1)
  assert.equal(candidate.status, 'archived')
  assert.equal(await scheduleCandidates(dir, model), false)
})

test('matches the CLI history window and tolerates interrupted writes', async t => {
  const dir = await temporary(t)
  const log = join(dir, new Date(start).toISOString().slice(0, 10) + '.jsonl')
  const rows = Array.from({ length: 5001 }, (_, n) => JSON.stringify(row(n)))
  rows.push(JSON.stringify(row(5002, { at: start - 31 * 86_400_000 })))
  rows.push(JSON.stringify(row(5003, { at: start + 86_400_000 })))
  rows.push('{"partial":')
  await writeFile(log, rows.join('\n'))
  assert.equal(await scheduleCandidates(dir, model), true)
  const [candidate] = (await load(dir)).candidates
  assert.equal(candidate.support, 5000)
  assert.equal(candidate.updatedAt, new Date(start + 5000).toISOString())
})

test('invalid filenames and inaccessible paths fail without affecting chat', async t => {
  const dir = await temporary(t)
  for (const key of [null, '../bad', 'x/y', '', 'x'.repeat(150)]) {
    assert.equal(await scheduleCandidates(dir, key), false)
  }
  assert.deepEqual(await readdir(dir), [])
  const file = join(dir, 'not-a-directory')
  await writeFile(file, '')
  assert.equal(await scheduleCandidates(file, model), false)
})
