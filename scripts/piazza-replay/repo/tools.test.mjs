import assert from 'node:assert/strict'
import { test } from 'node:test'
import { apply, changes, parse, protocol } from './tools.mjs'

const data = () => new Map([
  ['src/a.ts', 'head\nold\nlast'],
  ['src/ui/b.tsx', 'first\ntarget\nlast'],
  ['src/ui/style.module.css', '.target {\n}'],
])
const edit = (path, from, to, text) => ({ op: 'edit', path, from, to, text })
const finish = { op: 'finish' }

test('both batches advertised in the tool prompt parse, malformed and oversized batches consume no edits', async () => {
  const examples = protocol.split('\n').filter(l => l.startsWith('[')).map(parse)
  assert.deepEqual(examples.map(xs => xs.map(x => x.op)), [
    ['find', 'search', 'read'], ['edit', 'create', 'check', 'finish'],
  ])
  assert.deepEqual(parse('```json\n[{"op":"finish"}]\n```'), [finish])
  assert.equal(parse(JSON.stringify(Array(12).fill(finish))).length, 12)
  const files = data()
  for (const input of ['null', '{', '[null]', '[{"path":"x"}]', JSON.stringify(Array(13).fill(finish))]) {
    const ops = parse(input)
    assert.deepEqual(ops, [])
    assert.match((await apply(files, ops)).reply, /work/)
  }
  assert.deepEqual(changes(data(), files), [])
})

test('find, literal search and one-based read narrow the snapshot without disclosing protected content', async () => {
  const files = data()
  files.set('src/user.ts', 'export const demo = "C:/Users/temporary/demo"')
  const { reply } = await apply(files, [
    { op: 'find', q: 'Other|STYLE' },
    { op: 'search', q: 'HEAD|TaRGet', in: 'src/ui/b' },
    { op: 'search', q: 'tar.et' },
    { op: 'read', path: 'src/a.ts', from: 2, to: 2 },
    { op: 'read', path: 'src/user.ts' },
  ])
  assert.match(reply, /src\/ui\/style\.module\.css/)
  assert.match(reply, /src\/ui\/b\.tsx:2 target/)
  assert.match(reply, /未找到/)
  assert.match(reply, /src\/a\.ts 共 3 行\n2 old/)
  assert.match(reply, /受保护内容已省略/)
  assert.doesNotMatch(reply, /head|last|temporary/)
})

test('creation is restricted to virtual sources, paths outside the snapshot cannot be read or patched', async () => {
  const files = data()
  for (const path of ['../a.ts', 'src/../a.ts', 'src/sub/../../a.ts', '/src/a.ts', 'C:/a.ts',
    'src/a.ts/../b.ts', 'src\\a.ts', 'src/a.js', 'scripts/a.ts', 'src/x.json', 'src/a.ts\0.css']) {
    const { reply } = await apply(files, [{ op: 'read', path }])
    assert.match(reply, /文件不存在/)
    for (const op of ['edit', 'create']) {
      const denied = await apply(files, [{ op, path, text: 'no', from: 1, to: 1 }, finish])
      assert.match(denied.reply, /非法路径/)
      assert.ok(!denied.done)
    }
  }
  assert.deepEqual(files, data())
})

test('edits in multiple files use the original line numbers and are visible to the same batch check', async () => {
  const files = data()
  const diff = [
    ['src/a.ts', 'prefix\nhead\nnew\nsecond'],
    ['src/ui/b.tsx', 'first\ncomponent\nlast'],
    ['src/new-mod/index.ts', 'export const value = 42'],
  ]
  let checks = 0
  const result = await apply(files, [
    edit('src/a.ts', 1, 0, 'prefix'),
    edit('src/ui/b.tsx', 2, 2, 'component\n'),
    edit('src/a.ts', 2, 2, 'new\r\nsecond'),
    edit('src/a.ts', 3, 3, ''),
    { op: 'create', path: diff[2][0], text: diff[2][1] },
    { op: 'check' }, { op: 'read', path: 'src/a.ts' }, finish,
  ], () => {
    assert.deepEqual(changes(data(), files), diff)
    checks++
    return 'checked'
  })
  assert.equal(result.done, true)
  assert.equal(checks, 1)
  assert.match(result.reply, /checked\n+src\/a\.ts 共 4 行\n1 prefix\n2 head\n3 new\n4 second/)
})

test('a rejected edit cancels every change in the batch, including creates, check and finish', async () => {
  const target = 'src/ui/b.tsx'
  const files = data()
  for (const bad of [
    edit(target, 2, 99, 'outside'), edit(target, 1, 2, 'overlap'),
    edit(target, 1.5, 2, 'fraction'), edit(target, 0, 0, 'zero'),
    edit('src/missing.ts', 1, 1, 'absent'), edit(target, 1, 1, 'x'.repeat(30001)),
    { op: 'create', path: 'src/ui/style.module.css', text: 'exists' },
    { op: 'create', path: 'src/new.ts', text: 'duplicate' },
  ]) {
    const result = await apply(files, [
      edit('src/a.ts', 1, 1, 'first'), { op: 'create', path: 'src/new.ts', text: 'new' },
      edit(target, 2, 2, 'second'), bad, { op: 'check' }, finish,
    ], () => assert.fail('no check on failed edit'))
    assert.match(result.reply, /本批未修改/)
    assert.ok(!result.done)
    assert.deepEqual(files, data())
  }
})
