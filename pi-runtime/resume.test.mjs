import { test } from 'node:test'
import assert from 'node:assert/strict'
import { resumeExtension } from './resume.mjs'

function fixture() {
  const handlers = {}
  const sent = []
  resumeExtension({
    on: (name, callback) => { handlers[name] = callback },
    registerCommand: (name, command) => { handlers[name] = command.handler },
    sendMessage: (message, options) => sent.push({ message, options }),
  })
  return { handlers, sent }
}

test('only sets stable start instructions, without per-request or timer hooks', () => {
  const { handlers, sent } = fixture()
  assert.deepEqual(Object.keys(handlers).sort(), ['before_agent_start', 'piazza-resume-session'])
  const start = handlers.before_agent_start
  const event = { messageType: 'user', systemPrompt: 'previous instructions' }
  const base = start(event, {}).systemPrompt
  assert.match(base, /^previous instructions\n\n.*中文/)
  assert.doesNotMatch(base, /秒|commentary/)
  assert.equal(start(event, {}).systemPrompt, base)
  assert.match(start(event, { model: { id: 'deepseek-flash' } }).systemPrompt, /可见正文/)
  assert.match(start(event, { model: { api: 'openai-responses' } }).systemPrompt, /commentary.*final_answer/)
  assert.deepEqual(sent, [])
})

test('resume uses the same instructions, unrelated hidden work gets none', async () => {
  const { handlers, sent } = fixture()
  await handlers['piazza-resume-session']('', { isIdle: () => true })
  assert.equal(sent[0].options.triggerTurn, true)
  const event = { messageType: 'custom', systemPrompt: 'base', message: sent[0].message }
  const ctx = { model: { provider: 'deepseek' } }
  assert.deepEqual(handlers.before_agent_start(event, ctx),
    handlers.before_agent_start({ messageType: 'user', systemPrompt: 'base' }, ctx))
  assert.equal(handlers.before_agent_start({ ...event, message: { customType: 'other' } }, ctx), undefined)
})
