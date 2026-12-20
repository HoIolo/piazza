import { join } from 'node:path'
import { parseArgs } from 'node:util'
import { readJSON } from '../../pi-runtime/evolution-storage.mjs'
import { connect, scope } from './provider.mjs'
import { learn } from './learn.mjs'
import { archiveItems, plan } from './plan.mjs'
import { recallKey } from '../../pi-runtime/evolution-eval.mjs'
import { conduct, regrade } from './experiment.mjs'
import { report } from './report.mjs'

const string = { type: 'string' }
const { values, positionals: [action] } = parseArgs({
  allowPositionals: true, options: { provider: string, model: string, id: string },
})

function getRecord(dir, id) {
  if (!/^[a-f0-9]{64}$/.test(id)) throw new Error('Specify --id from a completed replay')
  const run = readJSON(join(dir, id + '.json'))
  if (!run || run.id !== id || run.modelName !== values.model || run.provider !== values.provider) {
    throw new Error('Missing local evidence')
  }
  const { id: _, ...data } = run
  if (recallKey(data) !== id) throw new Error('Evidence mismatch')
  return run
}

async function audit(dir, ready) {
  const run = getRecord(dir, values.id)
  const checked = await regrade(run, ready ? ready.items : archiveItems(run))
  console.log('Rechecked', checked, 'responses', ready ? 'and rebuilt inputs' : 'with archived input hashes only')
}

async function main() {
  const ctx = scope(values.provider, values.model)
  const dir = join(ctx.dir, 'replay')
  if (action === 'learn') return learn(ctx, await connect(ctx))
  if (action === 'report') return console.log(report(getRecord(dir, values.id)))
  if (action === 'regrade') return audit(dir)
  const ready = await plan(ctx)
  if (action === 'plan') {
    for (const { audit: a } of ready.items) {
      console.log(a.id, a.brokenPassed + '/' + a.total, a.fixedPassed + '/' + a.total,
        a.lessons.map(s => s.slice(0, 7)).join(' ') || 'no match')
    }
    return
  }
  if (action === 'verify') return audit(dir, ready)
  if (action !== 'run') throw new Error('Expected learn, plan, run, report, regrade or verify')
  const run = await conduct(dir, ready, await connect(ctx, true),
    (index, round, arm) => console.log(round, ready.items[index].task.id, arm))
  console.log('Finished', run.id)
}

main().catch(error => {
  const message = String(error.message)
  console.error(/^(MODEL_|Missing |Incomplete |Sensitive |Frozen |Reproduction |Request changed)/.test(message)
    ? message.slice(0, 100) : 'Replay incomplete. Check local configuration, Git history and evidence.')
  process.exitCode = 1
})
