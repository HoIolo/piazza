import { scope } from '../provider.mjs'
import { inputs, preflight } from './cases.mjs'
for (const item of inputs(scope(...process.argv.slice(2)))) {
  const { id, prior, source, kind, reasons, pre, post, files } = await preflight(item)
  console.log(id, files, pre.passed, '->', post.passed, prior?.slice(0, 7), '->', source?.slice(0, 7), kind, reasons)
}
