import { randomUUID } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { feedback } from '../../../pi-runtime/coding-feedback.mjs'
import { recallKey } from '../../../pi-runtime/evolution-eval.mjs'
import { freshStats } from '../../../pi-runtime/evolution-fresh-stats.mjs'
import { readJSON, saveJSON } from '../../../pi-runtime/evolution-storage.mjs'
import { checkText, scope } from '../provider.mjs'
import { settings, transport } from './agent.mjs'
import { balancedApply } from './balanced-tools.mjs'
import { workspace } from './cases.mjs'
import { attempt } from './fresh-agent.mjs'
import { planFresh } from './fresh-plan.mjs'
import { score } from './score.mjs'
import { changes, parse } from './tools.mjs'
import { typeErrors } from './types.mjs'

// Use the frozen original arm unchanged. Measure identical queries with the
// original counter in both arms, but never include its prompts in the result.
async function advance(s, text, round) {
  const ops = parse(text)
  const check = async () => {
    if (++s.checks > settings.checks) return '检查次数已用完'
    const issues = await typeErrors(s.files, s.original)
    return '新增类型错误 ' + issues.length + ' ' + JSON.stringify(issues.slice(0, 20))
  }
  const { reply, done } = await balancedApply(s.files, ops, check)
  const failed = reply.startsWith('本批未修改')
  if (!failed) s.counter.next(ops)
  const result = '操作结果（剩余 ' + (settings.steps - round) + ' 回合）\n' + reply.trim()
  checkText(result)
  s.log.push(text, result)
  return {
    actions: ops.map(({ op, path }) => ({ op, path })), done: Boolean(done), resultHash: recallKey(result),
    repeats: s.counter.repeats, wrote: reply.startsWith('已修改'), failed, guidance: false,
    checked: ops.some(a => a.op === 'check') && !failed && s.checks <= settings.checks,
  }
}

async function request(send, system, log) {
  const start = Date.now(), failures = []
  for (let i = 0; i < 2; ++i) {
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

async function runJob(item, job, send, save) {
  if (job.arm === 'original') return attempt(item, job, send, save)
  const original = workspace(item)
  const question = item.task.issue + (job.arm === 'experience' ? item.text : '')
  const s = { original, files: new Map(original), log: [question], counter: feedback(), checks: 0 }
  for (let i = 0; i < settings.steps; i++) {
    const requestHash = recallKey([item.systemPrompt, s.log])
    const existing = job.steps[i]
    const raw = existing ?? await request(send, item.systemPrompt, s.log)
    const meta = await advance(s, raw.text, i + 1)
    const row = { ...raw, requestHash, ...meta }
    if (existing) assertEqual(existing, row, 'Replay mismatch')
    else {
      job.steps.push(row)
      save()
    }
    if (meta.done) break
  }
  const result = await score(item.task, item.audit, changes(original, s.files), job.steps)
  if (!send) assertEqual(result, job.result, 'Score drift')
  return result
}

function assertEqual(actual, expected, message) {
  if (recallKey(actual) !== recallKey(expected)) throw Error(message)
}

const ctx = scope('magpie', 'DeepSeek Flash')
const dir = join(ctx.dir, 'workflow-replay')
const [mode, base, id] = process.argv.slice(2)
const verify = mode === 'verify'

function archive(key) {
  if (!/^[a-f0-9]{64}$/.test(key)) throw Error('Missing evidence ID')
  const record = readJSON(join(dir, key + '.json'))
  if (record?.id !== key) throw Error('Missing archive')
  freshStats(record)
  return record
}

function inputs(design) {
  const old = archive(base)
  if (recallKey(old.design) !== recallKey(design)) throw Error('Design drift')
  const scripts = ['balanced', 'balanced-tools'].map(f => readFileSync(new URL(f + '.mjs', import.meta.url), 'utf8'))
  const spec = { ...design, strategy: 'balanced', base, impl: recallKey(scripts) }
  const schedule = rows => rows.map(({ index, arm, round }) => ({ index, arm, round, steps: [] }))
  const jobs = schedule(old.jobs)
  const path = join(dir, 'pending-balance-' + recallKey(spec) + '.json')
  const init = { design: spec, jobs, nonce: randomUUID(), at: Date.now() }
  const { id: saved, ...body } = verify ? archive(id) : readJSON(path, init)
  if (recallKey(body.design) !== recallKey(spec)) throw Error('Design changed')
  if (recallKey(schedule(body.jobs)) !== recallKey(jobs)) throw Error('Schedule changed')
  return { body, path, saved }
}

async function main() {
  if (!['run', 'verify'].includes(mode)) throw Error('Missing mode')
  const { items, design } = await planFresh(ctx)
  const { body, path, saved } = inputs(design)
  const save = () => saveJSON(path, body)
  if (!verify) save()
  const queue = body.jobs.filter(job => verify || !job.result)
  const send = verify ? null : await transport(ctx)
  let failure
  async function worker() {
    while (queue.length && !failure) {
      const job = queue.shift()
      try {
        job.result = await runJob(items[job.index], job, send, save)
        if (!verify) save()
        console.log('Scored', job.index, job.round, job.arm, job.steps.length, job.result.success)
      } catch (e) { failure = e }
    }
  }
  await Promise.all(Array.from({ length: verify ? 2 : 6 }, worker))
  if (failure) throw failure
  const signature = recallKey(body)
  if (verify && saved !== signature) throw Error('Archive changed')
  const record = { id: signature, ...body }
  const stats = freshStats(record)
  if (!verify) saveJSON(join(dir, signature + '.json'), record)
  console.log(verify ? 'Verified' : 'Finished', signature, stats.groups)
}

main().catch(e => {
  console.error(/^(MODEL_|Missing |Type|Static|Tool |Design |Sensitive |Historical|Invalid|Replay|Score|Schedule|Training|Archive)/.test(e.message)
    ? e.message.slice(0, 100) : 'Failed', e.stack?.split('\n')[1]?.split('/').at(-1))
  process.exitCode = 1
})
