import { listScopeMemories, readProjectHandoff } from './memory-store.mjs'

const GLOBAL_INLINE_BUDGET = 2_400
const PROJECT_INLINE_BUDGET = 3_600
const INDEX_OVERFLOW_BUDGET = 2_400
const MAX_HANDOFF_CHARS = 2_000

const CATEGORY_PRIORITY = {
  preference: 5,
  workflow: 4,
  gotcha: 4,
  decision: 3,
  reference: 2,
  general: 1,
}

export const MEMORY_GUIDANCE = [
  '## 长期记忆与历史检索准则',
  '- 上方高优先级记忆已以会话级冻结快照内联全文，开局即生效；若下方存在「其余索引」，按需调用 `memory_read(scope, id)` 或 `memory_search(query)` 取回。',
  '- 若需要回查过往对话里排查过的细节、报错或讨论背景，可调用 `session_search(query)` 检索本项目本地历史会话（平时 0 消耗，按需触发）。',
  '- **何时必须立刻调用 `memory_write`**：',
  '  1. 用户明确说出「记住…」「以后都…」「不要再…」等指令时，**本轮直接调用 `memory_write` 落盘**，切勿只口头答应；',
  '  2. 用户纠正你的错误做法时，沉淀为 `gotcha` 或 `preference`（写清规则与原因）；',
  '  3. 发现非显而易见的项目构建/测试/打包命令、环境坑位或稳定架构决策时，记入 `project` 作用域。',
  '- **严禁写入**：API Key / Token / 密码等敏感凭证、看一眼代码或 `git log` 就能确认的常规事实、单次任务临时状态。',
  '- **去重与维护**：更新同一主题时复用原 `id` 覆盖（或保持原标题自动覆盖）；发现已过时/冲突记忆时调用 `memory_delete` 清理。',
].join('\n')

function sortByRecallPriority(items) {
  return [...items].sort((a, b) => {
    const pa = CATEGORY_PRIORITY[a.category] ?? 1
    const pb = CATEGORY_PRIORITY[b.category] ?? 1
    if (pa !== pb) return pb - pa
    return (b.updatedAt || '').localeCompare(a.updatedAt || '')
  })
}

function renderScopeMemories(heading, items, inlineBudget) {
  if (items.length === 0) return ''
  const ordered = sortByRecallPriority(items)
  const inlined = []
  const overflow = []
  let used = 0

  for (const item of ordered) {
    const tags = item.tags.length ? ` ${item.tags.map((t) => `#${t}`).join(' ')}` : ''
    const block = `#### ${item.title} (id: ${item.id}, ${item.category})${tags}\n${item.content}`
    if (used + block.length <= inlineBudget) {
      inlined.push(block)
      used += block.length + 2
    } else {
      overflow.push(`- ${item.title} (id: ${item.id}, ${item.category})${tags} — ${item.summary}`)
    }
  }

  const parts = [`### ${heading}`]
  if (inlined.length > 0) parts.push(inlined.join('\n\n'))
  if (overflow.length > 0) {
    let idxText = overflow.join('\n')
    if (idxText.length > INDEX_OVERFLOW_BUDGET) {
      idxText = `${idxText.slice(0, INDEX_OVERFLOW_BUDGET)}\n…（更多条目可用 memory_search 检索）`
    }
    parts.push(`#### 其余索引（按需用 memory_read 读取）\n${idxText}`)
  }
  return parts.join('\n\n')
}

function renderHandoff(root, cwd, currentSessionId) {
  if (!currentSessionId) return ''
  const handoff = readProjectHandoff(root, cwd)
  if (!handoff?.content || handoff.sessionId !== currentSessionId) return ''
  const capped = handoff.content.length > MAX_HANDOFF_CHARS
    ? `${handoff.content.slice(0, MAX_HANDOFF_CHARS)}…` : handoff.content
  return `### 本会话压缩交接快照\n${capped}`
}

// Return both views from a single read. Legacy text stays byte-identical in shadow mode.
export function memorySnapshot(root, cwd, currentSessionId) {
  let projectItems = []
  let handoffText = ''
  const sections = []
  const globalItems = listScopeMemories(root, 'global', cwd)
  const globalSec = renderScopeMemories('全局记忆（跨项目）', globalItems, GLOBAL_INLINE_BUDGET)
  if (globalSec) sections.push(globalSec)

  if (cwd) {
    projectItems = listScopeMemories(root, 'project', cwd)
    const projectSec = renderScopeMemories('当前项目记忆', projectItems, PROJECT_INLINE_BUDGET)
    if (projectSec) sections.push(projectSec)

    handoffText = renderHandoff(root, cwd, currentSessionId)
    if (handoffText) sections.push(handoffText)
  }

  const body = sections.length > 0 ? sections.join('\n\n') : '（当前尚无已保存记忆）'
  const block = `<piazza-memory>\n${body}\n\n${MEMORY_GUIDANCE}\n</piazza-memory>`
  return { block, handoff: handoffText, memories: [...globalItems, ...projectItems] }
}
