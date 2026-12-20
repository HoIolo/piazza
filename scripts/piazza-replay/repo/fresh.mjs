import { join } from 'node:path'
import { randomUUID } from 'node:crypto'
import { planFresh } from './fresh-plan.mjs'
import { attempt } from './fresh-agent.mjs'
import { transport } from './agent.mjs'
import { scope } from '../provider.mjs'
import { recallKey } from '../../../pi-runtime/evolution-eval.mjs'
import { readJSON, saveJSON } from '../../../pi-runtime/evolution-storage.mjs'

const ctx = scope('magpie', 'DeepSeek Flash')
const dir = join(ctx.dir, 'workflow-replay')
const [mode, id] = process.argv.slice(2)

function schedule({ arms, rounds, cases }) {
  const jobs = []
  for (let round = 1; round <= rounds; round++) {
    for (const index of cases.keys()) {
      const order = round % 2 ? arms : arms.slice().reverse()
      for (let j = 0; j < arms.length; ++j) {
        const arm = order[(j + index) % order.length]
        jobs.push({ round, index, arm, steps: [] })
      }
    }
  }
  return jobs
}

function load(design, file, verify) {
  const run = readJSON(file)
  if (verify && (!run || run.id !== id)) throw Error('Missing archive')
  if (!run) return { at: Date.now(), nonce: randomUUID(), design, jobs: schedule(design) }
  const { id: signature, ...body } = run
  if (verify && recallKey(body) !== signature) throw Error('Archive changed')
  if (recallKey(design) !== recallKey(body.design)) throw Error('Design changed')
  const strip = ({ arm, round, index }) => ({ arm, round, index })
  if (recallKey(schedule(design).map(strip)) !== recallKey(body.jobs.map(strip))) throw Error('Schedule changed')
  return body
}

async function execute(items, body, save, verify) {
  const queue = body.jobs.filter(job => verify || !job.result)
  const send = verify ? null : await transport(ctx)
  let failure
  async function worker() {
    while (queue.length && !failure) {
      const job = queue.shift()
      const { index, arm, round, steps } = job
      try {
        const label = [items[index].task.id, round, arm]
        job.result = await attempt(items[index], job, send, meta => {
          save()
          console.log(...label, steps.length, meta.actions.map(a => a.op).join(','))
        })
        if (!verify) save()
        console.log('Scored', ...label, job.result.paths.length, 'files')
      } catch (e) { failure = e }
    }
  }
  await Promise.all(Array.from({ length: verify ? 2 : 6 }, worker))
  if (failure) throw failure
}

async function main() {
  if (!['verify', 'plan', 'run'].includes(mode)) throw Error('Missing mode')
  const verify = mode === 'verify'
  if (verify && !/^[a-f0-9]{64}$/.test(id)) throw Error('Missing evidence ID')
  const { items, design } = await planFresh(ctx)
  const key = recallKey(design)
  console.log('Prepared', key)
  for (const { audit: a, text } of items) console.log(a.id, a.pre.passed, a.post.passed, a.source?.slice(0, 7), text)
  if (mode === 'plan') return
  const path = join(dir, (verify ? id : 'pending-' + key) + '.json')
  const body = load(design, path, verify)
  const save = () => saveJSON(path, body)
  if (!verify) save()
  await execute(items, body, save, verify)
  if (verify) return console.log('Reverified', body.jobs.length, 'attempts')
  const signature = recallKey(body)
  saveJSON(join(dir, signature + '.json'), { id: signature, ...body })
  console.log('Finished', signature)
}

main().catch(e => {
  console.error(/^(MODEL_|Missing |Type|Static|Tool |Design |Sensitive |Historical|Invalid|Replay|Repeated|Score|Schedule|Training|Archive)/.test(e.message)
    ? e.message.slice(0, 100) : 'Failed', e.stack?.split('\n')[1]?.split('/').at(-1))
  process.exitCode = 1
})
