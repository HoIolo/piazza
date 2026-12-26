import test from 'node:test'
import assert from 'node:assert/strict'
import { existsSync } from 'node:fs'
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { updateProvider } from './model-catalog.mjs'

test('a failed refresh cannot overwrite a usable cache or advance its timestamp', async () => {
  const previous = { models: [{id:'cached'}], lastModified: 100 }
  let writes = 0
  const store = { read: async () => previous, write: async () => { writes++ } }
  const provider = { id:'openai', refreshModels: async ctx => {
    await ctx.publish({persist:{models:[], checkedAt:Date.now()}})
    throw new Error('unavailable')
  } }
  await assert.rejects(updateProvider(provider, store, 55, new AbortController().signal), /unavailable/)
  assert.equal(writes,0)
  for (const lastModified of [0, 1, 99]) {
    provider.refreshModels = ctx => ctx.publish({persist:{models:[{id:'stale'}],lastModified}})
    await updateProvider(provider, store, 55, new AbortController().signal)
  }
  assert.equal(writes,0)
})

const root = [new URL('./', import.meta.url), new URL('../src-native/resources/pi-runtime/', import.meta.url)]
  .find(url => existsSync(new URL('node_modules/@earendil-works/pi-coding-agent/dist/bundle/index.js',url)))

test('newer public data reaches the bundled runtime without user credentials and survives offline', {
  skip: !root && 'requires the packaged SDK or npm ci in pi-runtime',
}, async t => {
  const dir = await mkdtemp(join(tmpdir(), 'PiazzaCatalog-'))
  const oldOffline = process.env.PI_OFFLINE
  delete process.env.PI_OFFLINE
  t.after(async () => {
    if (oldOffline !== undefined) process.env.PI_OFFLINE = oldOffline
    else delete process.env.PI_OFFLINE
    await rm(dir, {recursive:true,force:true})
  })
  const { syncCatalog } = await import(new URL('model-catalog.mjs',root))
  const { ModelRuntime } = await import(new URL('node_modules/@earendil-works/pi-coding-agent/dist/bundle/index.js',root))
  const modelsPath = join(dir,'models.json')
  await writeFile(modelsPath, JSON.stringify({providers:{'example-private':{
    api:'openai-completions',baseUrl:'https://example.invalid/v1',apiKey:'demo-only',models:[{id:'local'}],
  }}}))
  const opts = {modelsPath,authPath:join(dir,'auth.json')}
  const models = await ModelRuntime.create(opts)
  const baseline = models.getModel('openai','gpt-6.3-astra')
  assert.ok(baseline)
  const published = {...baseline, id:'new-catalog-test', name:'Mock test'}
  const date = new Date(Date.now() + 86_400_000).toUTCString()
  let calls = 0, providerCalls = 0, failure = false
  const requests = []
  t.mock.method(globalThis,'fetch',async (url, options) => {
    calls++
    const api = new URL(url)
    requests.push([api.hostname,api.pathname, new Headers(options.headers).get('authorization')])
    if (api.pathname.endsWith('/openai')) {
      providerCalls++
      if (failure) return new Response(null, {status:403})
      return Response.json([published], {headers:{'last-modified':date,etag:'new'}})
    }
    return new Response(null,{status:404})
  })
  const [a,b] = await Promise.all([syncCatalog(dir),syncCatalog(dir)])
  assert.equal(a.failed,0)
  assert.equal(a.updated,b.updated)
  assert.equal(providerCalls,1)
  assert.ok(requests.every(([host,path,auth]) => host==='pi.dev' && !path.includes('example-private') && !auth))
  const before = calls
  await syncCatalog(dir)
  assert.equal(calls,before)
  await models.refresh({allowNetwork:false})
  assert.equal(models.getModel('openai', published.id)?.name, 'Mock test')
  assert.equal(models.getModel('example-private','local')?.id, 'local')
  const cachePath = join(dir,'models-store.json')
  const cached = JSON.parse(await readFile(cachePath, 'utf8'))
  assert.equal(cached.openai.models[0].id, published.id)
  failure = true
  const failed = await syncCatalog(dir,true)
  assert.equal(providerCalls,2)
  assert.equal(failed.failed,1)
  assert.equal(failed.updated,a.updated)
  assert.deepEqual(JSON.parse(await readFile(cachePath,'utf8')),cached)
  process.env.PI_OFFLINE = '1'
  assert.equal((await syncCatalog(dir,true)).offline,true)
  assert.equal(providerCalls,2)
  const restarted = await ModelRuntime.create(opts)
  assert.equal(restarted.getModel('openai',published.id)?.name,'Mock test')
})
