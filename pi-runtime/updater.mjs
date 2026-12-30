// Proxy-aware GitHub Releases checker and streaming asset downloader.
// Speaks JSON / NDJSON over stdin/stdout so the native Rust UI receives real-time
// download progress and supports instant cancellation without extra TLS crates.
import { createWriteStream } from 'node:fs'
import { mkdir, rename, rm, stat } from 'node:fs/promises'
import { join } from 'node:path'
import { configurePiHttp, proxyPlan, takeSystemProxy } from './system-proxy.mjs'

export const DEFAULT_ENDPOINT =
  'https://api.github.com/repos/HoIolo/piazza/releases/latest'

const USER_AGENT = 'Piazza-Updater/1.0'

/** Parses `v0.5.0` or `0.5.0` into `[major, minor, patch]`; ignores pre-release suffix. */
export function parseSemver(raw) {
  if (typeof raw !== 'string') return null
  const cleaned = raw.trim().replace(/^v/i, '').split('-')[0].split('+')[0]
  const parts = cleaned.split('.')
  if (parts.length < 2 || parts.length > 3) return null
  const nums = parts.map((p) => (/^\d+$/.test(p) ? Number(p) : NaN))
  if (nums.some((n) => !Number.isFinite(n))) return null
  return [nums[0], nums[1], nums[2] ?? 0]
}

export function compareSemver(a, b) {
  const pa = parseSemver(a)
  const pb = parseSemver(b)
  if (!pa || !pb) return 0
  for (let i = 0; i < 3; i += 1) {
    if (pa[i] !== pb[i]) return pa[i] > pb[i] ? 1 : -1
  }
  return 0
}

/** Selects the best matching release asset for the current OS & architecture. */
export function selectAsset(assets, platform = process.platform, arch = process.arch) {
  if (!Array.isArray(assets)) return null
  const valid = assets.filter(
    (a) =>
      a &&
      typeof a.name === 'string' &&
      typeof a.browser_download_url === 'string' &&
      a.browser_download_url.length > 0,
  )
  const lower = (a) => a.name.toLowerCase()
  if (platform === 'win32') {
    const archHint = arch === 'arm64' ? 'arm64' : 'x64'
    return (
      valid.find((a) => lower(a).includes(archHint) && lower(a).includes('win') && lower(a).endsWith('.zip')) ||
      valid.find((a) => lower(a).includes('win') && lower(a).endsWith('.zip')) ||
      valid.find((a) => lower(a).endsWith('.zip') && !lower(a).includes('mac') && !lower(a).includes('darwin')) ||
      valid.find((a) => lower(a).endsWith('.exe')) ||
      null
    )
  }
  if (platform === 'darwin') {
    return (
      valid.find((a) => lower(a).includes('universal') && lower(a).endsWith('.dmg')) ||
      valid.find((a) => lower(a).endsWith('.dmg')) ||
      valid.find((a) => (lower(a).includes('mac') || lower(a).includes('darwin')) && lower(a).endsWith('.zip')) ||
      null
    )
  }
  return null
}

async function setupProxy(proxyAddress) {
  const snapshot = takeSystemProxy()
  const plan = proxyPlan(proxyAddress || '', snapshot)
  if (plan.invalid) return
  try {
    const sdk = import.meta.resolve('@earendil-works/pi-coding-agent')
    const http = await import(new URL('./core/http-dispatcher.js', sdk))
    const settings = {
      getGlobalSettings: () => ({ httpProxy: proxyAddress || '' }),
      getHttpIdleTimeoutMs: () => 30_000,
    }
    configurePiHttp(settings, http, undefined, snapshot)
  } catch {
    // Allow standalone unit tests outside the staged SDK to use native fetch directly.
  }
}

function friendlyFetchError(error) {
  const code = error?.cause?.code || error?.code
  if (error?.name === 'TimeoutError' || code === 'UND_ERR_CONNECT_TIMEOUT') {
    return '连接更新服务器超时，请检查网络或代理设置'
  }
  if (code === 'ECONNREFUSED') {
    return '连接被拒绝，请确认代理服务已启动'
  }
  if (code === 'ENOTFOUND' || code === 'EAI_AGAIN') {
    return '无法解析更新服务器域名，请检查网络连接'
  }
  return error?.message ? `网络请求失败：${error.message}` : '无法连接更新服务器'
}

