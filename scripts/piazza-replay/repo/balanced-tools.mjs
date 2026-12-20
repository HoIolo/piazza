import { apply } from './tools.mjs'

const budget = 16_000
const isControl = a => ['edit', 'create', 'finish', 'check'].includes(a.op)
const clipped = reply => reply.length > budget && reply.endsWith('\n已截断')

// Execute writes atomically before any read. Keep their acknowledgement and
// the check result at the front, including when a huge diagnostic overflows.
async function control(files, actions, check, probes) {
  if (!actions.length) return { reply: '', done: false }
  let diagnosis
  const result = await apply(files, actions, async () => (diagnosis = String(await check())))
  if (result.reply.startsWith('本批未修改')) return { reply: result.reply.slice(0, budget) }
  if (result.reply.length <= budget - 256 * probes) {
    return { ...result, reply: result.reply.slice(0, -actions.length) }
  }
  const writes = actions.filter(a => ['edit', 'create'].includes(a.op))
  let reply = writes.length ? '已修改 ' + new Set(writes.map(a => a.path)).size + ' 个文件\n' : ''
  if (diagnosis !== undefined) {
    reply += diagnosis.length <= budget - 256 * probes - reply.length - 1
      ? diagnosis + '\n' : (diagnosis.match(/^新增类型错误 \d+/)?.[0] ?? '检查完成') + '（检查明细已截断）\n'
  }
  return { reply, done: result.done }
}

function beyondCap(heading, from, to) {
  return from !== undefined && to >= from + 250 && Number(heading.match(/(\d+) 行$/)[1]) >= from + 250
}

async function section(files, action, i) {
  // Reuse the legacy tool, including its per-operation secret filtering.
  const { reply } = await apply(files, [action])
  const rows = reply.slice(0, budget).split('\n')
  rows.pop() // discard the empty terminator or a partially transmitted line
  const read = action.op === 'read' && /^.+ 共 \d+ 行$/.test(rows[0])
  const kind = ['read', 'search', 'find'].includes(action.op) ? action.op : 'other'
  const heading = read ? rows.shift() : ''
  const header = '[' + (i + 1) + '] ' + kind + '\n' + (heading && heading.length < 160 ? heading + '\n' : '')
  const from = read ? action.from ?? 1 : undefined
  const capped = beyondCap(heading, from, action.to)
  return { reply, rows, header, from, more: clipped(reply) || capped, count: 0 }
}

function marker(part, n) {
  if (n === part.rows.length && !part.more) return ''
  if (part.from !== undefined) return '（已截断，下一行 ' + (part.from + n) + '）\n'
  return '（已截断，已显示 ' + n + ' 项）\n'
}

function grow(part, allowance) {
  const n = part.count
  if (n >= part.rows.length) return 0
  const extra = part.rows[n].length + 1
  const delta = extra + marker(part, n + 1).length - marker(part, n).length
  if (delta > allowance) return 0
  part.count++
  return delta
}

function distribute(parts, remaining) {
  const order = [...parts].sort((a, b) => a.reply.length - b.reply.length)
  // Reserve one labelled result and a continuation for every operation.
  for (const p of order) remaining -= p.header.length + marker(p, 0).length
  for (const [i, p] of order.entries()) {
    let share = Math.floor(remaining / (order.length - i))
    while (p.count < p.rows.length) {
      const before = p.count
      const delta = grow(p, share)
      if (p.count === before) break
      share -= delta
      remaining -= delta
    }
  }
  // Recycle spare capacity left by an oversized line in the last section.
  let advanced = true
  while (advanced) {
    advanced = false
    for (const p of order) {
      const before = p.count
      remaining -= grow(p, remaining)
      if (before !== p.count) advanced = true
    }
  }
  return parts.map(p => p.header + p.rows.slice(0, p.count).map(l => l + '\n').join('') + marker(p, p.count)).join('')
}

export async function balancedApply(files, actions, check) {
  if (!actions.length || actions.length > 12) return apply(files, [])
  const commands = actions.filter(isControl)
  const prefix = await control(files, commands, check, actions.length - commands.length)
  if (prefix.reply.startsWith('本批未修改')) return prefix
  const parts = await Promise.all(actions.map((a, i) => isControl(a) ? null : section(files, a, i)))
  const reply = prefix.reply + parts.map(p => p?.reply ?? '\n').join('')
  const probes = parts.filter(Boolean)
  if (reply.length <= budget && !probes.some(p => p.more)) return { reply, done: prefix.done }
  return { reply: prefix.reply + distribute(probes, budget - prefix.reply.length), done: prefix.done }
}
