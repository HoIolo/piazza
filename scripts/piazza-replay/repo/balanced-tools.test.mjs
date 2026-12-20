import { test } from 'node:test'
import assert from 'node:assert/strict'
import { balancedApply } from './balanced-tools.mjs'
import { apply } from './tools.mjs'

const read = (path, from = 1, to = from + 199) => ({ op: 'read', path, from, to })
const data = (n = 12, size = 90) => new Map(Array.from({ length: n }, (_, i) =>
  ['src/' + i + '.ts', Array(400).fill('x'.repeat(size)).join('\n')]))
const probes = files => [...files.keys()].map(path => read(path, 7))

test('short batches match historical replies and retain filtering, including missing and invalid reads', async () => {
  const files = data(1)
  files.set('src/private.ts', 'C:/Users/temporary/example')
  const actions = [read('src/0.ts', 1, 2), { op: 'search', q: 'example' }, read('src/private.ts'),
    { op: 'find', q: '0' }, read('missing.ts'), read('src/0.ts', 0, 1), { op: 'finish' }]
  const result = await balancedApply(files, actions)
  assert.deepEqual(result, await apply(files, actions))
  assert.match(result.reply, /受保护内容已省略/)
  assert.doesNotMatch(result.reply, /temporary/)
  assert.deepEqual(await balancedApply(files, []), await apply(files, []))
})

test('all twelve long reads get complete rows, accurate continuation offsets and a comparable share', async () => {
  const files = data()
  const { reply } = await balancedApply(files, probes(files))
  assert.ok(reply.length > 15_800 && reply.length <= 16_000)
  const sections = reply.trim().split(/\[\d+\] read\n/).slice(1)
  assert.equal(sections.length, 12)
  const counts = sections.map((text, i) => {
    const [name, ...rows] = text.trim().split('\n')
    assert.equal(name, 'src/' + i + '.ts 共 400 行')
    const marker = rows.pop()
    assert.equal(marker, '（已截断，下一行 ' + (7 + rows.length) + '）')
    rows.forEach((row, j) => assert.equal(row, (j + 7) + ' ' + 'x'.repeat(90)))
    return rows.length
  })
  assert.ok(Math.min(...counts) >= 12 && Math.max(...counts) - Math.min(...counts) <= 1)
})

test('small later requests stay intact and an oversized line does not waste other reads’ budgets', async () => {
  const files = data(2)
  files.set('src/giant.ts', 'z'.repeat(25000))
  files.set('src/small.ts', 'last')
  files.set('src/secret.ts', 'C:/Users/temporary/example')
  const { reply } = await balancedApply(files, [
    ...[...files.keys()].map(path => read(path)), { op: 'find', q: 'small' },
  ])
  assert.ok(reply.length > 15_800 && reply.length <= 16_000)
  assert.match(reply, /giant.ts 共 1 行\n（已截断，下一行 1）/)
  assert.match(reply, /small.ts 共 1 行\n1 last/)
  assert.match(reply, /受保护内容已省略/)
  assert.match(reply, /src\/small.ts\n$/)
  assert.doesNotMatch(reply, /temporary|zzz/)
})

test('one huge row and an explicit range over 250 lines report the first missing line', async () => {
  const files = data(1, 1)
  files.set('src/b.ts', 'ok\n' + 'b'.repeat(20000))
  const { reply } = await balancedApply(files, [read('src/b.ts'), read('src/0.ts', 9, 320)])
  assert.match(reply, /1 ok\n（已截断，下一行 2）/)
  assert.match(reply, /258 x\n（已截断，下一行 259）/)
  assert.doesNotMatch(reply, /bbb/)
})

test('write and check once before reading, preserve finish, do nothing on atomic rejection', async () => {
  const files = data(2)
  const edit = { op: 'edit', path: 'src/1.ts', from: 7, to: 7, text: 'edited' }
  const actions = [...probes(files), edit, { op: 'check' }, { op: 'finish' }]
  let checks = 0
  const check = () => {
    checks++
    assert.equal(files.get(edit.path).split('\n')[6], 'edited')
    return '新增类型错误 0 []'
  }
  const fail = await balancedApply(files, [...actions, edit], check)
  assert.match(fail.reply, /^本批未修改/)
  assert.equal(checks, 0)
  assert.deepEqual(files, data(2))
  const { reply, done } = await balancedApply(files, actions, check)
  assert.equal(checks, 1)
  assert.equal(done, true)
  assert.match(reply, /^已修改 src\/1.ts\n新增类型错误 0 \[\]/)
  assert.match(reply, /7 edited\n/)
  assert.ok(reply.length <= 16_000)
})

test('mixed large lookups, diagnostic overflow and protected content remain bounded and labelled', async () => {
  const files = data(3, 250)
  files.set('src/private.ts', 'C:/Users/temporary/example')
  const actions = [{ op: 'check' }, { op: 'search', q: 'xxxx' }, ...[...files.keys()].map(path => read(path))]
  const { reply } = await balancedApply(files, actions, () => '新增类型错误 20 [' + 'x'.repeat(20_000) + ']')
  assert.ok(reply.length <= 16_000)
  assert.match(reply, /^新增类型错误 20（检查明细已截断）/)
  assert.match(reply, /\[2\] search\nsrc\/0.ts:1/)
  assert.match(reply, /\[6\] read\n受保护内容已省略/)
  assert.doesNotMatch(reply, /temporary/)
})
