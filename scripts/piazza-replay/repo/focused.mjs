import { join } from 'node:path'
import { readFileSync } from 'node:fs'
import { randomUUID } from 'node:crypto'
import { planFresh } from './fresh-plan.mjs'
import { focusedAttempt } from './focused-agent.mjs'
import { transport } from './agent.mjs'
import { scope } from '../provider.mjs'
import { recallKey } from '../../../pi-runtime/evolution-eval.mjs'
import { readJSON, saveJSON } from '../../../pi-runtime/evolution-storage.mjs'
import { freshStats } from '../../../pi-runtime/evolution-fresh-stats.mjs'

const ctx = scope('magpie', 'DeepSeek Flash')
const dir = join(ctx.dir, 'workflow-replay')
const [mode, id, extended] = process.argv.slice(2)
const verify = mode === 'verify'

function load(signature) {
  if (!/^[a-f0-9]{64}$/.test(signature)) throw Error('Missing ID')
  const record = readJSON(join(dir, signature + '.json'))
  if (record?.id !== signature) throw Error('Missing record')
  freshStats(record)
  return record
}

function inputs(original, design) {
  if (recallKey(original.design) !== recallKey(design)) throw Error('Design drift')
  const files = ['focused', 'focused-agent', '../../../pi-runtime/coding-progress']
  const impl = recallKey(files.map(f => readFileSync(new URL(f + '.mjs', import.meta.url), 'utf8')))
  const experiment = { ...design, strategy: 'focused', base: id, impl }
  const file = join(dir, 'pending-focus-' + recallKey(experiment) + '.json')
  const jobs = original.jobs.map(j => {
    const { arm, index, round } = j
    return arm === 'original' ? j : { arm, round, index, steps: [] }
  })
  const init = { design: experiment, jobs, nonce: randomUUID(), at: Date.now() }
  const { id: saved, ...body } = verify ? load(extended) : readJSON(file, init)
  if (recallKey(body.design) !== recallKey(experiment)) throw Error('Design changed')
  const bases = rows => rows.filter(j => j.arm === 'original')
  if (recallKey(bases(body.jobs)) !== recallKey(bases(original.jobs))) throw Error('Original changed')
  return { file, body, saved }
}

async function execute(items, body, save) {
  const queue = body.jobs.filter(job => job.arm !== 'original' && (verify || !job.result))
  const send = verify ? null : await transport(ctx)
  let failure
  async function worker() {
    while (queue.length && !failure) {
      const job = queue.shift()
      try {
        const item = items[job.index]
        job.result = await focusedAttempt(item, job, send, save)
        if (!verify) save()
        console.log('Scored', item.task.id, job.round, job.arm, job.result.paths.length, 'files')
      } catch (e) { failure = e }
    }
  }
  await Promise.all(Array.from({ length: verify ? 2 : 6 }, worker))
  if (failure) throw failure
}

async function main() {
  if (!['run', 'verify'].includes(mode)) throw Error('Missing mode')
  const original = load(id)
  const { items, design } = await planFresh(ctx)
  const { body, file, saved } = inputs(original, design)
  const save = () => saveJSON(file, body)
  if (!verify) save()
  await execute(items, body, save)
  const signature = recallKey(body)
  if (verify && signature !== saved) throw Error('Archive changed')
  const record = { id: signature, ...body }
  freshStats(record)
  if (!verify) saveJSON(join(dir, signature + '.json'), record)
  console.log(verify ? 'Verified' : 'Finished', signature)
}
main().catch(e => {
  console.error(/^(MODEL_|Missing |Type|Static|Tool |Design |Sensitive |Historical|Invalid|Replay|Original|Score|Training|Archive)/.test(e.message)
    ? e.message.slice(0, 100) : 'Failed', e.stack?.split('\n')[1]?.split('/').at(-1))
  process.exitCode = 1
})
