import { test } from 'node:test'
import assert from 'node:assert/strict'
import { appendFileSync, mkdtempSync, rmSync, utimesSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { nativeHistoryReply } from './native-history.mjs'

function fixture(t) {
  const dir = mkdtempSync(join(tmpdir(), 'piazza-native-history-'))
  t.after(() => rmSync(dir, { recursive: true, force: true }))
  const file = join(dir, 'session.jsonl')
  writeFileSync(file, 'initial')
  const roles = ['user', 'assistant', 'toolResult', 'user', 'user']
  const branch = roles.map((role, i) => ({
    id: String(i + 1), parentId: i ? String(i) : null, type: 'message', message: { role },
  }))
  const manager = {
    getBranch: () => branch,
    getSessionFile: () => file,
    isPersisted: () => true,
    getSessionId: () => 's1',
    getEntryCount: () => branch.length,
    getLeafId: () => branch.at(-1)?.id ?? null,
  }
  return { manager, branch, file }
}

const project = ({ entry, steered }) => [entry.id, steered]
const full = (manager, ifRevision) => nativeHistoryReply(manager, { all: true, ifRevision }, project).data

test('verified reopen skips all message access and omits the payload', t => {
  const { manager, branch } = fixture(t)
  const { messages, before, revision } = full(manager)
  assert.match(revision, /^[0-9a-f]{64}$/)
  assert.equal(before, null)
  assert.deepEqual(messages, [['1', false], ['2', false], ['3', false], ['4', true], ['5', true]])
  Object.defineProperty(branch[0], 'message', { get() { assert.fail('read cached message') } })
  const reply = nativeHistoryReply({ ...manager }, { all: true, ifRevision: revision }, assert.fail)
  assert.deepEqual(reply, { success: true, data: { unchanged: true, revision } })
})

test('changed session, rewind, different path to same leaf, edit or compaction miss', t => {
  const { manager, branch } = fixture(t)
  const { revision } = full(manager)
  const other = { ...manager, getSessionId: () => 's2' }
  assert.notEqual(full(other, revision).revision, revision)
  const rewind = { ...manager, getBranch: () => branch.slice(0, -1), getLeafId: () => '4' }
  assert.equal(full(rewind, revision).messages.length, 4)
  branch[0].id = branch[1].parentId = 'alternate'
  assert.notEqual(full(manager, revision).revision, revision)
  branch[0].id = branch[1].parentId = '1'
  branch.push({ id: '6', parentId: '5', type: 'context_edit' })
  const edited = full(manager, revision)
  assert.equal(edited.messages.length, 5)
  branch.push({ id: '7', parentId: '6', type: 'compaction' })
  assert.equal(full(manager, edited.revision).messages.length, 5)
})

test('external rewrite or append invalidates even when ids are unchanged', t => {
  const { manager, file } = fixture(t)
  const { revision, messages } = full(manager)
  writeFileSync(file, 'updated')
  utimesSync(file, 1, 1)
  assert.deepEqual(full(manager, revision), { messages, before: null })
  const fresh = full({ ...manager }, revision)
  assert.match(fresh.revision, /^[0-9a-f]{64}$/)
  assert.notEqual(fresh.revision, revision)
  appendFileSync(file, '\n')
  assert.notEqual(full({ ...manager }, fresh.revision).revision, fresh.revision)
})

test('unverifiable histories remain readable without a revision', t => {
  const { manager, file } = fixture(t)
  const { messages, revision } = full(manager)
  for (const override of [
    { getEntryCount: undefined },
    { getSessionFile: () => file + '.missing' },
    { isPersisted: () => false },
    { getLeafId: () => 'missing' },
    { getBranch: () => manager.getBranch().slice(1) },
  ]) {
    const result = full({ ...manager, ...override }, revision)
    assert.deepEqual(result, { messages: override.getBranch ? messages.slice(1) : messages, before: null })
  }
})

test('paged reads ignore revisions and preserve the stale cursor error', t => {
  const { manager } = fixture(t)
  const { revision } = full(manager)
  const options = { ifRevision: revision, before: '5', limit: 2 }
  manager.isPersisted = () => assert.fail('unnecessary validation')
  const page = nativeHistoryReply(manager, options, project)
  assert.deepEqual(page, { success: true, data: { messages: [['3', false], ['4', true]], before: '3' } })
  const invalid = nativeHistoryReply(manager, { ...options, before: 'missing' }, project)
  assert.deepEqual(invalid, { success: false, error: '会话分支已更新，请重新打开历史。' })
})
