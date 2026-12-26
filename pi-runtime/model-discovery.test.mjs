import test from 'node:test'
import assert from 'node:assert/strict'
import { createServer } from 'node:http'
import { once } from 'node:events'
import { discoverModels, modelUrls, publicModels } from './model-discovery.mjs'

const api = 'openai-completions'
async function endpoint(t, handle) {
  const server = createServer(handle)
  server.listen(0, '127.0.0.1')
  await once(server, 'listening')
  t.after(() => { server.closeAllConnections(); server.close() })
  return 'http://127.0.0.1:' + server.address().port
}

test('uses compatible roots, versioned paths and gateway prefixes', () => {
  assert.deepEqual(modelUrls('https://example.test/'), ['https://example.test/v1/models','https://example.test/models'])
  assert.deepEqual(modelUrls('https://example.test/models/'), ['https://example.test/models'])
  for (const path of ['v1','v1/','v1/models','v1/chat/completions','v1/responses']) {
    assert.deepEqual(modelUrls('https://example.test/api/' + path), ['https://example.test/api/v1/models'])
  }
  assert.deepEqual(modelUrls('https://example.test/gateway/'), ['https://example.test/gateway/models','https://example.test/gateway/v1/models'])
  for (const bad of ['ftps://host','file:///etc/file','https://u:p@example.test','https://example.test/?key=hidden','x']) {
    assert.throws(() => modelUrls(bad))
  }
})

test('same-origin fallback and explicit key, no extra auth or config fields', async t => {
  const requests = []
  const baseUrl = await endpoint(t, (req, res) => {
    requests.push([req.method,req.url,req.headers.authorization])
    if (req.url === '/v1/models') return res.writeHead(404).end()
    res.end(JSON.stringify({data:[
      {id:' demo ', display_name:'Demo',context_length:200000, apiKey:'invalid',headers:{x:'redacted'},provider:'other',baseUrl:'https://invalid'},
      {id:'demo'},null,{}, {id:'gpt-6.3-astra'}, {id:'bad\nid'},
    ]}))
  })
  const result = await discoverModels({api,baseUrl,apiKey:'fixture'}, AbortSignal.timeout(2000),
    id => id === 'gpt-6.3-astra' ? {reasoning:true, input:['text','image'], contextWindow:272000, headers:{secret:'never'}} : undefined)
  assert.deepEqual(requests,[['GET','/v1/models','Bearer fixture'],['GET','/models','Bearer fixture']])
  assert.deepEqual(JSON.parse(JSON.stringify(result)), [
    {id:'demo',name:'Demo',contextWindow:200000},
    {id:'gpt-6.3-astra',reasoning:true,input:['text','image'],contextWindow:272000},
  ])
})

test('anonymous local gateways and environment references work, commands are never run', async t => {
  const keys = []
  const baseUrl = await endpoint(t, (req,res) => {
    keys.push(req.headers.authorization)
    res.end(JSON.stringify({models:['model-a','model-b']}))
  })
  process.env.PIAZZA_DISCOVERY_TEST_KEY = 'example'
  t.after(() => { delete process.env.PIAZZA_DISCOVERY_TEST_KEY })
  for (const apiKey of ['', '$PIAZZA_DISCOVERY_TEST_KEY']) {
    const list = await discoverModels({api:'openai-responses',baseUrl,apiKey}, AbortSignal.timeout(2000))
    assert.deepEqual(list.map(m => m.id), ['model-a','model-b'])
  }
  for (const apiKey of ['!echo forbidden','$PIAZZA_NOT_A_REAL_SECRET_42']) {
    await assert.rejects(discoverModels({api,baseUrl,apiKey}, AbortSignal.timeout(2000)))
  }
  assert.deepEqual(keys,[undefined,'Bearer example'])
})

test('does not follow redirects, echo untrusted server errors, or retry rejected credentials', async t => {
  const hits = []
  const baseUrl = await endpoint(t, (req,res) => {
    hits.push(req.url)
    if (req.url.startsWith('/deny')) return res.writeHead(401).end('never-show-this-token')
    if (req.url.startsWith('/invalid')) return res.end('<html>never-show-this-token</html>')
    if (req.url.startsWith('/huge')) return res.writeHead(200, {'content-length':5_000_000}).end('never-show-this-token')
    res.writeHead(302,{location:'/leak'}).end()
  })
  for (const [name, re] of [['deny',/权限/],['redirect',/重定向/],['invalid',/JSON/],['huge',/过大/]]) {
    await assert.rejects(discoverModels({api,baseUrl:baseUrl+'/'+name,apiKey:'never-show-this-token'},AbortSignal.timeout(2000)), err =>
      re.test(err.message) && !err.message.includes('never-show-this-token'))
  }
  assert.equal(hits.length,4)
  assert.throws(() => publicModels({data:[]}),/没有获取/)
  assert.throws(() => publicModels({error:{message:'secret'}}),/模型列表/)
})

test('hung endpoint can be cancelled', async t => {
  const baseUrl = await endpoint(t, () => {})
  await assert.rejects(discoverModels({api,baseUrl},AbortSignal.timeout(100)),/超时/)
})
