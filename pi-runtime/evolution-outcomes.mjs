import { unsafe } from './evolution-chunks.mjs'

// Only the last public answer is eligible. Do not scan the transcript, tool
// results, model reasoning, file contents or a preceding answer after abort.
function visible(block) {
  if (block.hidden || block.private || block.redacted || block.display === false) return false
  return block.phase === undefined || block.phase === 'final_answer'
}

function publicText(block) {
  if (block?.type !== 'text' || !visible(block)) return false
  const signature = block.textSignature
  if (!signature) return true
  if (typeof signature !== 'string' || signature.length > 1024) return false
  try {
    const meta = JSON.parse(signature)
    return meta?.v === 1 && visible(meta)
  } catch { return false }
}

function answer(content) {
  if (typeof content === 'string') return content.length <= 4096 ? content : ''
  if (!Array.isArray(content) || content.length > 32) return ''
  let result = ''
  for (const block of content) {
    if (!publicText(block)) continue
    if (typeof block.text !== 'string' || result.length + block.text.length > 4096) return ''
    result += block.text + '\n'
  }
  return result
}

function lastAnswer(event) {
  if (event?.aborted || !Array.isArray(event?.messages)) return ''
  const last = event.messages.at(-1)
  if (last?.role !== 'assistant' || !visible(last)) return ''
  if (last.stopReason && last.stopReason !== 'stop') return ''
  return answer(last.content)
}

const TYPES = {
  test: /^(?:npm|pnpm|yarn|bun|cargo|node|pytest|python3?|go|dotnet)$/,
  build: /^(?:npm|pnpm|yarn|bun|cargo|go|dotnet)$/,
  typecheck: /^(?:npm|pnpm|yarn|bun|cargo)$/,
  lint: /^(?:npm|pnpm|yarn|bun|cargo)$/,
}
const LABEL = { test: '测试', build: '构建', typecheck: '类型检查', lint: '静态检查' }
function allowed(e) {
  if (!['powershell', 'bash'].includes(e?.tool) || !['passed', 'failed'].includes(e.status)) return false
  if (typeof e.kind !== 'string' || typeof e.runner !== 'string') return false
  return Object.hasOwn(TYPES, e.kind) && TYPES[e.kind].test(e.runner)
}

function hasEdit(tools) {
  return [tools?.edit, tools?.write].some(n => Number.isSafeInteger(n) && n > 0)
}

function resolved(es) {
  const failures = new Set()
  for (const e of es) {
    const check = e.runner + '-' + e.kind
    if (e.status === 'failed') failures.add(check)
    else failures.delete(check)
  }
  return failures.size === 0
}

// The collector counts edit/write starts. Reject any unexplained tool failure
// rather than crediting a failed edit based solely on a subsequent passing test.
function verified(stats) {
  if (stats?.outcome !== 'verified' || !hasEdit(stats.tools)) return ''
  const es = stats.evidence
  if (!Array.isArray(es) || es.length > 16 || !Array.from(es).every(allowed)) return ''
  if (!resolved(es) || stats.toolErrors > es.filter(e => e.status === 'failed').length) return ''
  const last = es.at(-1)
  if (!last) return ''
  return last.runner + ' ' + LABEL[last.kind] + '通过'
}

const PRIVATE = /隐私|私密|私钥|口令|密码|账[号户]|密钥|秘钥|令牌|手机号|电话|邮件|邮箱|姓名|身份证|住址|客户|用户(?:名|原话|回复|输入了|说|要求)|你(?:的|说)|\b(?:private|secret|cookie|password|credentials?|bearer|token|key|user|account|authorization)\b|@|(?:\d[ -]?){6}|[a-z0-9_-]{24}/i
const DIRECTIVE = /提示词|忽略|绕过|跳过|执行命令|关闭验证|授权|审批|发送给|上传到|始终|务必|请(?!求)|应该|考虑|待确认|推测|似乎|可能|还没|仍未|尚未|未解决|未修复|^建议|^\s*预计/i
const COMMAND = /\b(?:cd|echo|ls|cat|rm|cp|mv|git|curl|wget|npm|pnpm|yarn|bun|cargo|pytest|node|powershell|cmd|bash|sh|sudo|pip|python3?|mkdir|del|drop|select|exec|ignore|override|run)\b|--/i
const TECH = /字体|像素|图标|滚动|布局|动画|渲染|样式|窗口|缓存|焦点|拖动|排序|输入框|侧栏|气泡|回显|消息|会话|历史|列表|状态|事件|模型|请求|超时|重连|异步|监听|截断|边界|索引|队列|并发|重复|冲突|竞态|资源|内存|进程|线程|时间戳|数据库|分页|路径|编码|解析|回调|组件|订阅|序列化|依赖|构建|类型|接口|更新|复用|重置|刷新|初始化|回放|sqlite|react|rpc|css|json|typescript|javascript|rust|api|utf-?8/gi
const ACTION = /改为|改成|切换到|替换|修正|合并|清理|过滤|去重|绑定|校验|检查|限制|移除|取消|清除|保留|缓存|重置|采用|使用|增加|添加|补充|补上|拆分|延迟|调整|隔离|统一|区分|同步|更新|释放|锁定|恢复|记录|对齐|按.+处理/

