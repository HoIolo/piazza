import { randomUUID } from 'node:crypto'
import { appendFile, mkdir, readdir, stat, unlink } from 'node:fs/promises'
import { existsSync, mkdirSync, readFileSync, readdirSync, renameSync, statSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { normalizeCwd } from './memory-store.mjs'
import { recallKey } from './evolution-eval.mjs'

const DAY = 86_400_000
const MAX_BYTES = 2 * 1024 * 1024
const LOG = /^\d{4}-\d{2}-\d{2}\.jsonl$/
const pruned = new Map()

export function projectDir(root, cwd) {
  if (!cwd?.trim()) throw new Error('缺少项目路径')
  return join(root, '.evolution', recallKey(normalizeCwd(cwd)))
}

export function readJSON(file, fallback = null) {
  try {
    const info = statSync(file, { throwIfNoEntry: false })
    if (!info || info.size > MAX_BYTES) return fallback
    return JSON.parse(readFileSync(file, 'utf8'))
  } catch {
    return fallback
  }
}

// Used by the offline CLI and candidate worker. Never update the live memory files.
export function saveJSON(file, value) {
  const json = JSON.stringify(value, null, 2)
  if (Buffer.byteLength(json) > MAX_BYTES) throw new Error('报告超过上限')
  mkdirSync(join(file, '..'), { recursive: true, mode: 0o700 })
  const tmp = file + '.' + randomUUID() + '.tmp'
  writeFileSync(tmp, json + '\n', { mode: 0o600, flag: 'wx' })
  renameSync(tmp, file)
}

async function prune(dir, day, now) {
  if (pruned.get(dir) === day) return
  pruned.set(dir, day)
  for (const name of await readdir(dir)) {
    if (LOG.test(name) && Date.parse(name.slice(0, 10)) < now - 30 * DAY) {
      await unlink(join(dir, name)).catch(() => {})
    }
  }
}

// Concurrent workers append one bounded, redacted line. No per-turn index rewrites.
export async function appendObservation(dir, row) {
  const day = new Date(row.at).toISOString().slice(0, 10)
  const file = join(dir, day + '.jsonl')
  const line = JSON.stringify(row) + '\n'
  const bytes = Buffer.byteLength(line)
  if (bytes > 8192) return
  await mkdir(dir, { recursive: true, mode: 0o700 })
  const size = await stat(file).then(s => s.size, () => 0)
  if (size + bytes <= MAX_BYTES) await appendFile(file, line, { mode: 0o600 })
  await prune(dir, day, row.at)
}

function parseRow(line, now) {
  if (!line || line.length > 8192) return
  try {
    const row = JSON.parse(line)
    if (row?.v === 1 && row.at <= now && row.at >= now - 30 * DAY && Array.isArray(row.evidence)) return row
  } catch { /* interrupted append */ }
}

function readDay(file, rows, now) {
  try {
    if (statSync(file).size > MAX_BYTES + 8192) return
    const lines = readFileSync(file, 'utf8').split('\n').reverse()
    for (const line of lines) {
      const row = parseRow(line, now)
      if (row) rows.push(row)
      if (rows.length >= 5000) break
    }
  } catch { /* concurrent retention */ }
}

// Only the offline CLI and candidate worker scan history, never the chat event loop.
export function recentRows(dir, now = Date.now()) {
  if (!existsSync(dir)) return []
  const rows = []
  const names = readdirSync(dir).filter(name => LOG.test(name)).sort().reverse()
  for (const name of names.slice(0, 31)) {
    if (Date.parse(name.slice(0, 10)) < now - 31 * DAY) break
    readDay(join(dir, name), rows, now)
    if (rows.length >= 5000) break
  }
  return rows.sort((a, b) => a.at - b.at)
}
