import { join } from 'node:path'
import { recallKey } from '../../../pi-runtime/evolution-eval.mjs'
import { renderLesson } from '../../../pi-runtime/evolution-lessons.mjs'
import { readJSON, saveJSON } from '../../../pi-runtime/evolution-storage.mjs'
import { scope } from '../provider.mjs'
import { history } from './bank.mjs'
import { tasks } from './cases.mjs'

// Store earlier Git notes only. Never learn from benchmark attempts or outcomes.
const ctx = scope(...process.argv.slice(2))
const prior = readJSON(join(ctx.dir, 'replay', 'lessons-' + ctx.model + '.json'))
const seen = new Set(prior.lessons.map(renderLesson))
const pool = history(ctx, tasks)
const lessons = pool.filter(item => {
  const text = renderLesson(item)
  if (!text || seen.has(text)) return false
  seen.add(text)
  return true
})
const target = join(ctx.dir, 'repo-replay', 'lessons-' + ctx.model + '.json')
const record = { model: ctx.model, digest: recallKey(lessons), lessons }
saveJSON(target, record)
if (recallKey(readJSON(target)) !== recallKey(record)) throw Error('Failed to write local catalog')
console.log('Saved', lessons.length, 'supplemental Git notes for shadow lookup')
