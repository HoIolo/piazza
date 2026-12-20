import test from 'node:test'
import assert from 'node:assert/strict'
import { batch } from './batch.mjs'
import { reader } from './observe.mjs'

const target = { pid: 23, window_id: 102 }
const click = { tool: 'click', args: { name: 'Next' } }
const steps = [{ click: { ...target, name: 'First' } }, click, click]
const signal = new AbortController().signal
const response = (data = {}, images = []) => ({
  text: 'run_steps: 1/1 steps ok\n1. click ok', images, structuredJson: JSON.stringify(data),
})
const ok = response({ steps: [{ ok: true }] })

test('one observation per batch, with inherited targets and position feedback', async () => {
  const calls = []
  const result = await batch({ steps }, 'visual', async (_, request, meta) => {
    calls.push({ request, meta })
    return ok
  }, signal)
  assert.match(result.text, /3\/3/)
  assert.deepEqual(calls.map(c => c.meta.index), [1, 2, 3])
  assert.deepEqual(calls.map(c => c.request.window_id), [102, 102, 102])
  assert.deepEqual(calls.map(c => c.request.observe), [undefined, undefined, {
    include_screenshot: true, include_accessibility_tree: false, max_image_dimension: 1280,
  }])
})

test('explicit checks avoid reads and stop on the first failed check', async () => {
  let count = 0
  const result = await batch({ steps }, 'ui', async (_, req) => {
    assert.equal(req.observe, undefined)
    return ++count === 2 ? response({ failed_step: 0 }) : ok
  }, signal)
  assert.equal(count, 2)
  assert.equal(result.isError, true)
  assert.match(result.text, /Step 2\/3 failed.*1 not run/)
  const step = { ...click, expect: [{ name: 'Done' }] }
  await batch({ steps: [step] }, 'ui', async (_, req) => {
    assert.equal(req.observe, undefined)
    return ok
  }, signal)
})

test('validate the full list before execution, and respect cancellation between actions', async () => {
  const controller = new AbortController()
  let count = 0
  const call = async () => { count++; controller.abort(); return ok }
  await assert.rejects(batch({ steps: [...steps, { tool: 'oops' }] }, 'auto', call, signal), /Invalid/)
  assert.equal(count, 0)
  await assert.rejects(batch({ steps }, 'auto', call, controller.signal), /abort/i)
  assert.equal(count, 1)
})

test('ambiguous app names never capture a window', async () => {
  const w = { ...target, app_name: 'editor.exe' }
  const { read } = reader(async name => {
    assert.equal(name, 'list_windows')
    return response({ windows: [w, { ...w, window_id: 103 }] })
  })
  assert.equal((await read({ app: 'Editor' }, signal)).isError, true)
})

test('ignore title bar buttons, remember visual mode, and respect explicit text-only reads', async () => {
  const reads = []
  const { read } = reader(async (_, args) => {
    reads.push(args.include_screenshot)
    return args.include_screenshot ? response({}, [{}]) :
      response({ tree_markdown: '- Window\n  - [0] TitleBar\n    - [1] Button "Close"' })
  })
  await read({ ...target, include_screenshot: false }, signal)
  await read(target, signal)
  await read(target, signal)
  await read({ ...target, query: 'name' }, signal)
  assert.deepEqual(reads, [false, false, true, true, false])
})

test('an explicit image with real controls does not switch future reads to visual', async () => {
  const { read, modeFor } = reader(async () => response({ element_count: 2 }, [{}]))
  await read({ ...target, include_screenshot: true }, signal)
  assert.equal(modeFor(target), 'auto')
})
