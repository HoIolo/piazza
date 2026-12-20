import { run, verify } from './batch.mjs'
import { transport } from './agent.mjs'
import { scope } from '../provider.mjs'
const ctx = scope(...process.argv.slice(2))
try {
  if (process.argv[4]) await verify(ctx, process.argv[4])
  else await run(ctx, await transport(ctx))
} catch (e) {
  const safe = /^(MODEL_|Missing |Type|Static|Tool |Design |Input |Sensitive |Historical|Invalid|Regrade|Record )/.test(e.message)
  console.error(safe ? e.message.slice(0, 95) : 'Failed', e.stack?.split('\n')[1]?.split('/').at(-1))
  process.exitCode = 1
}
