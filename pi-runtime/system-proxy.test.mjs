import assert from 'node:assert/strict'
import test from 'node:test'
import {createServer} from 'node:http'
import {existsSync, mkdtempSync, writeFileSync, unlinkSync, rmdirSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {join} from 'node:path'
import {once} from 'node:events'
import {proxyPlan, windowsProxy} from './system-proxy.mjs'

const snapshot = (proxy, bypass = '') => JSON.stringify({proxy, bypass})
test('Windows proxy protocols, host rules and LAN bypass are preserved', () => {
  const config = windowsProxy(snapshot('http=127.0.0.1:8888;https=127.0.0.1:7890;socks=bad',
    'localhost;127.*;192.168.*;10.*;172.16.*;<local>;*.corp.example;proxy.invalid:8888'))
  assert.equal(config.http,'http://127.0.0.1:8888')
  assert.equal(config.https,'http://127.0.0.1:7890')
  for(const host of ['localhost','127.0.0.1','[::1]','10.10.1.4','192.168.0.2','172.16.0.3','host','dev.corp.example','proxy.invalid:8888']) {
    assert.equal(config.bypass('https://' + host), true, host)
  }
  for(const host of ['api.openai.com','pi.dev','proxy.invalid:1111','host.corp.example.net','192x168.domain.test']) {
    assert.equal(config.bypass('https://' + host), false, host)
  }
  assert.equal(windowsProxy(snapshot('https=127.0.0.1:7890')).bypass('http://host.test'),true)
  assert.equal(windowsProxy(snapshot('socks=127.0.0.1:9999')),undefined)
  assert.equal(windowsProxy(snapshot('http://user:pass@foo.example')),undefined)
  assert.equal(windowsProxy('not json'),undefined)
})

const settings = httpProxy => ({getGlobalSettings:()=>({httpProxy}), getHttpIdleTimeoutMs:()=>undefined})
test('custom proxy wins over system, then environment, then direct', () => {
  const env = { HTTPS_PROXY: 'http://terminal.test:9090' }
  const sys = snapshot('127.0.0.1:7890')
  const custom = proxyPlan('proxy.test:7891', sys, env)
  assert.equal(custom.source, 'custom')
  assert.equal(custom.https, 'http://proxy.test:7891')
  assert.equal(proxyPlan('socks5://[::1]:1080', sys, env).https, 'socks5://[::1]:1080')
  assert.equal(proxyPlan('', sys, env).https, 'http://127.0.0.1:7890')
  assert.equal(proxyPlan('', null, env).https, env.HTTPS_PROXY)
  assert.equal(proxyPlan('', null, {}).source, 'direct')
  for (const invalid of ['ftp://host', 'http://host:0', 'http://host/path', 'https://host:99999']) {
    assert.equal(proxyPlan(invalid, sys, env).invalid, true)
  }
})

test('CIDR and hostname bypass rules do not leak into other subnets', () => {
  const config = windowsProxy(snapshot('proxy.test:7890', '10.2.0.0/16;2001:db8:1::/48;*.local;bad/bits'))
  for (const host of ['10.2.0.1', '[2001:db8:1::1]', 'service.local']) {
    assert.equal(config.bypass('https://' + host), true)
  }
  for (const host of ['10.3.0.1', '[2001:db8:2::1]', 'service.local.example']) {
    assert.equal(config.bypass('https://' + host), false)
  }
})

const runtime = [new URL('./', import.meta.url), new URL('../src-native/resources/pi-runtime/', import.meta.url)]
  .find(path => existsSync(new URL('node_modules/@earendil-works/pi-coding-agent/dist/core/http-dispatcher.js',path))
    && existsSync(new URL('system-proxy.mjs',path)))

test('the packaged SDK tunnels public hosts, contacts loopback directly and never exports proxy hints',{
  skip: !runtime && 'requires the bundled Pi SDK or npm ci in pi-runtime',
},async t=>{
  const proxy=createServer()
  const local=createServer((req,res)=>res.end('local'))
  let hops=0
  proxy.on('connect',(req,socket)=>{
    hops++
    assert.equal(req.url,'public.invalid:80')
    socket.write('HTTP/1.1 200 Connection Established\r\n\r\n')
    socket.once('data',()=>socket.end('HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nproxy'))
  })
  for(const server of [proxy,local]) {
    server.listen(0,'127.0.0.1')
    await once(server,'listening')
    t.after(()=>{server.closeAllConnections();server.close()})
  }
  const http=await import(new URL('node_modules/@earendil-works/pi-coding-agent/dist/core/http-dispatcher.js',runtime))
  const {configurePiHttp}=await import(new URL('system-proxy.mjs',runtime))
  const keys=['HTTPS_PROXY','HTTP_PROXY','http_proxy','https_proxy','NO_PROXY','no_proxy','ALL_PROXY','PIAZZA_WINDOWS_PROXY']
  const prev=keys.map(k=>[k,process.env[k]])
  for(const k of keys) delete process.env[k]
  t.after(()=>{for(const [key,v] of prev) if(v!==undefined) process.env[key]=v})
  process.env.PIAZZA_WINDOWS_PROXY=snapshot('127.0.0.1:'+proxy.address().port,'<local>;127.*')
  configurePiHttp(settings(),http)
  for(const k of keys) assert.equal(process.env[k],undefined)
  const read=async url=>(await fetch(url,{signal:AbortSignal.timeout(3000)})).text()
  assert.equal(await read('http://public.invalid/v1/models'),'proxy')
  assert.equal(await read('http://127.0.0.1:'+local.address().port+'/v1/models'),'local')
  assert.equal(hops,1)
})

test('a running worker honors proxy changes and never falls back on failed custom routes', {
  skip: !runtime && 'requires the bundled Pi SDK or npm ci in pi-runtime',
}, async t => {
  const http = await import(new URL('node_modules/@earendil-works/pi-coding-agent/dist/core/http-dispatcher.js', runtime))
  const { configurePiHttp } = await import(new URL('system-proxy.mjs', runtime))
  const dir = mkdtempSync(join(tmpdir(), 'piazza-proxy-'))
  const save = data => writeFileSync(join(dir, 'settings.json'), JSON.stringify(data))
  t.after(() => {
    const file = join(dir, 'settings.json')
    if (existsSync(file)) unlinkSync(file)
    rmdirSync(dir)
  })
  const hits = []
  async function tunnel(name) {
    const proxy = createServer()
    proxy.on('connect', (req, socket) => {
      hits.push([name, req.url])
      socket.write('HTTP/1.1 200 Connection Established\r\n\r\n')
      socket.once('data', () => socket.end('HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok'))
    })
    proxy.listen(0, '127.0.0.1')
    await once(proxy, 'listening')
    t.after(() => proxy.close())
    return 'http://127.0.0.1:' + proxy.address().port
  }
  const [one, two, manual] = await Promise.all(['one', 'two', 'manual'].map(tunnel))
  const env = ['HTTP_PROXY','HTTPS_PROXY','NO_PROXY','http_proxy','https_proxy','no_proxy'].map(k => [k, process.env[k]])
  t.after(() => { for (const [k, v] of env) if (v === undefined) delete process.env[k]; else process.env[k] = v })
  process.env.HTTP_PROXY = 'malformed-launcher-value'
  process.env.NO_PROXY = '*'
  const refresh = configurePiHttp(settings(), http, dir, { proxy: one })
  const send = async () => (await fetch('http://public.invalid/data', {signal: AbortSignal.timeout(2500)})).text()
  assert.equal(await send(), 'ok')
  refresh({proxy: two})
  assert.equal(await send(), 'ok')
  save({ httpProxy: manual })
  refresh({proxy: one})
  assert.equal(await send(), 'ok')
  save({ httpProxy: 'http://127.0.0.1:1' })
  refresh({proxy: one})
  await assert.rejects(send)
  save({ httpProxy: 'ftp://bad-proxy.invalid' })
  refresh({proxy: one})
  await assert.rejects(send)
  save({ httpProxy: '', proxy: manual })
  refresh({proxy: one})
  assert.equal(await send(), 'ok')
  assert.deepEqual(hits.map(([name]) => name), ['one', 'two', 'manual', 'one'])
  assert.ok(hits.every(([, host]) => host === 'public.invalid:80'))
  assert.equal(process.env.HTTP_PROXY, 'malformed-launcher-value')
})
