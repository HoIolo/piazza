import { progressFeedback, codingRequest } from '../../../pi-runtime/coding-progress.mjs'
import { recallKey } from '../../../pi-runtime/evolution-eval.mjs'
import { checkText } from '../provider.mjs'
import { typeErrors } from './types.mjs'
import { parse, changes, apply } from './tools.mjs'
import { score } from './score.mjs'
import { workspace } from './cases.mjs'
import { settings } from './agent.mjs'

async function submit(send, system, log) {
  if (!send) throw Error('Missing focused step')
  const failures = []
  const start = Date.now()
  for (let i = 0; i < 2; i++) {
    try {
      const reply = await send(system, log)
      return { ...reply, failures, duration: Date.now() - start }
    } catch (e) {
      if (!/^MODEL_INCOMPLETE_(timeout|error|aborted|429|5\d\d|length)$/.test(e.message)) throw e
      failures.push(e.message)
    }
  }
  throw Error(failures.at(-1))
}

async function advance(s, round, text) {
  const batch = parse(text)
  const check = async () => {
    if (++s.checks > settings.checks) return '检查次数已用完'
    const issues = await typeErrors(s.files, s.original)
    return '新增类型错误 ' + issues.length + ' ' + JSON.stringify(issues.slice(0, 20))
  }
  const { reply, done } = await apply(s.files, batch, check)
  const failed = reply.startsWith('本批未修改')
  const hint = failed ? '' : s.coach.next(batch, round)
  const guidance = Boolean(hint && !done && s.eligible)
  const suffix = guidance ? '\n[Piazza] ' + hint : ''
  const result = '操作结果（剩余 ' + (settings.steps - round) + ' 回合）\n' + reply.trim() + suffix
  checkText(result)
  s.log.push(text, result)
  return {
    actions: batch.map(({ op, path }) => ({ op, path })), done: Boolean(done), resultHash: recallKey(result),
    repeats: s.coach.repeats, wrote: reply.startsWith('已修改'), failed, guidance,
    checked: batch.some(a => a.op === 'check') && !failed && s.checks <= settings.checks,
  }
}

export async function focusedAttempt(item, job, send, save) {
  const original = workspace(item)
  const question = item.task.issue + (job.arm === 'experience' ? item.text : '')
  const state = {
    original, files: new Map(original), coach: progressFeedback(), checks: 0,
    eligible: codingRequest(item.task.issue), log: [question],
  }
  for (let i = 0; i < settings.steps; ++i) {
    const requestHash = recallKey([item.systemPrompt, state.log])
    const stored = job.steps[i]
    const response = stored ?? await submit(send, item.systemPrompt, state.log)
    const meta = await advance(state, i + 1, response.text)
    if (!stored) {
      job.steps.push({ ...response, requestHash, ...meta })
      save(meta)
    } else if (stored.requestHash !== requestHash || recallKey(stored) !== recallKey({ ...stored, ...meta })) {
      throw Error('Replay mismatch')
    }
    if (meta.done) break
  }
  const result = await score(item.task, item.audit, changes(original, state.files), job.steps)
  if (!send && recallKey(result) !== recallKey(job.result)) throw Error('Score drift')
  return result
}
