import { recallKey } from '../../../pi-runtime/evolution-eval.mjs'
import { checkText } from '../provider.mjs'
import { settings } from './agent.mjs'
import { typeErrors } from './types.mjs'
import { workspace } from './cases.mjs'
import { parse, apply, changes } from './tools.mjs'

// Exploratory extension. Do not take test outcomes, diffs from the fix or
// paths from the oracle. Rebuild the same observed work log for both arms.
export const extra = 5
const instructions = [
  '第一阶段已结束，当前文件已保留。现在统一增加 5 回合完成修复，覆盖之前的回合限制。没有新的需求。请使用 work。',
  '立即落实修改，停止宽泛搜索。若尚未编辑，在本次调用中批量 edit 或 create。若已修改，复查修改并纠正类型错误。不要改动无关文件。',
  '可继续精确读取文件。每次编辑后会自动返回新增类型错误，不必单独 check。确认完成请 finish。',
].join('\n')

async function advance(s, text, review, remaining) {
  const ops = parse(text)
  const check = async () => {
    if (++s.checks > settings.checks) return '检查次数已用完'
    const issues = await typeErrors(s.files, s.original)
    return '新增类型错误 ' + issues.length + ' ' + JSON.stringify(issues.slice(0, 20))
  }
  const { reply, done } = await apply(s.files, ops, check)
  let result = '操作结果（剩余 ' + remaining + ' 回合）\n' + reply.trim()
  if (review && !done) result += await status(s)
  checkText(result)
  s.log.push(text, result)
  const actions = ops.map(({ op, path }) => ({ op, path }))
  return { actions, done: !!done, resultHash: recallKey(result) }
}

async function status(s) {
  const errors = await typeErrors(s.files, s.original)
  const paths = changes(s.original, s.files).map(([p]) => p)
  return '\n已改动文件 ' + JSON.stringify(paths) + '\n新增类型错误 ' + errors.length +
    ' ' + JSON.stringify(errors.slice(0, 16))
}

function digest(item, state) {
  return recallKey([item.systemPrompt, state.log])
}

async function restore(item, arm, initial) {
  const original = workspace(item)
  const question = item.task.issue + (arm === 'trial' ? item.text : '')
  const state = { original, files: new Map(original), log: [question], checks: 0 }
  for (const [i, row] of initial.entries()) {
    if (digest(item, state) !== row.requestHash) throw Error('Original input mismatch')
    const info = await advance(state, row.text, false, settings.steps - i - 1)
    if (info.resultHash !== row.resultHash) throw Error('Tool response mismatch')
  }
  state.log[state.log.length - 1] += '\n\n' + instructions + await status(state)
  checkText(state.log.at(-1))
  state.checks = 0
  return state
}

async function request(send, system, log) {
  const failures = []
  const start = Date.now()
  for (let n = 0; n < 2; ++n) {
    try {
      const result = await send(system, log)
      return { ...result, duration: Date.now() - start, failures }
    } catch (e) {
      if (!/^MODEL_INCOMPLETE_(timeout|error|aborted|429|5\d\d|length)$/.test(e.message)) throw e
      failures.push(e.message)
    }
  }
  throw Error(failures.at(-1))
}

export async function complete(item, arm, initial, more, send, save) {
  const state = await restore(item, arm, initial)
  for (let i = 0; i < extra; i++) {
    const requestHash = digest(item, state)
    const row = more[i] ?? await request(send, item.systemPrompt, state.log)
    const result = await advance(state, row.text, true, extra - i - 1)
    if (!more[i]) {
      more.push({ ...row, ...result, requestHash })
      save()
    } else if (row.requestHash !== requestHash || row.resultHash !== result.resultHash) {
      throw Error('Continuation changed')
    }
    if (result.done) break
  }
  return changes(state.original, state.files)
}
