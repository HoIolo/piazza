// Keep general requests and platform names from matching every task in a project.
const STOP = new Set((
  'the an and are for to of in on with this that from you your my our is can use how what do it me ' +
  'fix fixing check help please need work new change update code files file project task tool run ' +
  'test issue error problem windows macos linux build app system english chinese ' +
  '一下 一个 这个 这些 怎样 怎么 这里 那个 我的 你的 我们 你们 现在 目前 之前 还是 已经 ' +
  '需要 可以 使用 处理 修复 解决 实现 更新 修改 优化 安装 设置 运行 测试 构建 问题 报错 ' +
  '错误 代码 文件 项目 功能 任务 工具 默认 系统 帮我 给我 帮忙 看看 检查 排查 进行 是否 ' +
  '为什么 有什么 怎么样 能不能 支持 增加 添加 以及 相关 没有 感觉 有点 中文 英文 回复 回答'
).split(' '))
const GENERIC = new RegExp([...STOP].filter(w => /^[\u4e00-\u9fff]/.test(w)).join('|'), 'g')
const CORE = Symbol('always')

// Split code identifiers on separators. Count only whole Latin words (sql != sqlite).
function normalized(text) {
  return text.normalize('NFKC').toLowerCase()
}

function words(text) {
  return text.match(/[a-z][a-z0-9]*/g) ?? []
}

function terms(text, span = false) {
  const input = normalized(text)
  const keys = new Set(words(input).filter(w => w.length > 1 && !STOP.has(w)).slice(0, span ? 64 : 24))
  const max = keys.size + (span ? 128 : 36)
  for (const run of input.replace(GENERIC, ' ').match(/[\u4e00-\u9fff]{2,}/g) ?? []) {
    for (let i = 1; i < run.length && keys.size < max; ++i) {
      keys.add(run.slice(i - 1, i + 1))
    }
  }
  return keys
}

function add(index, key, item, weight, max) {
  const list = index.get(key)
  if (list === null) return
  if (list === undefined) {
    index.set(key, [{ item, weight }])
  } else if (list.length >= max) {
    // Overly frequent terms provide little evidence and create expensive lookups.
    index.set(key, null)
  } else {
    list.push({ item, weight })
  }
}

// A source occupies at most one posting per key, even if many passages match.
// Track which passage contains each term so distant words cannot combine to
// satisfy the two-term threshold artificially.
function passageTerms(chunks) {
  const weights = new Map()
  for (const part of chunks) {
    for (const key of terms(part.text, true)) {
      const refs = weights.get(key) ?? []
      refs.push(part)
      weights.set(key, refs)
    }
  }
  return weights
}

function weighted(item) {
  const weights = item.chunks ? passageTerms(item.chunks) : new Map()
  // Generated workflows only match curated topic tags.
  if (!item.domainOnly && !item.chunks) for (const key of terms(item.body)) weights.set(key, 1)
  for (const key of terms(item.keywords)) weights.set(key, 3)
  if (!item.domainOnly) for (const key of terms(item.title)) weights.set(key, 4)
  return weights
}

/** Build once when the memory snapshot changes, not at every user turn. */
export function buildIndex(items) {
  const index = new Map()
  const max = Math.min(128, Math.max(32, Math.ceil(items.length / 5)))
  for (const item of items) {
    if (item.bucket === 'core' && !item.chunks) {
      add(index, CORE, item, Infinity, 32)
      continue
    }
    for (const [key, weight] of weighted(item)) add(index, key, item, weight, max)
  }
  return index
}

function update(score, weight) {
  if (weight === 1) score.detail++
  else if (Array.isArray(weight)) {
    score.counts ??= new Map()
    for (const part of weight) {
      const count = (score.counts.get(part) ?? 0) + 1
      score.counts.set(part, count)
      if (count <= score.detail) continue
      score.detail = count
      score.part = part
    }
  } else score.anchor += weight
}

/** Require an anchor in the title/tags or a more specific phrase in the body. */
export function matchQuery(query, index) {
  const keys = terms(typeof query === 'string' ? query.slice(0, 2048) : '')
  keys.add(CORE)
  const matches = new Map()
  for (const key of keys) {
    for (const { item, weight } of index.get(key) ?? []) {
      let score = matches.get(item)
      if (!score) {
        score = { anchor: 0, detail: 0 }
        matches.set(item, score)
      }
      update(score, weight)
    }
  }
  return matches
}