export async function checkUpdate({
  currentVersion,
  proxyAddress = '',
  endpoint = process.env.PIAZZA_UPDATE_ENDPOINT || DEFAULT_ENDPOINT,
  platform = process.platform,
  arch = process.arch,
}) {
  await setupProxy(proxyAddress)
  let response
  try {
    response = await fetch(endpoint, {
      headers: {
        Accept: 'application/vnd.github+json',
        'User-Agent': USER_AGENT,
      },
      redirect: 'follow',
      signal: AbortSignal.timeout(15_000),
    })
  } catch (error) {
    throw new Error(friendlyFetchError(error))
  }
  if (response.status === 404) {
    return { hasUpdate: false, currentVersion }
  }
  if (response.status === 403) {
    throw new Error('GitHub API 访问受限（可能触发频率限制），请稍后再试')
  }
  if (!response.ok) {
    throw new Error(`检查更新失败（HTTP ${response.status}）`)
  }
  const release = await response.json()
  if (!release || release.draft || release.prerelease) {
    return { hasUpdate: false, currentVersion }
  }
  const tag = String(release.tag_name || '').trim()
  const version = tag.replace(/^v/i, '')
  const hasUpdate = Boolean(version) && compareSemver(version, currentVersion) > 0
  const asset = selectAsset(release.assets, platform, arch)
  return {
    hasUpdate,
    currentVersion,
    version,
    tag,
    title: String(release.name || `Piazza ${tag}`).trim(),
    notes: String(release.body || '').trim(),
    publishedAt: String(release.published_at || ''),
    htmlUrl: String(release.html_url || 'https://github.com/HoIolo/piazza/releases'),
    assetName: asset ? asset.name : null,
    assetUrl: asset ? asset.browser_download_url : null,
    assetSize: asset && Number.isFinite(asset.size) ? Number(asset.size) : 0,
  }
}

export async function downloadAsset({
  url,
  destDir,
  fileName,
  proxyAddress = '',
  onProgress = () => {},
}) {
  if (!url || !destDir || !fileName) {
    throw new Error('缺少下载参数')
  }
  await setupProxy(proxyAddress)
  await mkdir(destDir, { recursive: true })
  const safeName = fileName.replace(/[\\/:*?"<>|]/g, '_')
  const partPath = join(destDir, `${safeName}.part`)
  const finalPath = join(destDir, safeName)
  await rm(partPath, { force: true }).catch(() => {})

  let response
  try {
    response = await fetch(url, {
      headers: { 'User-Agent': USER_AGENT },
      redirect: 'follow',
      signal: AbortSignal.timeout(10 * 60_000),
    })
  } catch (error) {
    throw new Error(friendlyFetchError(error))
  }
  if (!response.ok || !response.body) {
    throw new Error(`下载安装包失败（HTTP ${response.status}）`)
  }
  const total = Number(response.headers.get('content-length') || 0)
  const writer = createWriteStream(partPath)
  const reader = response.body.getReader()
  let downloaded = 0
  let lastEmit = 0
  const started = performance.now()

  try {
    for (;;) {
      const { done, value } = await reader.read()
      if (done) break
      downloaded += value.byteLength
      if (!writer.write(value)) {
        await new Promise((resolve, reject) => {
          writer.once('drain', resolve)
          writer.once('error', reject)
        })
      }
      const now = performance.now()
      if (now - lastEmit >= 100) {
        const secs = Math.max((now - started) / 1000, 0.05)
        onProgress({
          downloaded,
          total,
          bytesPerSec: Math.round(downloaded / secs),
        })
        lastEmit = now
      }
    }
    await new Promise((resolve, reject) => {
      writer.end((err) => (err ? reject(err) : resolve()))
    })
  } catch (error) {
    writer.destroy()
    await rm(partPath, { force: true }).catch(() => {})
    throw new Error(friendlyFetchError(error))
  }

  const info = await stat(partPath)
  if (total > 0 && info.size < total) {
    await rm(partPath, { force: true }).catch(() => {})
    throw new Error('安装包下载不完整，请重试')
  }
  await rm(finalPath, { force: true }).catch(() => {})
  await rename(partPath, finalPath)
  const secs = Math.max((performance.now() - started) / 1000, 0.05)
  onProgress({
    downloaded: info.size,
    total: total || info.size,
    bytesPerSec: Math.round(info.size / secs),
  })
  return { path: finalPath, size: info.size }
}

function emitLine(obj) {
  process.stdout.write(`${JSON.stringify(obj)}\n`)
}

async function main() {
  process.stdin.setEncoding('utf8')
  let input = ''
  for await (const chunk of process.stdin) input += chunk
  const req = JSON.parse(input)
  if (req.action === 'check') {
    const result = await checkUpdate(req)
    emitLine({ type: 'result', ...result })
  } else if (req.action === 'download') {
    const done = await downloadAsset({
      ...req,
      onProgress: (p) => emitLine({ type: 'progress', ...p }),
    })
    emitLine({ type: 'done', ...done })
  } else {
    throw new Error(`未知操作：${req.action}`)
  }
}

const isCli =
  process.argv[1] &&
  import.meta.url.endsWith(process.argv[1].replace(/\\/g, '/').split('/').pop())

if (isCli) {
  main().catch((error) => {
    emitLine({ type: 'error', message: error?.message || '更新操作失败' })
    process.exitCode = 1
  })
}
