import { createRequire } from 'node:module'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { BlockList, isIP } from 'node:net'

function proxyUrl(value, custom = false) {
  if (!value || typeof value !== 'string' || /[\s\\]/.test(value)) return
  try {
    const url = new URL(value.includes('://') ? value : 'http://' + value)
    if (!['http:', 'https:', 'socks5:'].includes(url.protocol) || !url.hostname ||
        (!custom && (url.username || url.password)) || url.port === '0' ||
        (url.protocol === 'socks5:' && !url.port) ||
        url.search || url.hash || (url.pathname && url.pathname !== '/')) return
    return url.href.replace(/\/$/, '')
  } catch { return }
}

function loopback(hostname) {
  return hostname === 'localhost' || hostname === '[::1]' || /^127\.\d+\.\d+\.\d+$/.test(hostname)
}

// Platform snapshots contain one common address or separate HTTP and HTTPS
// assignments, plus the platform's bypass rules (e.g. 192.168.* and <local>).
export function windowsProxy(raw) {
  let config
  try { config = typeof raw === 'string' ? JSON.parse(raw) : raw } catch { return }
  if (typeof config?.proxy !== 'string') return
  const values = {}
  for (const entry of config.proxy.trim().split(/[;\s]+/)) {
    const [first, value] = entry.split('=')
    const key = value === undefined ? 'all' : first.toLowerCase()
    if (['all', 'http', 'https'].includes(key)) values[key] = proxyUrl(value ?? first)
  }
  const http = values.http ?? values.all
  const https = values.https ?? values.all
  if (!http && !https) return
  const rules = String(config.bypass ?? '').toLowerCase().split(/[;\s]+/).filter(Boolean)
  const local = rules.includes('<local>')
  const blocks = new BlockList()
  for (const rule of rules.filter(s => s.includes('/'))) {
    const [host, bits] = rule.split('/')
    const family = isIP(host)
    if (!family || !/^\d+$/.test(bits) || Number(bits) > (family === 6 ? 128 : 32)) continue
    blocks.addSubnet(host, Number(bits), family === 6 ? 'ipv6' : 'ipv4')
  }
  const patterns = rules.filter(s => s !== '<local>' && !s.includes('/')).map(s =>
    new RegExp('^' + s.split('*').map(p => p.replace(/[.*+?^$()|[\]{}\\]/g, '\\$&')).join('.*') + '$'))
  function bypass(origin) {
    const { protocol, hostname, port } = new URL(origin)
    if (!(protocol === 'https:' ? https : http)) return true
    if (loopback(hostname)) return true
    if (local && !hostname.includes('.') && !hostname.includes(':')) return true
    const ip = hostname.replace(/^\[|\]$/g, '')
    if (isIP(ip) && blocks.check(ip, ip.includes(':') ? 'ipv6' : 'ipv4')) return true
    const address = hostname + ':' + (port || (protocol === 'https:' ? '443' : '80'))
    return patterns.some(rule => rule.test(hostname) || rule.test(address))
  }
  return { http, https, bypass }
}

function manual(settings) {
  const value = settings?.httpProxy ?? settings?.proxy
  return typeof value === 'string' ? value.trim() : ''
}

// A saved app preference takes precedence over a launcher or terminal's
// environment. EnvHttpProxyAgent still handles NO_PROXY in environment mode.
export function proxyPlan(custom, snapshot, env = process.env) {
  if (custom) {
    const address = proxyUrl(custom, true)
    return { source: 'custom', http: address, https: address, invalid: !address }
  }
  const system = windowsProxy(snapshot)
  if (system) return { source: 'system', ...system }
  const http = env.http_proxy || env.HTTP_PROXY
  const https = env.https_proxy || env.HTTPS_PROXY || http
  return { source: https ? 'environment' : 'direct', http, https }
}

export function takeSystemProxy() {
  const value = process.env.PIAZZA_SYSTEM_PROXY ?? process.env.PIAZZA_WINDOWS_PROXY
  delete process.env.PIAZZA_SYSTEM_PROXY
  delete process.env.PIAZZA_WINDOWS_PROXY
  try { return JSON.parse(value) } catch { return null }
}

// The SDK eagerly parses launcher proxy variables even when the app has a
// higher-priority route. Build its direct client synchronously, then restore
// the exact environment before starting any extensions or tasks.
function installDirect(http, timeout) {
  const keys = Object.keys(process.env).filter(key => /^https?_proxy$/i.test(key))
  const saved = keys.map(key => [key, process.env[key]])
  try {
    for (const key of keys) delete process.env[key]
    http.configureHttpDispatcher(timeout)
  } finally {
    for (const [key, value] of saved) process.env[key] = value
  }
}

// Keep a single installed dispatcher so SDK clients holding a reference also
// see changes. Drain the old tunnels without interrupting in-flight streams.
export function configurePiHttp(settings, http, agentDir, snapshot = takeSystemProxy()) {
  const undici = createRequire(import.meta.resolve('@earendil-works/pi-coding-agent'))('undici')
  const timeout = settings.getHttpIdleTimeoutMs() ?? http.DEFAULT_HTTP_IDLE_TIMEOUT_MS
  installDirect(http, timeout)
  const direct = undici.getGlobalDispatcher()
  const options = {
    allowH2: false, proxyTunnel: true, bodyTimeout: timeout, headersTimeout: timeout,
    connect: { autoSelectFamilyAttemptTimeout: 2_000 },
  }
  let inherited
  const tunnels = new Map()
  let custom = manual(settings.getGlobalSettings())
  let plan = proxyPlan(custom, snapshot)
  let previous = JSON.stringify([custom, snapshot])

  undici.setGlobalDispatcher(direct.compose(dispatch => (opts, handler) => {
    const url = new URL(opts.origin)
    if (loopback(url.hostname) || plan.bypass?.(url) || plan.source === 'direct') return dispatch(opts, handler)
    if (plan.invalid) throw new Error('自定义代理地址无效，请检查运行时与系统设置。')
    if (plan.source === 'environment') {
      inherited ??= new undici.EnvHttpProxyAgent(options)
      return inherited.dispatch(opts, handler)
    }
    const address = url.protocol === 'https:' ? plan.https : plan.http
    if (!tunnels.has(address)) {
      const proxy = new undici.ProxyAgent({ ...options, uri: address })
      tunnels.set(address, proxy)
    }
    return tunnels.get(address).dispatch(opts, handler)
  }))

  return function refresh(system) {
    if (agentDir) {
      // Only the user's global preferences may override the network route.
      // Ignore incomplete writes and never echo the proxy or credentials in RPC.
      try {
        const text = readFileSync(join(agentDir, 'settings.json'), 'utf8')
        custom = manual(JSON.parse(text.replace(/^\uFEFF/, '')))
      } catch (error) {
        if (error.code === 'ENOENT') custom = ''
      }
    }
    const key = JSON.stringify([custom, system])
    if (key === previous) return
    plan = proxyPlan(custom, system)
    previous = key
    for (const agent of tunnels.values()) void agent.close().catch(() => {})
    tunnels.clear()
  }
}
