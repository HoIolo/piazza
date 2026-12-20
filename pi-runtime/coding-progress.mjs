import { editingTask, feedback } from './coding-feedback.mjs'

const lookup = new Set(['read', 'search', 'find', 'grep', 'ls'])
const modify = new Set(['edit', 'create', 'write'])
const negative = /不要(?:动手|修改|写|改)|先别|不改|不动代码|不修改|只(?:需|要)?(?:解释|分析|看|读|排查|定位)|方案|评估|建议|为什么|怎么做|只读|dry.run|read.only|do not (?:edit|change)|analysis only/i
const symptom = /失败|无效|卡住|不一致|崩溃|异常|重复|没反应|打不开|看不到|报错|死循环|丢失/
const intent = /希望|应(?:该)?显示|应该|请处理|修一下|改好|解决一下|帮我解决/

export function codingRequest(text) {
  if (typeof text !== 'string' || negative.test(text)) return false
  return editingTask(text) || (symptom.test(text) && intent.test(text))
}

function observe(state, batch) {
  const before = state.counter.repeats
  state.counter.next(batch)
  for (const a of batch) {
    if (!lookup.has(a.op)) continue
    state.lookups++
    if (a.op === 'read' && a.path && state.paths.size < 96) state.paths.add(a.path)
  }
  return state.counter.repeats > before
}

function enough(state) {
  const files = state.paths.size
  return files >= 2 || (files && state.lookups >= 5) || state.lookups >= 8
}

function focus(state, turn, repeated) {
  if (state.edited || turn === state.last) return ''
  if (!enough(state) && !repeated) return ''
  const progress = '已查找或读取 ' + state.lookups + ' 次，尚未写入。'
  if (!state.first) {
    state.first = turn
    return progress + '请收束定位。接下来只补最关键的一处证据，已有依据就先改确认的部分。'
  }
  if (state.second) {
    if (state.lastCall || turn < state.second + 2) return ''
    state.lastCall = true
    return progress + '请结束宽泛检索。现在用编辑工具完成可确定的改动并运行检查。若依据不足，说明缺失的证据，别猜测修改。'
  }
  if (turn < state.first + 2) return ''
  state.second = turn
  return progress + '现在进入修改阶段。下一批先落地已确认的最小修复，合并关联改动并做一次针对性检查。若仍无把握，仅查阻塞修改的具体定义。'
}

// No commands are run on behalf of the user. No evidence is hidden or silenced.
export function progressFeedback() {
  const state = { counter: feedback(), paths: new Set(), lookups: 0 }
  return {
    get repeats() { return state.counter.repeats },
    next(batch, turn) {
      const repeated = observe(state, batch)
      if (batch.some(a => modify.has(a.op))) {
        state.edited = true
        if (state.verified || batch.some(a => ['finish', 'check'].includes(a.op))) return ''
        state.verified = true
        return '已写入。下一步先检查这次修改，修正新增错误，验证通过后再扩大修改范围。'
      }
      if (!batch.some(a => lookup.has(a.op))) return ''
      const note = focus(state, turn, repeated)
      if (note) state.last = turn
      return note
    },
  }
}
