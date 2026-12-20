import { test } from 'node:test'
import assert from 'node:assert/strict'
import { codingExtension } from './coding-extension.mjs'

function harness(name = 'read', source = 'builtin') {
  const events = {}, log = [], data = { text: 'untouched' }
  const definition = {
    name,
    async execute(id, input, signal, update, ctx) {
      assert.equal(this, definition)
      log.push({ id, input, signal, update, ctx })
      if (input.fail) throw Error('denied')
      return { content: [{ type: 'text', text: 'actual' }], details: { id }, structuredContent: data }
    },
  }
  const session = {
    getAllTools: () => [{ name, sourceInfo: { source } }],
    getToolDefinition: () => definition,
  }
  const start = prompt => {
    events.before_agent_start({ prompt })
    events.turn_start()
  }
  function call(id, opts) {
    events.tool_call({ toolCallId: id, toolName: name, ...opts })
  }
  const run = (id, input = { path: 'a.ts' }, options = {}) => {
    call(id, options.event)
    return definition.execute(id, input, options.signal, options.update, options.ctx)
  }
  codingExtension({ on: (type, cb) => { events[type] = cb } }, () => session)
  start('请修复重复输出')
  return { events, run, log, call, start, data }
}

test('identical in-flight native queries execute once with independent results and no retained file cache', async () => {
  for (const name of ['read', 'grep', 'ls', 'find']) {
    const { run, log } = harness(name)
    const [first, next] = await Promise.all([run('a'), run('b')])
    assert.equal(log.length, 1)
    assert.deepEqual(first, next)
    assert.notEqual(first.structuredContent, next.structuredContent)
    assert.notEqual(first.content[0], next.content[0])
    await run('c')
    assert.equal(log.length, 2)
  }
})

test('different signals, ranges, cwd, images and nested calls remain independent', async () => {
  const { run, log } = harness()
  const jobs = [
    run(1), run(2, undefined, { signal: new AbortController().signal }),
    run(3, { path: 'a.ts', limit: 1 }), run(4, undefined, { ctx: { cwd: 'other' } }),
    run(5, { path: 'a.png' }), run(6, { path: 'a.png' }),
    run(7, undefined, { event: { parentToolCallId: 'abc' } }),
  ]
  await Promise.all(jobs)
  assert.equal(log.length, jobs.length)
})

test('custom tools, mixed batches, no-edit prompts, and failed calls do not poison future runs', async () => {
  for (const args of [['read', 'extension'], ['bash'], ['edit'], ['write']]) {
    const { run, log } = harness(...args)
    await Promise.all([run(1), run(2)])
    assert.equal(log.length, 2)
  }
  const { start, events, run, log } = harness()
  events.tool_call({ toolName: 'bash', toolCallId: 'x' })
  await Promise.all([run(1), run(2)])
  start('只分析')
  await Promise.all([run(3), run(4)])
  assert.equal(log.length, 4)
  start('修复解析错误')
  const fail = { path: 'a.ts', fail: true }
  const errors = await Promise.allSettled([run(5, fail), run(6, fail)])
  assert.ok(errors.every(e => e.reason.message === 'denied'))
  await assert.rejects(run(7, fail), /denied/)
  assert.equal(log.length, 6)
})

const make = (start, count) => Array.from({ length: count }, (_, i) =>
  'line-' + (i + start) + '-' + 'a'.repeat(100)).join('\n')

function reader() {
  const { call, events, data } = harness()
  const footer = '\n\n[40 more lines in file. Use offset=61 to continue.]'
  const read = (offset, size, opts) => {
    events.turn_start()
    call('step')
    const text = make(offset, size) + footer
    return events.tool_result({
      toolName: 'read', toolCallId: 'step', input: { path: 'a.ts', offset, limit: size },
      content: [{ type: 'text', text }], structuredContent: data, ...opts,
    })
  }
  assert.equal(read(1, 40), undefined)
  return { read, events, data }
}

test('suppress only confirmed prefix overlap, keeping new lines, context, continuation and structured data', () => {
  const { read, data } = reader()
  const projected = read(21, 40)
  assert.equal(projected.structuredContent, data)
  const text = projected.content[0].text
  assert.match(text, /21–37/)
  assert.ok(text.includes(make(38, 23)))
  assert.doesNotMatch(text, /line-21-/)
  assert.match(text, /offset=61/)
  assert.equal(read(21, 40), undefined)
})

test('keep explicit rereads, changed lines, media, failures, compaction and interrupted batches intact', () => {
  assert.equal(reader().read(1, 40), undefined)
  assert.equal(reader().read(15, 15), undefined)
  const changed = [{ type: 'text', text: make(21, 40).replace('line-31-', 'edited') }]
  for (const opts of [{ content: changed }, { isError: true }, { content: [{ type: 'image' }] }]) {
    assert.equal(reader().read(21, 40, opts), undefined)
  }
  for (const type of ['agent_end', 'session_compact', 'session_start', 'tool_call']) {
    const { events, read } = reader()
    events[type]({ toolName: 'edit', toolCallId: 'e' })
    assert.equal(read(21, 40), undefined)
  }
})
