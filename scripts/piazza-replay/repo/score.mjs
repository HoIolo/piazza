import { typeErrors } from './types.mjs'
import { judge } from './sandbox.mjs'
import { snapshot } from './snapshot.mjs'
import { recallKey } from '../../../pi-runtime/evolution-eval.mjs'

function filesOf(trace) {
  const reads = new Set()
  for (const step of trace) {
    for (const x of step.actions) if (x.op === 'read') reads.add(x.path)
  }
  return reads
}

export async function score(task, audit, diff, trace) {
  const original = snapshot(audit.parent).files
  const patched = new Map(original)
  for (const [name, text] of diff) patched.set(name, text)
  const prior = snapshot(audit.commit).files
  const reference = [...original.keys()].filter(path => prior.get(path) !== original.get(path))
  const reads = filesOf(trace)
  const paths = diff.map(([path]) => path)
  const edited = paths.filter(p => reference.includes(p))
  const errors = await typeErrors(patched, original)
  let result
  try { result = await judge(task, patched) } catch (e) {
    if (!/^Syntax error in/.test(e.message)) throw e
    result = { passed: 0, total: task.tests.length, failedTests: task.tests.map((_, i) => i + 1), success: false }
  }
  const regressions = result.failedTests.filter(n => !audit.pre.failedTests.includes(n))
  return {
    ...result, success: result.success && !errors.length,
    errors, regressions, paths, edited, located: reference.filter(p => reads.has(p)), patchHash: recallKey(diff),
    reference, completed: trace.at(-1).done,
  }
}
