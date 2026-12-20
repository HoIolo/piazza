import { test } from 'node:test'
import assert from 'node:assert/strict'
import { appendFileSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { nativeHistoryReply, nativeImageReply } from './native-history.mjs'
import { isNativeImage } from './native-images.mjs'

function fixture(t) {
  const dir = mkdtempSync(join(tmpdir(), 'piazza-native-images-'))
  t.after(() => rmSync(dir, { recursive: true, force: true }))
  const file = join(dir, 'session.jsonl')
  const image = (data, mimeType = 'image/png') => ({ type: 'image', data, mimeType })
  const user = { role: 'user', content: [image('AAAA'), image(''), image('BBBB', 'image/jpeg')] }
  const tool = { role: 'toolResult', content: [{ type: 'text', text: 'ok' }, image('CCCC'), image('DDDD')] }
  const branch = [
    { type: 'message', id: '1', parentId: null, message: user },
    { type: 'compaction', id: '2', parentId: '1' },
    { type: 'message', id: '3', parentId: '2', message: { role: 'hidden', content: [image('XXXX')] } },
    { type: 'message', id: '4', parentId: '3', message: tool },
  ]
  writeFileSync(file, JSON.stringify(branch))
  return {
    isPersisted: () => true,
    getSessionId: () => 'test',
    getSessionFile: () => file,
    getEntryCount: () => 4,
    getLeafId: () => branch.at(-1).id,
    getBranch: () => branch,
  }
}

const project = ({ entry }) => ({ images: entry.message.content.filter(isNativeImage) })
const command = { all: true, imageBudgetBytes: 5 }
const read = (manager, options = command) => nativeHistoryReply(manager, options, project).data
const fetchImage = (manager, historyRef) => nativeImageReply(manager, { historyRef })
const images = (data) => data.messages.flatMap(message => message.images)

test('keeps recent images within the byte cap and retrieves older originals without mutating Pi', t => {
  const manager = fixture(t)
  const original = structuredClone(manager.getBranch())
  const [a, b, c, d] = images(read(manager))
  assert.deepEqual([a.data, b.data, c.data, d.data], ['', '', '', 'DDDD'])
  assert.equal(b.mimeType, 'image/jpeg')
  assert.equal(d.historyRef, undefined)
  for (const [image, data] of [[a, 'AAAA'], [b, 'BBBB'], [c, 'CCCC']]) {
    const { historyRef } = image
    assert.equal(typeof historyRef, 'string')
    assert.ok(!historyRef.includes('session.jsonl'))
    assert.deepEqual(fetchImage(manager, historyRef), { success: true, data: { historyRef, data } })
  }
  assert.deepEqual(manager.getBranch(), original)
  assert.deepEqual(images(read(manager, { ...command, imageBudgetBytes: 8 })).map(i => i.data),
    ['', '', 'CCCC', 'DDDD'])
})

test('an unchanged reopen indexes the active branch without projecting messages again', t => {
  const manager = fixture(t)
  const data = read(manager)
  const ref = images(data)[1].historyRef
  const reopened = { ...manager, getBranch: () => structuredClone(manager.getBranch()) }
  assert.equal(fetchImage(reopened, ref).success, false)
  const check = { ...command, ifRevision: data.revision }
  assert.equal(nativeHistoryReply(reopened, check, assert.fail).data.unchanged, true)
  assert.equal(fetchImage(reopened, ref).data.data, 'BBBB')
})

test('rejects stale references after rewind, external writes, and session changes', t => {
  const manager = fixture(t)
  const ref = images(read(manager))[0].historyRef
  const other = { ...manager, getSessionId: () => 'other' }
  read(other)
  assert.equal(fetchImage(other, ref).success, false)
  const last = manager.getBranch().pop()
  assert.equal(fetchImage(manager, ref).success, false)
  manager.getBranch().push(last)
  appendFileSync(manager.getSessionFile(), '\n')
  assert.equal(fetchImage(manager, ref).success, false)
  const fresh = { ...manager }
  read(fresh)
  assert.equal(fetchImage(fresh, ref).success, false)
})

test('rejects paths, malformed tokens, non-public messages and absent images', t => {
  const manager = fixture(t)
  const { revision } = read(manager)
  const invalid = [null, manager.getSessionFile(), {}, 'x'.repeat(500), '[]', JSON.stringify({revision})]
  for (const pair of [[1, 0], [2, 0], [0, 2], [9, 0], [0, -1], ['0', 1], [0, 1, 2]]) {
    invalid.push(JSON.stringify([revision, ...pair]))
  }
  for (const ref of invalid) assert.equal(fetchImage(manager, ref).success, false)
})

test('unbudgeted, paged, in-memory and unverifiable reads continue to include original images', t => {
  const manager = fixture(t)
  const verify = data => assert.deepEqual(images(data).map(i => i.data), ['AAAA', 'BBBB', 'CCCC', 'DDDD'])
  for (const imageBudgetBytes of [undefined, 0, -1, 0.4, '1']) {
    verify(read(manager, { all: true, imageBudgetBytes }))
  }
  verify(read(manager, { imageBudgetBytes: 1 }))
  verify(read({ ...manager, isPersisted: () => false }))
  verify(read({ ...manager, getSessionFile: () => undefined }))
})
