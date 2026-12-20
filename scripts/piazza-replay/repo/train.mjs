import { scope, connect } from '../provider.mjs'
import { train } from './bank.mjs'
const ctx = scope(...process.argv.slice(2))
try { await train(ctx, await connect(ctx, true)) }
catch (e) {
  console.error(/^(MODEL_|Sensitive )/.test(e.message) ? e.message : 'Learning failed')
  process.exitCode = 1
}
