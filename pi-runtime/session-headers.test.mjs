import assert from 'node:assert/strict'
import { existsSync } from 'node:fs'
import { mkdtemp, rm, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import test from 'node:test'
import { installSessionHeaders } from './session-headers.mjs'

function fixture(manager) {
  const invoke = (model, context, options) => options.transformHeaders(context)
  const runtime = { stream: invoke, streamSimple: invoke }
  installSessionHeaders(runtime, manager)
  return runtime
}

test('session templates are request-local, preserve extension hooks and respect overrides', async () => {
  const runtime = fixture({ getSessionId: () => 'parent' })
  const original = Object.freeze({ 'X-Chat': '{{sessionId}}', 'X-Static': 'prefix-{{sessionId}}' })
  const headers = await runtime.stream({}, original, {
    sessionId: 'child',
    transformHeaders: async h => ({ ...h, 'X-Extension': h['X-Chat'] }),
  })
  assert.deepEqual(headers, { 'X-Chat': 'child', 'X-Static': 'prefix-{{sessionId}}', 'X-Extension': 'child' })
  assert.equal(runtime.streamSimple({}, original)['X-Chat'], 'parent')
  const overrides = { 'X-Session-Affinity': 'manual' }
  const model = { api: 'anthropic-messages', compat: { sendSessionAffinityHeaders: true } }
  assert.equal(runtime.stream(model, overrides), overrides)
  assert.deepEqual(runtime.stream(model, {}), { 'x-session-affinity': 'parent' })
  assert.deepEqual(runtime.stream({ ...model, api: 'google-generative-ai' }, {}), {})
  model.compat.sendSessionAffinityHeaders = false
  assert.deepEqual(runtime.stream(model, {}), {})
  assert.deepEqual(runtime.stream({}, {}), {})
})

test('standalone workers reuse an ID across retries and never share it with another worker', () => {
  const worker = fixture()
  const send = r => r.streamSimple({}, { 'X-Chat': '{{sessionId}}' })['X-Chat']
  const id = send(worker)
  assert.match(id, /^[a-f0-9-]{36}$/)
  assert.equal(send(worker), id)
  assert.notEqual(send(fixture()), id)
})

const sdk = ['./', '../src-native/resources/pi-runtime/']
  .map(dir => new URL(dir + 'node_modules/@earendil-works/pi-coding-agent/dist/bundle/index.js', import.meta.url))
  .find(url => existsSync(url))

test('Pi sends opt-in headers over Chat Completions, including title and uncached requests', {
  skip: !sdk && 'requires the packaged SDK or npm ci in pi-runtime',
}, async t => {
  const dir = await mkdtemp(join(tmpdir(), 'PiazzaSessionHeaders-'))
  t.after(() => rm(dir, { recursive: true, force: true }))
  const { ModelRuntime } = await import(sdk)
  const modelsPath = join(dir, 'models.json')
  const id = 'deepseek/deepseek-v4.1-flash'
  const base = { api: 'openai-completions', apiKey: 'fixture', models: [{ id }], baseUrl: 'https://example.invalid/v1' }
  const providers = {
    opengo: { ...base, baseUrl: 'https://api.commandcode.ai/provider/v1', compat: { sendSessionAffinityHeaders: true } },
    custom: { ...base, headers: { 'CommandCode-Session-Id': '{{sessionId}}', 'X-Tenant': 'team-a' } },
    plain: base,
  }
  await writeFile(modelsPath, JSON.stringify({ providers }))
  const runtime = await ModelRuntime.create({ modelsPath, authPath: join(dir, 'auth.json') })
  t.after(() => runtime.dispose())
  let current = 'chat-one'
  installSessionHeaders(runtime, { getSessionId: () => current })
  async function send(provider, options = {}) {
    let request
    const result = await runtime.completeSimple(runtime.getModel(provider, id), {
      messages: [{ role: 'user', content: 'test', timestamp: 1 }],
    }, {
      ...options, maxRetries: 0,
      fetch: async (url, init) => {
        request = { url, headers: new Headers(init.headers), body: JSON.parse(init.body) }
        const chunk = { id: 'test', choices: [{ index: 0, delta: { content: 'ok' }, finish_reason: 'stop' }] }
        return new Response('data: ' + JSON.stringify(chunk) + '\n\ndata: [DONE]\n\n', {
          headers: { 'Content-Type': 'text/event-stream' },
        })
      },
    })
    assert.equal(result.stopReason, 'stop', result.errorMessage)
    return request
  }
  for (const options of [{ sessionId: current }, {}, { sessionId: current, cacheRetention: 'none' }]) {
    const { url, headers, body } = await send('opengo', options)
    assert.equal(url, 'https://api.commandcode.ai/provider/v1/chat/completions')
    assert.equal(headers.get('x-session-affinity'), current)
    assert.equal(body.prompt_cache_key, undefined)
  }
  const [child, title] = await Promise.all([send('custom', { sessionId: 'child' }), send('custom')])
  assert.equal(child.headers.get('commandcode-session-id'), 'child')
  assert.equal(title.headers.get('commandcode-session-id'), current)
  assert.equal(title.headers.get('x-tenant'), 'team-a')
  current = 'chat-two'
  assert.equal((await send('custom')).headers.get('commandcode-session-id'), current)
  const plain = await send('plain', { sessionId: current })
  for (const header of ['commandcode-session-id', 'x-tenant', 'x-session-affinity']) {
    assert.equal(plain.headers.has(header), false)
  }
})
