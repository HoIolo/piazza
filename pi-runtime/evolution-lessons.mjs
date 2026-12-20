import { recallKey } from './evolution-eval.mjs'
import { unsafe } from './evolution-chunks.mjs'
import { relevanceFor } from './evolution-relevance.mjs'
import { reviewFor } from './evolution-relevance-review.mjs'

const generic = new Set((
  '问题 修复 检查 导致 处理 软件 功能 项目 编码 需要 发生 解决 代码 实现 修正 ' +
  '状态 展示 显示 数据 界面 边界 场景 情况 结果 失败 成功 保留 改动 运行 触发 页面 使用 调用 切换 重复 ' +
  '用户 返回 文件 读取 输入 输出 说明 内容 打开 完成 变化 过程 移除 更新 错误 处理 前端 组件 依赖'
).split(' '))
function terms(value) {
  const text = value.normalize('NFKC').toLowerCase()
  const out = new Set(text.match(/[a-z][a-z0-9_]{2,}/g) ?? [])
  for (const run of text.match(/\p{Script=Han}{2,}/gu) ?? []) {
    for (let i = 1; i < run.length; i++) {
      const term = run.slice(i - 1, i + 1)
      if (!generic.has(term)) out.add(term)
    }
  }
  return out
}

function common(keys, text) {
  let score = 0
  for (const term of terms(text)) if (keys.has(term)) score++
  return score
}

export function renderLesson(item) {
  const parts = ['故障', '根因', '修复', '无效尝试', '验证']
  const fields = [item.problem, item.cause, item.fix, item.avoid, item.verification]
  if (!fields.every(f => typeof f === 'string' && f.length <= 120)) return ''
  if (!item.problem || !item.cause || !item.fix || !item.verification) return ''
  if (unsafe(fields.join(' '))) return ''
  const text = fields.map((f, i) => f && parts[i] + '：' + f).filter(Boolean).join('\n')
  return Buffer.byteLength(text) <= 700 ? text : ''
}

function relevance(keys, item) {
  const topic = common(keys, item.tags.join(' '))
  const symptom = common(keys, item.problem)
  const detail = common(keys, item.cause + ' ' + item.fix)
  if (topic + symptom < 2 || !detail) return 0
  return 3 * topic + 2 * symptom + Math.min(detail, 4)
}

// Preserve the scoring used by the frozen function-level experiment.
export function pickLessonV2(lessons, query) {
  const keys = terms(query.slice(0, 2048))
  let best = null
  for (const item of lessons) {
    if (!Array.isArray(item?.tags)) continue
    const text = renderLesson(item)
    if (!text) continue
    const score = relevance(keys, item)
    if (score < 7 || score <= (best?.score ?? 0)) continue
    best = { item, text, score, id: recallKey(text) }
  }
  return best
}

// Shared by daily shadow telemetry and the repository-level experiment.
export function pickLesson(lessons, query) {
  const request = query.slice(0, 2048)
  const assess = relevanceFor(request)
  const review = reviewFor(request)
  const keys = terms(request)
  let best = null
  let hint = null
  for (const item of lessons) {
    if (!Array.isArray(item?.tags)) continue
    const text = renderLesson(item)
    if (!text) continue
    const hit = assess(item, relevance(keys, item))
    if (!hit && !hint) hint = reviewHint(item, review)
    if (!improves(hit, best)) continue
    best = { item, text, ...hit, kind: 'strict', id: recallKey(text) }
  }
  return best ?? hint
}

function improves(hit, best) {
  return hit && hit.score >= 7 && hit.score > (best?.score ?? 0)
}

function reviewHint(item, review) {
  const hit = review?.(item)
  if (!hit || unsafe(hit.text) || Buffer.byteLength(hit.text) > 700) return null
  return { item, ...hit, id: recallKey(hit.text) }
}

function usable(row, now) {
  return row.mode === 'shadow' && row.outcome === 'verified' && row.lesson &&
    row.at >= now - 14 * 86400000 && row.at <= now
}

export function recentLessons(rows, now = Date.now()) {
  const seen = new Set(), list = [], next = new Map()
  for (let i = rows.length - 1; i >= 0 && list.length < 48; i--) {
    const row = rows[i]
    const newer = next.get(row.session)
    next.set(row.session, row)
    if (newer?.correction && newer.at - row.at < 86400000) continue
    if (!usable(row, now)) continue
    const text = renderLesson(row.lesson)
    if (!text || seen.has(text)) continue
    seen.add(text)
    list.push({ ...row.lesson, source: row.id, session: row.session, at: row.at })
  }
  return list
}
