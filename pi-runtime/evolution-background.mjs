import { stat } from 'node:fs/promises'
import { join } from 'node:path'
import { Worker, isMainThread, parentPort, workerData } from 'node:worker_threads'

const INTERVAL = 15 * 60_000
const pending = new Map()

async function due(file) {
  try {
    const snapshot = await stat(file)
    return Date.now() - snapshot.mtimeMs >= INTERVAL
  } catch (error) {
    return error.code === 'ENOENT'
  }
}

// Reuse the CLI's bounded 30-day / 5,000-row scan. Parsing, sorting and the
// atomic write are all isolated from the chat event loop in a one-shot worker.
async function refresh({ dir, model, file }) {
  const { recentRows, saveJSON } = await import('./evolution-storage.mjs')
  const { summarizeCandidates } = await import('./evolution-candidates.mjs')
  const { recentLessons } = await import('./evolution-lessons.mjs')
  const { recentWorkflows } = await import('./evolution-workflow.mjs')
  const at = Date.now()
  const rows = recentRows(dir, at).filter(row => row.model === model)
  const candidates = summarizeCandidates(rows, at)
  // A CLI report or a worker in another process may have refreshed it meanwhile.
  if (!(await due(file))) return false
  saveJSON(file, { at, candidates, lessons: recentLessons(rows, at), workflows: recentWorkflows(rows, at) })
  return true
}

if (!isMainThread && workerData?.entry === import.meta.url) {
  parentPort.postMessage(await refresh(workerData))
}

async function start(dir, model, file) {
  if (!(await due(file))) return false
  return new Promise(resolve => {
    const worker = new Worker(new URL(import.meta.url), {
      workerData: { entry: import.meta.url, dir, model, file },
      execArgv: [],
    })
    worker.once('message', resolve)
    worker.once('error', () => resolve(false))
    worker.once('exit', () => resolve(false))
  })
}

/** Call after persisting validation or correction evidence. Never promote a candidate here. */
export function scheduleCandidates(dir, model) {
  if (typeof dir !== 'string' || !dir || typeof model !== 'string' || !/^[a-zA-Z0-9_-]{1,128}$/.test(model)) {
    return Promise.resolve(false)
  }
  const file = join(dir, 'candidates-' + model + '.json')
  if (!pending.has(file)) {
    const job = start(dir, model, file).catch(() => false).finally(() => pending.delete(file))
    pending.set(file, job)
  }
  return pending.get(file)
}
