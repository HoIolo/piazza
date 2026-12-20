import assert from 'node:assert/strict'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'
import { snapshot } from './snapshot.mjs'
import { typeErrors } from './types.mjs'

const blank = new Map()
const single = text => new Map([['src/a.ts', text]])
const issue = code => ({ file: 'src/a.ts', code })

test('checks syntax and types, never running submitted code or returning its diagnostic text', async () => {
  const source = single("export const privateField: number = 'secret'; throw new Error('not executed')")
  const syntax = single('export const privateField = (')
  const [types, parse] = await Promise.all([typeErrors(source, blank), typeErrors(syntax, blank)])
  assert.deepEqual(types, [issue(2322)])
  assert.ok(parse.some(x => x.file === 'src/a.ts' && x.code === 1109))
})

test('relative and alias imports resolve in the snapshot and changes invalidate unchanged callers', async () => {
  const base = single("import { value } from '@/model'; export const view: string = value")
  const files = new Map([...base, ['src/model.ts', "export const value = 'name'"]])
  assert.deepEqual(await typeErrors(base, blank), [issue(2307)])
  assert.deepEqual(await typeErrors(files, blank), [])
  const changed = new Map(files).set('src/model.ts', 'export const value = 17')
  assert.deepEqual(await typeErrors(changed, files), [issue(2322)])
  const renamed = single("import { value } from './model'; export const view: string = value")
  assert.deepEqual(await typeErrors(renamed, files), [issue(2307)])
})

test('movement keeps a pre-existing diagnostic exempt but extra occurrences count', async () => {
  const first = "export const one: number = 'none'"
  const second = "export const two: number = 'none'"
  assert.deepEqual(await typeErrors(single('\n\n' + first), single(first)), [])
  assert.deepEqual(await typeErrors(single(first + '\n' + second), single(first)), [issue(2322)])
  assert.deepEqual(await typeErrors(single(second), single(first)), [issue(2322)])
  assert.deepEqual(await typeErrors(single(first), single('export const one: string = 1')), [issue(2322)])
})

test('host files outside the snapshot cannot satisfy path references or imports', async () => {
  const physical = fileURLToPath(new URL('../../../src/vite-env.d.ts', import.meta.url)).replaceAll('\\', '/')
  const diagnostics = await typeErrors(single(
    '/// <reference path="' + physical + '" />\n' +
    "import { useChatStore } from '@/store/chat/store'; export const all = useChatStore"
  ), blank)
  assert.ok(diagnostics.some(x => x.code === 6053))
  assert.ok(diagnostics.some(x => x.code === 2307))
  assert.ok(diagnostics.every(x => x.file === 'src/a.ts'))
})

test('the six historical multi-file fixes introduce no type errors', async () => {
  for (const id of ['c11ba77', 'b2b5fd0', 'be0fe85', '3d41e8e', '7100d3a', '75bf55e']) {
    const original = snapshot(id + '^').files
    const fixed = snapshot(id).files
    assert.deepEqual(await typeErrors(fixed, original), [], id)
  }
})