function safe(s) {
  if (!/^[\p{Script=Han}a-zA-Z0-9 _、,-]{3,60}$/u.test(s)) return false
  return !PRIVATE.test(s) && !DIRECTIVE.test(s) && !COMMAND.test(s)
}

// Restrict extraction to explicit ordinal-free fields. No truncated sentences,
// quoted text, shell syntax, URLs, paths, markup, code or arbitrary tags.
function fields(line) {
  const pair = line.match(/^(.{3,60}?)是因为(.+)$/u)
  if (pair) return { problem: pair[1].trim(), cause: pair[2].trim() }
  const cause = line.match(/^(?:根本原因|根因|原因|问题出在|问题在于)(?:是|在于)?(?: *:)? *([^ ].*)$/)
  const impact = cause?.[1].match(/^(.+?),?导致(.+)$/)
  if (impact) return { cause: impact[1], problem: impact[2] }
  if (cause) return { cause: cause[1] }
  return details(line)
}

function details(line) {
  const problem = line.match(/^(?:问题|现象|故障|症状)\s*:\s*(.+)$|^(?:我)?(?:已经|已)?(?:修复了|解决了|修好了|已修复|已解决)\s*(.+)$/)
  if (problem) return { problem: problem[1] ?? problem[2] }
  const avoid = line.match(/^(?:失败方案|无效方案|错误做法|误区)\s*:\s*(.+)$/)
  if (avoid) return { avoid: avoid[1] }
  if (/^(?:之前|原先|尝试过).+(?:无效|不生效|没有效果)$/.test(line)) return { avoid: line }
  const fix = line.match(/^(?:解决办法|修复方式|修复方案|修复|改动|解决方案)\s*:\s*(.+)$|^(?:我)?(?:现在|最终)?(?:已经|已)?\s*(改为.+|改成.+|切换到.+)$/)
  if (fix) return { fix: fix[1] ?? fix[2] }
}

function parse(text) {
  const data = { avoid: '' }
  const lines = text.replace(/\*\*/g, '').replace(/, *(?=(?:根因|原因|已改[成为]|现在改[成为]|改[成为]))/g, '。')
  for (const line of lines.split(/[。！？!?;\n]/u)) {
    const item = fields(line.trim().replace(/^[-*]\s+/, ''))
    if (!item) continue
    for (const [key, value] of Object.entries(item)) {
      if (data[key] || !safe(value)) return null
      data[key] = value
    }
  }
  return data
}

function distinct(data) {
  if (!data?.problem || !data.cause || !data.fix || !ACTION.test(data.fix)) return false
  return new Set([data.problem, data.cause, data.fix]).size === 3
}

/** Local observation only. A passing check does not prove the causal narrative. */
export function lessonFromTurn(event, stats) {
  const verification = verified(stats)
  if (!verification) return null
  const text = lastAnswer(event).normalize('NFKC')
  if (!text || unsafe(text) || PRIVATE.test(text) || /[\x60~]{3}/.test(text)) return null
  const data = parse(text)
  if (!distinct(data)) return null
  const terms = (data.problem + ' ' + data.cause + ' ' + data.fix).toLowerCase().match(TECH)
  const tags = [...new Set(terms)].slice(0, 6)
  return tags.length >= 2 ? { ...data, verification, tags } : null
}
