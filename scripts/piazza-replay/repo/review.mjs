import { join } from 'node:path'
import { readFileSync } from 'node:fs'
import { scope } from '../provider.mjs'
import { readJSON, saveJSON } from '../../../pi-runtime/evolution-storage.mjs'
import { recallKey } from '../../../pi-runtime/evolution-eval.mjs'
import { inputs } from './cases.mjs'
import { location, readRun } from './batch.mjs'
import { complete, extra } from './continuation.mjs'
import { score } from './score.mjs'
import { transport } from './agent.mjs'

const [provider, model, id, mode] = process.argv.slice(2)
const ctx = scope(provider, model)
const dir = join(location(ctx), 'review')
const verify = mode === 'verify'
const pending = mode === 'partial'
const offline = () => { throw Error('Incomplete record') }
function readCheckpoint(file, key) {
  const record = readJSON(file) ?? { key, steps: [] }
  if (record.key !== key) throw Error('Key mismatch')
  return record
}

function archivedReview(base, signature) {
  if (!/^[a-f0-9]{64}$/.test(signature)) throw Error('Missing review ID')
  const saved = readJSON(join(dir, signature + '.json'))
  if (saved?.id !== signature || saved.base !== base) throw Error('Record mismatch')
  const { id: savedId, ...body } = saved
  if (savedId !== recallKey(body)) throw Error('Record changed')
  return saved
}

// The archive must remain verifiable after the temporary checkpoints expire.
function archivedSteps(archive, { j, arm, before }, key) {
  const { steps, result } = archive.pairs[j][arm]
  const split = before.steps.length
  if (recallKey(steps.slice(0, split)) !== recallKey(before.steps)) throw Error('Original trajectory mismatch')
  return { key, steps: steps.slice(split), result }
}

function load() {
  if (!/^[a-f0-9]{64}$/.test(id)) throw Error('Expected ID')
  if (!pending) return readRun(ctx, id)
  const data = readJSON(join(location(ctx), 'pending-' + id + '.json'))
  if (!data || recallKey(data.design) !== id) throw Error('Missing checkpoint')
  return data
}

function schedule(data) {
  return data.pairs.flatMap((p, j) => p.order.filter(arm => p[arm].result)
    .map(arm => ({ j, arm, before: p[arm], index: p.index })))
}

async function execute(data, send, items, archive) {
  const jobs = schedule(data)
  const impl = recallKey(readFileSync(new URL('continuation.mjs', import.meta.url), 'utf8'))
  let failure
  async function worker() {
    while (jobs.length && !failure) {
      const job = jobs.shift()
      const { j, arm, before, index } = job
      const key = recallKey([impl, data.nonce, j, arm, before.steps])
      const path = join(dir, 'extra-' + key + '.json')
      const record = archive ? archivedSteps(archive, job, key) : readCheckpoint(path, key)
      const save = () => saveJSON(path, record)
      try {
        const item = items[index]
        const { steps } = record
        if (!record.result || verify) {
          const diff = await complete(item, arm, before.steps, steps, send, () => {
            save()
            console.log('Review', j, arm, steps.length, steps.at(-1).actions.map(a => a.op).join(','))
          })
          const trace = [...before.steps, ...steps]
          const result = await score(item.task, data.design.cases[index], diff, trace)
          if (verify && recallKey(result) !== recallKey(record.result)) throw Error('Regrade mismatch')
          record.result = result
          if (!verify) save()
          console.log('Rechecked', j, arm, result.paths.length, 'files')
        }
        data.pairs[j][arm] = { steps: before.steps.concat(steps), result: record.result }
      } catch (e) { failure = e }
    }
  }
  await Promise.all(Array.from({ length: pending ? 3 : 6 }, worker))
  if (failure) throw failure
  return impl
}

async function main() {
  const data = load()
  const items = inputs(ctx)
  const archive = verify ? archivedReview(data.id, process.argv[6]) : null
  const impl = await execute(data, verify ? offline : await transport(ctx), items, archive)
  if (pending) return console.log('Saved available review checkpoints')
  const { id: base, ...rest } = data
  const body = { ...rest, base, extra, impl }
  const signature = recallKey(body)
  const target = join(dir, signature + '.json')
  if (verify) {
    if (signature !== archive.id) throw Error('Record changed')
    console.log('Reverified', data.pairs.length * 2, 'combined trajectories')
  } else {
    saveJSON(target, { id: signature, ...body })
    console.log('Review complete', signature)
  }
}

main().catch(e => {
  console.error(/^(MODEL_|Missing |Record|Tool|Input|Continuation|Sensitive|Original|Regrade|Static)/.test(e.message)
    ? e.message.slice(0, 100) : 'Review failed', e.stack?.split('\n')[1]?.split('/').at(-1))
  process.exitCode = 1
})
