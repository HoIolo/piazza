import { readFileSync } from 'node:fs'
import { freshChat } from './fresh-chat.mjs'
import { freshUI } from './fresh-ui.mjs'
import { git } from '../fixture.mjs'
import { chatCases } from '../chat.mjs'
import { otherCases } from '../other.mjs'
import { tasks, preflight } from './cases.mjs'
import { snapshot } from './snapshot.mjs'
import { reproduce } from './sandbox.mjs'
import { typeErrors } from './types.mjs'
import { eligible } from './bank.mjs'
import { settings } from './agent.mjs'
import { protocol } from './tools.mjs'
import { checkText } from '../provider.mjs'
import { memorySnapshot } from '../../../pi-runtime/memory-prompt.mjs'
import { recallKey } from '../../../pi-runtime/evolution-eval.mjs'
import { pickWorkflow, roleFor, workflow, topicKeys } from '../../../pi-runtime/evolution-workflow.mjs'

export const freshTasks = [...freshChat, ...freshUI]
const previous = [...chatCases, ...otherCases, ...tasks]
const revision = ref => git('rev-parse', ref).trim()
const sources = ['4c3f79b', '23928a8', 'c5632ee', 'fe6e7a9', '21abef0', '2dc21cc', '9f8ac60', ...tasks.map(t => t.commit)]

async function learn(ref) {
  const before = snapshot(ref + '^')
  const after = snapshot(ref)
  const files = [...after.files.keys()].filter(p => after.files.get(p) !== before.files.get(p))
  const subject = git('show', '-s', '--format=%s', ref)
  const edited = files.map(roleFor)
  const subjects = topicKeys(subject)
  if (!subjects.length || (await typeErrors(after.files, before.files)).length) return
  const verified = ['typecheck']
  const fixture = tasks.find(t => t.commit === ref)
  if (fixture) {
    const { pre, post } = await reproduce(fixture)
    if (pre.success || !post.success) throw Error('Training fixture changed')
    verified.push('test')
  }
  // Historical Git does not record a user's search sequence. Infer layers from
  // the changed paths, never infer successful commands or expose the paths.
  const flow = workflow({ subjects, located: edited, edited, verified, multi: files.length > 1 })
  if (flow) return { ...flow, commit: after.commit }
}

async function bank() {
  const known = new Set([...previous.map(t => t.commit), ...sources].map(revision))
  const unique = new Set(freshTasks.map(t => revision(t.commit)))
  if (unique.size !== freshTasks.length || [...unique].some(r => known.has(r))) throw Error('Repeated target')
  const pool = []
  for (const source of new Set(sources)) {
    const note = await learn(source)
    if (note) pool.push(note)
  }
  return pool
}

async function prepare(task, systemPrompt, all) {
  const parent = revision(task.commit + '^')
  const pool = eligible(all, parent)
  const hit = pickWorkflow(pool, task.issue)
  const text = hit ? '\n\n早期项目经验（仅供参考）\n' + hit.text : ''
  checkText(task.issue + text)
  if (task.labels.length !== task.tests.length) throw Error('Missing test labels')
  const item = { task, parent, systemPrompt, text, source: hit?.item.commit, poolHash: recallKey(pool) }
  const audit = await preflight(item)
  const errors = await typeErrors(snapshot(task.commit).files, snapshot(parent).files)
  if (errors.length) throw Error('Historical type errors ' + task.id)
  return { ...item, audit: { ...audit, workflow: hit?.item, issue: task.issue, labels: task.labels } }
}

function fingerprint() {
  const names = ['agent', 'tools', 'sandbox', 'score', 'types', 'snapshot', 'fresh-plan', 'fresh-agent', 'fresh',
    '../../../pi-runtime/coding-feedback', '../../../pi-runtime/evolution-workflow']
  return recallKey(names.map(n => readFileSync(new URL(n + '.mjs', import.meta.url), 'utf8')))
}

export async function planFresh(ctx) {
  const memory = memorySnapshot(ctx.root, ctx.cwd, '').block
    .replace(/(?:[a-z]:[\\/]Users[\\/]|\/Users\/)[^\\/\s]+/ig, '~')
  checkText(memory)
  const pool = await bank()
  const items = []
  for (const task of freshTasks) items.push(await prepare(task, memory + '\n\n' + protocol, pool))
  const design = {
    version: 'workflow-v1', model: ctx.model, settings, implementation: fingerprint(),
    cases: items.map(x => x.audit), rounds: 2, arms: ['original', 'harness', 'experience'],
  }
  return { items, design, pool }
}
