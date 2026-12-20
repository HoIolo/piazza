import { chatBugs } from './fixtures-chat.mjs'
import { rpcBugs } from './fixtures-rpc.mjs'
import { scrollBugs } from './fixtures-scroll.mjs'
import { echoBugs } from './fixtures-echo.mjs'
import { eligible, history } from './bank.mjs'
import { reproduce } from './sandbox.mjs'
import { snapshot } from './snapshot.mjs'
import { git } from '../fixture.mjs'
import { checkText } from '../provider.mjs'
import { memorySnapshot } from '../../../pi-runtime/memory-prompt.mjs'
import { recallKey } from '../../../pi-runtime/evolution-eval.mjs'
import { pickLesson, pickLessonV2 } from '../../../pi-runtime/evolution-lessons.mjs'
import { protocol } from './tools.mjs'

export const tasks = [...echoBugs, ...scrollBugs, ...chatBugs, ...rpcBugs]

export function inputs(ctx) {
  const system = memorySnapshot(ctx.root, ctx.cwd, '').block
    .replace(/(?:[a-z]:[\\/]Users[\\/]|\/Users\/)[^\\/\s]+/ig, '~')
  checkText(system)
  const lessons = history(ctx, tasks)
  return tasks.map(task => {
    const parent = git('rev-parse', task.commit + '^').trim()
    const pool = eligible(lessons, parent)
    const hit = pickLesson(pool, task.issue)
    const old = pickLessonV2(pool, task.issue)
    const text = hit ? '\n\n历史经验（仅供参考，需核实适用性）\n' + hit.text : ''
    checkText(task.issue + text)
    return {
      task, parent, systemPrompt: system + '\n\n' + protocol, text, poolHash: recallKey(pool),
      prior: old?.item.commit, source: hit?.item.commit, kind: hit?.kind, reasons: hit?.reasons,
    }
  })
}

export async function preflight(item) {
  const { task, parent, systemPrompt, text, poolHash, prior, source, kind, reasons } = item
  const { before, after, pre, post } = await reproduce(task)
  if (before.commit !== parent || pre.success || !post.success) throw Error('Historical test failed ' + task.id)
  return {
    id: task.id, title: task.title, commit: after.commit, parent, source, kind, prior, reasons, poolHash,
    ordinary: recallKey([systemPrompt, task.issue]), augmented: recallKey([systemPrompt, task.issue + text]),
    files: before.files.size, tests: recallKey([task.setup, task.tests]), pre, post,
  }
}

export function workspace(item) {
  return snapshot(item.parent).files
}
