import { payload } from './observe.mjs'

// Explicit, bounded JSON slots live only for the lifetime of this MCP connection.
// No Node globals, executable bindings or native handles cross the QuickJS boundary.
export function scriptRunner(call) {
  const slots = new Map()
  return async function run({ window_id, state_key, reset_state, ...args }, signal) {
    if (reset_state) slots.clear()
    if (state_key !== undefined) {
      if (typeof state_key !== 'string' || !/^[a-zA-Z0-9_-]{1,40}$/.test(state_key)) {
        throw Error('Invalid state_key')
      }
      if (!slots.has(state_key) && slots.size >= 16) throw Error('State full; reset before continuing')
      const saved = slots.get(state_key) ?? 'null'
      args.script = `const piazzaState=JSON.parse(${JSON.stringify(saved)}); ${args.script}`
    }
    const result = await call('run_script', args, { window_id, signal })
    if (result.isError) return result
    const data = payload(result)
    if (data.ok && data.calls?.length > 1 && data.calls.every(c => c.ok)) {
      const log = result.text?.lastIndexOf('\ncalls:\n')
      if (log > 0) result.text = result.text.slice(0, log)
    }
    if (state_key) {
      const value = JSON.stringify(data.value ?? null)
      if (data.ok && !data.truncated && Buffer.byteLength(value) <= 16384) {
        slots.set(state_key, value)
      } else {
        result.text += '\nState not saved. Return a JSON value up to 16 KiB.'
      }
    }
    return result
  }
}
