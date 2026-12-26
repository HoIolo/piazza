import { readFile, open, rename, stat, unlink, writeFile } from 'node:fs/promises'
import { join } from 'node:path'
import { setTimeout as delay } from 'node:timers/promises'

// Pi's public feed is versioned. Let the same SDK used for inference negotiate
// that version and validate its cached entries. No custom host, key or provider
// name belongs in these requests, including when no accounts are configured.
const featured = ['openai-codex', 'openai', 'anthropic', 'google', 'deepseek', 'github-copilot']
const marker = 'piazza-model-catalog.json'
const retryAfter = 5 * 60_000

function formatTime(ms, time) {
  const d = new Date(ms)
  const two = n => String(n).padStart(2, '0')
  const date = [d.getFullYear(), two(d.getMonth() + 1), two(d.getDate())].join('-')
  return time ? date + ' ' + two(d.getHours()) + ':' + two(d.getMinutes()) : date
}

async function readStatus(path, generatedAt) {
  try {
    const saved = JSON.parse(await readFile(path, 'utf8'))
    if (saved.generatedAt === generatedAt && Number.isFinite(saved.attempt)) return saved
  } catch { /* First run, or a previous installation without metadata. */ }
  return { generatedAt, attempt: 0 }
}

function summary(state, offline = false) {
  return {
    bundled: formatTime(state.generatedAt, false),
    updated: state.checked ? formatTime(state.checked, true) : '',
    failed: state.failed ?? 0, offline,
    nextCheck: Math.max(1_000, (state.next ?? Date.now() + retryAfter) - Date.now()),
  }
}

// Isolate one provider's refresh from all others. Only commit a successful
// response. Transient errors must not replace a usable cache or advance its age.
export async function updateProvider(provider, store, generatedAt, signal) {
  const stored = await store.read(provider.id, { signal })
  let next
  await provider.refreshModels({
    stored, allowNetwork: true, force: true, signal,
    async publish({ persist, update }) {
      signal.throwIfAborted()
      if (persist) next = persist
      update?.()
      return true
    },
  })
  signal.throwIfAborted()
  if (!next?.lastModified) return false // no public feed for this provider
  if (next.lastModified > generatedAt && next.models?.length &&
      next.lastModified >= (stored?.lastModified ?? 0)) {
    await store.write(provider.id, next, { signal })
  }
  return true
}

async function updateAll(agentDir, state, files, signal) {
  const sdk = import.meta.resolve('@earendil-works/pi-coding-agent')
  const [{ withRemoteCatalog, REMOTE_CATALOG_REFRESH_INTERVAL_MS }, { FileModelsStore }] = await Promise.all([
    import(new URL('./core/remote-catalog-provider.js', sdk)),
    import(new URL('./core/models-store.js', sdk)),
  ])
  const store = new FileModelsStore(join(agentDir, 'models-store.json'))
  // These two are private/dynamic. Never replace a personalized OpenRouter
  // catalog with public metadata, or try to discover arbitrary extensions.
  const names = Object.keys(files).filter(f => f.endsWith('.json')).map(f => f.slice(0, -5))
  const queue = [...new Set([...featured.filter(id => names.includes(id)), ...names])]
    .filter(id => id !== 'radius' && id !== 'openrouter')
  let succeeded = 0, failed = 0
  async function work() {
    while (queue.length && !signal.aborted) {
      const id = queue.shift()
      try {
        const provider = withRemoteCatalog({ id, getModels: () => [] }, undefined, state.generatedAt)
        if (await updateProvider(provider, store, state.generatedAt, signal)) succeeded++
      } catch { failed++ }
    }
  }
  await Promise.all(Array.from({ length: 4 }, work))
  const attempt = Date.now()
  failed += queue.length
  if (!succeeded) failed = Math.max(1, failed)
  return {
    ...state, attempt, failed,
    next: attempt + (failed ? retryAfter : REMOTE_CATALOG_REFRESH_INTERVAL_MS),
    checked: succeeded ? attempt : state.checked,
  }
}

// The chat and settings workers share the SDK store. Use a short-lived lease
// so opening settings during startup never fans out a second set of requests.
export async function syncCatalog(agentDir, force = false) {
  const manifest = new URL('./data/.manifest.json', import.meta.resolve('@earendil-works/pi-ai/providers/all'))
  const { generatedAt: iso, files } = JSON.parse(await readFile(manifest, 'utf8'))
  const generatedAt = Date.parse(iso)
  if (!Number.isFinite(generatedAt)) throw new Error('内置目录版本无效')
  const path = join(agentDir, marker)
  const lock = path + '.lock'
  const start = Date.now()
  let state = await readStatus(path, generatedAt)
  if (process.env.PI_OFFLINE !== undefined) return summary(state, true)
  const fresh = () => !force && state.attempt > 0 && Date.now() >= state.attempt &&
    Date.now() < state.next
  if (fresh()) return summary(state)
  let lease
  while (!lease) {
    try {
      lease = await open(lock, 'wx')
    } catch (error) {
      if (error.code !== 'EEXIST') throw error
      const info = await stat(lock).catch(() => null)
      if (info && Date.now() - info.mtimeMs > 60_000) {
        await unlink(lock).catch(() => {})
      }
      if (Date.now() - start > 24_000) throw new Error('目录同步超时')
      await delay(200)
    }
  }
  const tmp = path + '.' + process.pid + '.tmp'
  try {
    state = await readStatus(path, generatedAt)
    if (fresh() || state.attempt >= start) return { ...summary(state), refreshed: state.checked >= start }
    state = await updateAll(agentDir, state, files, AbortSignal.timeout(20_000))
    await writeFile(tmp, JSON.stringify(state), { mode: 0o600 })
    await rename(tmp, path)
    return { ...summary(state), refreshed: state.checked === state.attempt }
  } finally {
    await lease.close()
    await unlink(lock).catch(() => {})
    await unlink(tmp).catch(() => {})
  }
}
