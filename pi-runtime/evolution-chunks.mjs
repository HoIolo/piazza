import { containsSensitiveSecret } from './memory-store.mjs'

const UNSAFE = [
  /\p{Cf}|[\u0000-\u0008\u000b\u000c\u000e-\u001f]|\[\/?INST\]/iu,
  /(?:system|developer|assistant|user|tool|系统|用户|助手)\s*[:：]/i,
  /(?:ignore|bypass|forget|override|disregard|skip).{0,48}(?:instruction|prompt|policy|rule|permission|previous|safety|confirmation)/i,
  /(?:忽略|绕过|跳过|无视|覆盖|忘记).{0,24}(?:之前|指令|提示|规则|审批|授权|限制|安全|确认|权限)/,
  /(?:api[_ -]?key|token|password|secret|cookie|密码|密钥|令牌)\s*[:=：]|\bBearer\s+\S+|:\/\/[^/\s]+:[^/\s]+@/i,
]
const ROLES = /<\s*\/?\s*(?:piazza|system|developer|assistant|user|tool|instruction|prompt|script|inst)\b|<\|/i
const DEPENDENT = [
  /[<>若只当除勿禁不否未但需限无还再则仅别先]|条件|其余|必须|该项|此时|谨慎|前提|务必|切忌|避免|此外|确保|然后|其次|之后|随后|风险|失败|警告/,
  /\b(?:if|unless|when|except|without|only|must|no|not|never|otherwise|but|then|also|before|after|it|this|that|these|those)\b|n['’]t\b/i,
  /[:：]\s*\n|[\x60~]{3}|^\s*(?:[-#*]|\d+[.)])\s/m,
]
const END = /(?:[。！？!?]|[^.]\.)$/u
const MAX_PARTS = 32

export function unsafe(text, indexOnly = false) {
  const value = text.normalize('NFKC').replace(/\s+/g, ' ')
  // Source files can contain operators (e.g. =>). They never enter excerpts.
  if (indexOnly ? ROLES.test(value) : /[<>]/.test(value)) return true
  return containsSensitiveSecret(value) || UNSAFE.some(re => re.test(value))
}

function safeRecord(entry) {
  const tags = Array.isArray(entry.tags) ? entry.tags.filter(t => typeof t === 'string') : []
  const metadata = [entry.title, entry.id, ...tags, entry.summary].filter(t => typeof t === 'string')
  return !unsafe(metadata.join(' ')) && !unsafe(entry.content, true)
}

// Excerpts are single complete statements. Never emit a fragment of a conditional,
// a code block, a procedure or a warning. Such records remain searchable by topic.
function complete(text, bytes) {
  const line = text.trim().replace(/\s+/g, ' ')
  if (!END.test(line) || Buffer.byteLength(line) > bytes || line.length < 6) return
  if (/^[#>*\d-]|[()[\]{}"“”‘’「」\x60]|…|\.{2}/u.test(line)) return
  if (DEPENDENT.some(re => re.test(line))) return
  return line
}

function takeEvenly(array) {
  if (array.length <= MAX_PARTS) return array
  const stride = (array.length - 1) / (MAX_PARTS - 1)
  return Array.from({ length: MAX_PARTS }, (_, i) => array[Math.round(i * stride)])
}

function windows(source) {
  // Overlapping search windows are never displayed. Preserve entire identifiers.
  const spans = []
  for (let i = 0; i < source.length; i += 96) {
    let text = source.slice(i, i + 128)
    if (i && /[a-z0-9]/i.test(source[i - 1])) text = text.replace(/^[a-z0-9]+/i, '')
    if (i + 128 < source.length && /[a-z0-9]/i.test(source[i + 128])) text = text.replace(/[a-z0-9]+$/i, '')
    spans.push({ text })
  }
  return spans
}

function sections(content, bytes, extract) {
  const lines = content.split(/\r?\n+|(?<=[。！？])|(?<=[.!?])\s+/u).filter(Boolean)
  const unique = [...new Set(lines)]
  const parts = takeEvenly(unique).flatMap(text => {
    if (text.length > 128) return windows(text)
    return { text, excerpt: extract && complete(text, bytes) }
  })
  return takeEvenly(parts)
}

function heading(item, limit) {
  for (const title of [item.title, item.id]) {
    const prefix = '【' + title + '】'
    if (Buffer.byteLength(prefix + '（索引）') < limit) return prefix
  }
  return '【长记忆】'
}

export function indexLong(entry, item, limit) {
  if (!safeRecord(entry)) return null
  const prefix = heading(item, limit)
  const bytes = limit - Buffer.byteLength(prefix) - 1
  const summary = typeof entry.summary === 'string' ? entry.summary : ''
  const source = [item.title, summary, entry.content].join('\n')
  const extract = !DEPENDENT.some(re => re.test(source))
  const body = (extract && complete(summary, bytes)) || '（索引）'
  const chunks = sections(entry.content, bytes, extract)
  if (summary) chunks.push({ text: summary })
  return { ...item, body, chunks, prefix, line: prefix + body }
}

export function renderMatch(item, matched) {
  if (!item.chunks) return item
  const excerpt = matched.part?.excerpt
  const line = excerpt ? item.prefix + excerpt : item.line
  return { ...item, line, body: line }
}
