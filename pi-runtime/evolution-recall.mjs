import { VALID_CATEGORIES } from './memory-store.mjs'
import { indexLong, renderMatch, unsafe } from './evolution-chunks.mjs'
import { buildIndex, matchQuery } from './evolution-terms.mjs'

const BUDGET = { core: 200, experience: 300, gotcha: 200 }
const DAY = 86_400_000
const CORE_TAG = /^(core|核心)$/i
const LANGUAGE = /(?:回复|回答|沟通|答复|表达).{0,5}(?:中文|英文)|(?:中文|英文).{0,5}(?:回复|回答|沟通|答复|表达)|(?:reply|respond|answer) in (?:english|chinese)/i

function canonical(text) {
  return text.normalize('NFKC').toLowerCase().replace(/[^\p{L}\p{N}]/gu, '')
}

function fresh(category, time, now) {
  const age = now - time
  const ttl = category === 'preference' ? 365 : 180
  return age >= -5 * 60_000 && age <= ttl * DAY
}

function valid(entry) {
  if (!entry || !VALID_CATEGORIES.includes(entry.category)) return false
  if (entry.scope !== 'project' && entry.scope !== 'global') return false
  if (entry.status !== undefined && entry.status !== 'verified') return false
  return validFields(entry)
}

function validFields(entry) {
  if (typeof entry.id !== 'string' || !entry.id || entry.id.length > 128) return false
  if (typeof entry.updatedAt !== 'string') return false
  if (typeof entry.title !== 'string' || !entry.title || entry.title.length > 180) return false
  return typeof entry.content === 'string'
}

function isCore(scope, category, tags, label, body) {
  if (scope !== 'global' || category !== 'preference') return false
  if (tags.some(t => CORE_TAG.test(t))) return true
  // Conditional preferences should be retrieved with their topic, never promoted globally.
  if (/(?:如果|只有|仅|若|涉及|任务|项目|\b(?:if|only|when|project)\b)/i.test(label + ' ' + body)) return false
  return LANGUAGE.test(body)
}

function normalizeEntry(entry) {
  if (!valid(entry)) return null
  const { title, content } = entry
  const time = Date.parse(entry.updatedAt)
  if (!Number.isFinite(time) || !content) return null
  const tags = Array.isArray(entry.tags) ? entry.tags.slice(0, 12).filter(t => typeof t === 'string' && t.length <= 100) : []
  const body = content.replace(/\s+/g, ' ').trim()
  const label = title.replace(/\s+/g, ' ').trim()
  if (!body || !label) return null
  return { time, tags, body, label }
}

function buildItem(entry, candidate, normalized) {
  const { time, tags, body, label } = normalized
  const { id, scope, category } = entry
  const core = isCore(scope, category, tags, label, body)
  const bucket = core ? 'core' : category === 'gotcha' ? 'gotcha' : 'experience'
  const line = `【${label}】${body}`
  const keywords = tags.join(' ')
  return {
    id, scope, category, line, title: label, bucket, time, candidate, body, keywords,
    domainOnly: candidate && Boolean(entry.domain),
    subject: core && LANGUAGE.test(line) ? 'language' : canonical(label),
    summary: typeof entry.summary === 'string' ? entry.summary.slice(0, 512) : '',
  }
}

function qualify(entry, candidate, long) {
  if (candidate && (entry?.scope !== 'project' || entry.status !== 'verified')) return null
  const normalized = normalizeEntry(entry)
  if (!normalized) return null
  const item = buildItem(entry, candidate, normalized)
  const cap = BUDGET[item.bucket]
  if (entry.content.length <= 300 && Buffer.byteLength(item.line) <= cap) return item
  return long ? indexLong(entry, item, cap) : null
}

function priority(a, b) {
  return Number(a.candidate) - Number(b.candidate) ||
    Number(b.scope === 'project') - Number(a.scope === 'project') ||
    b.time - a.time || a.id.localeCompare(b.id)
}

function order(a, b) {
  return b.score - a.score || priority(a, b)
}

function available(previous) {
  const remaining = { ...BUDGET }
  for (const item of previous) remaining[item.bucket] -= item.cost
  return remaining
}

function pack(ranked, limit, previous = []) {
  const remaining = available(previous)
  const selected = []
  const bodies = new Set()
  const ids = new Set(previous.map(item => item.id))
  let text = ''
  for (const item of ranked) {
    if (selected.length >= limit) break
    const { id, scope, category, line, bucket, body, keywords, summary } = item
    const content = canonical(body)
    if (!content || bodies.has(content) || ids.has(id)) continue
    const addition = text ? '\n' + line : line
    const cost = Buffer.byteLength(addition)
    if (cost > remaining[bucket]) continue
    if (unsafe([id, line, keywords, summary].join(' '))) continue
    text += addition
    remaining[bucket] -= cost
    selected.push({ id, scope, category, cost, bucket })
    bodies.add(content)
    ids.add(id)
  }
  return { text, selected, cost: Buffer.byteLength(text) }
}

const INDEX = Symbol('recall')
export function prepareRecall(memories, candidate = false, { long = true } = {}) {
  const items = []
  for (const entry of Array.isArray(memories) ? memories : []) {
    const item = qualify(entry, candidate, long && !candidate)
    if (item?.subject) items.push(item)
  }
  return { [INDEX]: buildIndex(items) }
}

function gather(subjects, index, query, now) {
  for (const [item, match] of matchQuery(query, index)) {
    const { anchor, detail } = match
    if (!anchor && detail < 2) continue
    if (!fresh(item.category, item.time, now)) continue
    const current = subjects.get(item.subject)
    if (current && priority(item, current) >= 0) continue
    subjects.set(item.subject, { ...renderMatch(item, match), score: anchor + Math.min(3, detail) })
  }
}

function boundedLimit(limit) {
  return Number.isFinite(limit) ? Math.max(0, Math.min(3, Math.floor(limit))) : 0
}

/** Only pass the current project's records and candidates approved for this evaluation. */
export function selectRecall({ query, memories = [], candidates = [], now = Date.now(), limit = 3, previous }) {
  const count = boundedLimit(limit)
  if (!count) return pack([], 0)
  const subjects = new Map()
  gather(subjects, memories?.[INDEX] ?? prepareRecall(memories)[INDEX], query, now)
  if (candidates?.length) gather(subjects, prepareRecall(candidates, true)[INDEX], query, now)
  return pack([...subjects.values()].sort(order), count, previous)
}
