import { join } from 'node:path'
import { readFileSync } from 'node:fs'
import { randomUUID } from 'node:crypto'
import { inputs, preflight } from './cases.mjs'
import { solve, settings } from './agent.mjs'
import { score } from './score.mjs'
import { readJSON, saveJSON } from '../../../pi-runtime/evolution-storage.mjs'
import { recallKey } from '../../../pi-runtime/evolution-eval.mjs'

export const location = ctx => join(ctx.dir, 'repo-replay')
const version = 'repo-issue-v1'
const filename = id => {
  if (!/^[a-f0-9]{64}$/.test(id)) throw Error('Invalid evidence ID')
  return id + '.json'
}

function fingerprints() {
  const files = ['agent', 'tools', 'sandbox', 'score', 'types', 'snapshot', 'cases', 'bank', 'batch']
  return recallKey(files.map(f => readFileSync(new URL('./' + f + '.mjs', import.meta.url), 'utf8')))
}

export async function prepare(ctx) {
  const items = inputs(ctx)
  const cases = []
  for (const item of items) {
    const audit = await preflight(item)
    if ((audit.ordinary !== audit.augmented) !== Boolean(audit.source)) throw Error('Invalid treatment')
    cases.push(audit)
  }
  if (new Set(cases.map(a => a.commit)).size !== cases.length) throw Error('Duplicate commit')
  const design = { version, model: ctx.model, settings, cases, implementation: fingerprints() }
  return { items, design }
}

function schedule(cases) {
  const pairs = []
  for (let round = 1; round <= 3; round++) {
    for (const [index, a] of cases.entries()) {
      if (round > 1 && !a.source) continue
      const order = (round + index) % 2 ? ['baseline', 'trial'] : ['trial', 'baseline']
      pairs.push({ index, round, order, baseline: { steps: [] }, trial: { steps: [] } })
    }
  }
  return pairs
}

export async function run(ctx, send) {
  const { items, design } = await prepare(ctx)
  const key = recallKey(design)
  const dir = location(ctx)
  const file = join(dir, 'pending-' + filename(key))
  const data = readJSON(file) ?? {
    at: Date.now(), nonce: randomUUID(), design, pairs: schedule(design.cases),
  }
  if (key !== recallKey(data.design)) throw Error('Design mismatch')
  const jobs = data.pairs.slice()
  let failure
  function save() { saveJSON(file, data) }
  save()
  console.log('Prepared', key, jobs.length, 'pairs')
  async function worker() {
    while (jobs.length && !failure) {
      const pair = jobs.shift()
      const item = items[pair.index]
      for (const arm of pair.order) {
        const attempt = pair[arm]
        if (attempt.result || failure) continue
        const trace = attempt.steps
        const label = [item.task.id, pair.round, arm]
        const checkpoint = () => {
          save()
          console.log(...label, trace.length, trace.at(-1).actions.map(x => x.op).join(','))
        }
        try {
          const diff = await solve(item, arm, trace, send, checkpoint)
          attempt.result = await score(item.task, design.cases[pair.index], diff, trace)
          save()
          console.log('Scored', ...label, attempt.result.paths.length, 'files')
        } catch (e) { failure = e }
      }
    }
  }
  await Promise.all(Array.from({ length: 6 }, worker))
  if (failure) throw failure
  const id = recallKey(data)
  saveJSON(join(dir, filename(id)), { id, ...data })
  const { unlinkSync } = await import('node:fs')
  unlinkSync(file)
  console.log('Finished', id)
}

export function readRun(ctx, id) {
  const run = readJSON(join(location(ctx), filename(id)))
  if (run?.id !== id || run.design.model !== ctx.model) throw Error('Missing run')
  const { id: rid, ...body } = run
  if (recallKey(body) !== rid) throw Error('Record changed')
  return run
}

export async function verify(ctx, id) {
  const data = readRun(ctx, id)
  const { items, design } = await prepare(ctx)
  if (recallKey(design) !== recallKey(data.design)) throw Error('Design changed')
  if (schedule(design.cases).length !== data.pairs.length) throw Error('Incomplete')
  const offline = () => { throw Error('Missing step') }
  for (const pair of data.pairs) {
    const item = items[pair.index]
    for (const arm of pair.order) {
      const { steps, result } = pair[arm]
      const diff = await solve(item, arm, steps, offline)
      const actual = await score(item.task, design.cases[pair.index], diff, steps)
      if (recallKey(actual) !== recallKey(result)) throw Error('Regrade mismatch ' + item.task.id)
    }
  }
  console.log('Reverified', data.pairs.length * 2, 'trajectories')
}
