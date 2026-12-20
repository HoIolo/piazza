import { test } from 'node:test'
import assert from 'node:assert/strict'
import { progressFeedback, codingRequest } from './coding-progress.mjs'

test('coding feedback requires a change request and respects read-only work', () => {
  for (const text of ['只分析修复方案', '先别改，为什么卡住', '先不要改', '只读，不要修改', '查找一个文件']) {
    assert.equal(codingRequest(text), false)
  }
  assert.ok(codingRequest('修复输入框卡住'))
  assert.ok(codingRequest('切换时旧标题不一致，希望显示当前标题'))
})

test('feedback follows observed progress with one edit followup and no time-based ticks', () => {
  const f = progressFeedback()
  const read = path => ({ op: 'read', path })
  assert.equal(f.next([read('one')], 1), '')
  assert.match(f.next([read('two')], 2), /收束定位/)
  for (const i of [2, 3]) assert.equal(f.next([read('two')], i), '')
  assert.match(f.next([read('two')], 4), /最小修复/)
  assert.equal(f.repeats, 3)
  assert.equal(f.next([read('three')], 5), '')
  assert.match(f.next([read('four')], 6), /结束宽泛检索/)
  assert.equal(f.next([read('four')], 7), '')
  assert.match(f.next([{ op: 'edit' }], 8), /先检查/)
  assert.equal(f.next([read('four')], 9), '')
  assert.equal(f.repeats, 4)
  assert.equal(f.next([{ op: 'edit' }], 10), '')
  assert.equal(progressFeedback().next([{ op: 'edit' }, { op: 'check' }], 1), '')
})
