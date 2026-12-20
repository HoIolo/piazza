// Keep every real result intact. Bounded feedback is part of the current tool
// response only. No timers, model calls, suppressed operations or prompt changes.
const discover = new Set(['search', 'find', 'grep', 'ls', 'read'])
const edit = new Set(['edit', 'create', 'write'])
const inspect = /^(?:rg|git grep|grep|find|ls|cat|head|tail|sed -n|Get-Content|Select-String|Get-ChildItem)\s/i
const mutation = /[|;&<>$\x60\r\n]/
const change = /修复|修好|修一下|处理一下|改一下|修改|改成|实现|优化|重构|补上|新增|开发|写个|添加|\b(?:fix|implement|refactor|patch)\b/i
const readonly = /只读|不要改|先不改|不改动|别动|只分析|先分析|仅排查|不要动|只看|read.only|don.t (?:edit|change)/i

export function editingTask(text) {
  return typeof text === 'string' && change.test(text) && !readonly.test(text)
}

export function toolAction(tool, args = {}) {
  if (tool === 'bash' || tool === 'powershell') {
    const line = args.command?.trim()
    if (!line || mutation.test(line) || !inspect.test(line)) return { op: 'other' }
    return { op: 'search', q: line }
  }
  if (edit.has(tool)) return { op: tool, path: args.path }
  return { op: tool, path: args.path, q: args.pattern, from: args.offset, to: args.limit,
    options: [args.glob, args.ignoreCase, args.literal, args.context, args.includeHidden] }
}

function identity(a) {
  const key = JSON.stringify([a.op, a.path, a.q, a.in, a.from, a.to, a.options])
  return key.length <= 2048 ? key : ''
}

function observe(state, batch) {
  let repeated = 0
  const explore = batch.filter(a => discover.has(a.op))
  for (const action of explore) {
    const key = identity(action)
    if (!key) continue
    if (state.seen.has(key)) repeated++
    else if (state.seen.size < 96) state.seen.add(key)
    if (action.op === 'read') state.hasRead = true
  }
  if (explore.length) state.probes++
  state.repeats += repeated
  return { repeated, count: explore.length }
}

function choose(state, batch, observation) {
  if (batch.some(a => edit.has(a.op))) {
    state.seen.clear()
    state.edited = true
    if (!batch.some(a => ['check', 'finish'].includes(a.op))) return 'verify'
  }
  if (observation.repeated) return 'duplicate'
  if (state.edited || !observation.count || !state.hasRead) return
  if (state.probes >= 3 && !state.sent.has('duplicate')) return 'focus'
}

const hints = {
  focus: '已多次定位。若已确认原因，下一步做最小修改并尽早验证。仍缺证据时只查具体缺口。',
  duplicate: '本轮已发起过相同查询。先利用已有结果，按需缩小范围。确认原因后即可修改并验证。',
  verify: '请尽早检查本次改动，优先运行针对性验证，修正新增错误后复查。',
}

export function feedback() {
  const state = { seen: new Set(), sent: new Set(), probes: 0, repeats: 0 }
  return {
    get repeats() { return state.repeats },
    next(batch) {
      const kind = choose(state, batch, observe(state, batch))
      if (!kind || state.sent.has(kind)) return ''
      state.sent.add(kind)
      return hints[kind]
    },
  }
}

export function installCodingFeedback(pi) {
  let current
  const reset = () => { current = undefined }
  pi.on('before_agent_start', event => {
    reset()
    if (editingTask(event.prompt?.slice(0, 2048))) current = feedback()
  })
  pi.on('agent_end', reset)
  pi.on('session_start', reset)
  pi.on('session_compact', reset)
  pi.on('tool_result', event => {
    if (!current || event.isError || event.parentToolCallId || !Array.isArray(event.content)) return
    if (!event.content.every(x => x.type === 'text')) return
    const note = current.next([toolAction(event.toolName, event.input)])
    if (note) return { content: [...event.content, { type: 'text', text: '\n[Piazza] ' + note }] }
  })
}
