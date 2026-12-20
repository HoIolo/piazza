import { settings } from './agent.mjs'
import { workspace } from './cases.mjs'
import { apply, parse, changes } from './tools.mjs'
import { typeErrors } from './types.mjs'
import { score } from './score.mjs'
import { checkText } from '../provider.mjs'
import { feedback } from '../../../pi-runtime/coding-feedback.mjs'
import { recallKey } from '../../../pi-runtime/evolution-eval.mjs'

async function request(send, system, log) {
  if (!send) throw Error('Missing step')
  const start = Date.now()
  const failures = []
  for (let i = 0; i < 2; ++i) {
    try {
      const response = await send(system, log)
      return { ...response, failures, duration: Date.now() - start }
    } catch (error) {
      if (!/^MODEL_INCOMPLETE_(timeout|error|aborted|429|5\d\d|length)$/.test(error.message)) throw error
      failures.push(error.message)
    }
  }
  throw Error(failures.at(-1))
}

function begin(item, arm) {
  const original = workspace(item)
  const question = item.task.issue + (arm === 'experience' ? item.text : '')
  return {
    original, files: new Map(original), coach: feedback(), checks: 0, coached: arm !== 'original', log: [question],
  }
}

async function advance(state, text, round) {
  const ops = parse(text)
  const check = async () => {
    if (++state.checks > settings.checks) return '检查次数已用完'
    const issues = await typeErrors(state.files, state.original)
    return '新增类型错误 ' + issues.length + ' ' + JSON.stringify(issues.slice(0, 20))
  }
  const { reply, done } = await apply(state.files, ops, check)
  const failed = reply.startsWith('本批未修改')
  const note = failed ? '' : state.coach.next(ops)
  const hint = state.coached && !done && note ? '\n[Piazza] ' + note : ''
  const result = '操作结果（剩余 ' + (settings.steps - round) + ' 回合）\n' + reply.trim() + hint
  checkText(result)
  state.log.push(text, result)
  return {
    actions: ops.map(({ op, path }) => ({ op, path })), done: Boolean(done), resultHash: recallKey(result),
    repeats: state.coach.repeats, wrote: reply.startsWith('已修改'), failed, guidance: Boolean(hint),
    checked: ops.some(a => a.op === 'check') && !failed && state.checks <= settings.checks,
  }
}

export async function attempt(item, job, send, save) {
  const state = begin(item, job.arm)
  for (let i = 0; i < settings.steps; i++) {
    const requestHash = recallKey([item.systemPrompt, state.log])
    const stored = job.steps[i]
    const raw = stored ?? await request(send, item.systemPrompt, state.log)
    const meta = await advance(state, raw.text, i + 1)
    if (!stored) {
      job.steps.push({ ...raw, requestHash, ...meta })
      save(meta)
    } else if (stored.requestHash !== requestHash || recallKey(stored) !== recallKey({ ...stored, ...meta })) {
      throw Error('Replay mismatch')
    }
    if (meta.done) {
      if (job.steps.length !== i + 1) throw Error('Extra step')
      break
    }
  }
  const diff = changes(state.original, state.files)
  const result = await score(item.task, item.audit, diff, job.steps)
  if (!send && recallKey(result) !== recallKey(job.result)) throw Error('Score drift')
  return result
}
