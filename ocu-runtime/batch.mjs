import { setTimeout as delay } from 'node:timers/promises'
import { observation, payload } from './observe.mjs'

const actions = new Set([
  'click', 'double_click', 'right_click', 'set_value', 'type_text', 'press_key',
  'hotkey', 'scroll', 'drag', 'move_cursor',
])

function normalize(step) {
  if (!step || typeof step !== 'object') throw Error('Invalid step')
  const tool = step.tool ?? Object.keys(step).find(k => actions.has(k))
  if (!tool && (step.wait_for || step.expect)) return step
  if (!actions.has(tool)) throw Error('Invalid batch action')
  if (step.tool) return step
  const { [tool]: args, ...rest } = step
  return { ...rest, tool, args }
}

function validate(args) {
  if (!Array.isArray(args.steps) || args.steps.length < 1 || args.steps.length > 64) {
    throw Error('Supply 1–64 steps')
  }
  if (args.delay_ms !== undefined &&
      (!Number.isInteger(args.delay_ms) || args.delay_ms < 0 || args.delay_ms > 2000)) {
    throw Error('Invalid delay_ms')
  }
  if (args.observe != null && (typeof args.observe !== 'object' || Array.isArray(args.observe))) {
    throw Error('observe must be an object')
  }
  return args.steps.map(normalize)
}

function finalRead(args, last, mode) {
  if (args.observe) return observation(args.observe, mode)
  if (args.skip_observation || last.expect?.length || !last.tool) return
  return observation({}, mode)
}

function summary(result, count, total, failed, unchecked) {
  if (total === 1) return { ...result, isError: failed }
  const prefix = failed
    ? `Step ${count}/${total} failed. ${count - 1} prior steps OK, ${total - count} not run. Check state before retrying.`
    : `run_steps: ${total}/${total} steps OK.`
  const warning = unchecked ? ` ${unchecked} action(s) sent without effect verification.` : ''
  const detail = result.text?.replace(/^run_steps: [^\n]*\n/, '').replace(/^1\. /, count + '. ')
  return { ...result, isError: failed, text: prefix + warning + '\n' + (detail || result.errorCode || '') }
}

// Carry an explicit target to later steps. Keep app selectors dynamic so a newly
// opened dialog can be selected. Never combine a new app with an old window ID.
function inheritTarget(base, args) {
  const keys = ['pid', 'window_id', 'app', 'window']
  if (!args || !keys.some(k => args[k] != null)) return
  for (const key of keys) delete base[key]
  for (const key of keys) if (args[key] != null) base[key] = args[key]
}

// One model call. Use the native step validator and wait/expect semantics for each
// operation so the preview follows actual work even when a step blocks or fails.
export async function batch(args, mode, call, signal) {
  const steps = validate(args)
  const { mode: _, observe, skip_observation, delay_ms, ...base } = args
  const end = finalRead(args, steps.at(-1), mode)
  signal = AbortSignal.any([signal, AbortSignal.timeout(60000)])
  let unchecked = 0
  for (const [index, step] of steps.entries()) {
    if (index && delay_ms) await delay(delay_ms, undefined, { signal })
    signal.throwIfAborted()
    inheritTarget(base, step.args)
    const request = { ...base, steps: [step] }
    if (index === steps.length - 1 && end) request.observe = end
    let result
    try {
      result = await call('run_steps', request, { index: index + 1, total: steps.length, signal })
    } catch (error) {
      throw Error(`Step ${index + 1}/${steps.length} interrupted; verify before retrying. ${error.message}`)
    }
    const data = payload(result)
    const item = data.steps?.[0]
    const failed = Boolean(result.isError || data.ok === false || data.failed_step != null || item?.ok === false)
    if (!step.expect?.length && /effect not verified/i.test(item?.message)) unchecked++
    if (failed || index === steps.length - 1) {
      return summary(result, index + 1, steps.length, failed, unchecked)
    }
  }
}
