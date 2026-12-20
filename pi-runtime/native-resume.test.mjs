import test from 'node:test'
import assert from 'node:assert/strict'
import { appendFileSync, mkdtempSync, rmSync, truncateSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { tmpdir } from 'node:os'
import { installNativeResume } from './native-resume.mjs'
import { historyRevision } from './native-history.mjs'

function fixture(t, onExpire) {
  const root = mkdtempSync(join(tmpdir(), 'piazza-native-resume-'))
  t.after(() => rmSync(root, { recursive: true, force: true }))
  const a = join(root, 'a.jsonl')
  const b = join(root, 'b.jsonl')
  writeFileSync(a, '{}')
  truncateSync(a, 1024 * 1024)
  writeFileSync(b, '{}')
  class Manager {
    constructor(file) { this.file = file }
    static open(file) { return new Manager(file) }
    isPersisted() { return true }
    getSessionFile() { return this.file }
    getSessionId() { return 'session' }
    getLeafId() { return 'last' }
    getEntryCount() { return 1 }
    getEntries() { return [{ id: 'last', parentId: null }] }
    getBranch() { return this.getEntries() }
  }
  const original = Manager.open(a)
  const revision = historyRevision(original, original.getBranch())
  assert.ok(revision)
  const session = { sessionManager: original }
  const run = installNativeResume(Manager, { session }, onExpire)
  function go(sessionPath, ifRevision) {
    session.sessionManager = run({ sessionPath, ifRevision }, () => Manager.open(sessionPath))
    return session.sessionManager
  }
  go(b)
  return { original, revision, a, b, go, run, Manager }
}

test('only the scoped SDK open may consume the parsed session, once', async t => {
  const { run, original, revision, Manager, a, b } = fixture(t)
  const task = run({ sessionPath: a, ifRevision: revision }, async () => {
    await Promise.resolve()
    assert.notEqual(Manager.open(b), original)
    assert.notEqual(Manager.open(a, 'other-directory'), original)
    assert.equal(Manager.open(a), original)
    assert.notEqual(Manager.open(a), original)
  })
  assert.notEqual(Manager.open(a), original)
  await task
})

test('an unselected parsed session expires and requests idle collection once', t => {
  t.mock.timers.enable({ apis: ['setTimeout'] })
  let expired = 0
  const { original, revision, a, go } = fixture(t, () => { expired++ })
  t.mock.timers.tick(119999)
  assert.equal(expired, 0)
  t.mock.timers.tick(1)
  assert.equal(expired, 1)
  assert.notEqual(go(a, revision), original)
})

test('changed file, mismatched selection or rewound leaf falls back to the SDK', t => {
  for (const scenario of ['file','revision','missing','branch','rewind','transient']) {
    const { original, revision, a, go } = fixture(t)
    let token = revision
    if (scenario === 'file') appendFileSync(a, '\n')
    if (scenario === 'revision') token += '-changed'
    if (scenario === 'missing') token = undefined
    if (scenario === 'branch') original.getBranch = () => []
    if (scenario === 'rewind') original.getLeafId = () => null
    if (scenario === 'transient') original.isPersisted = () => false
    assert.notEqual(go(a, token), original, scenario)
  }
})
