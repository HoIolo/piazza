import { cases } from './evolution-cases.mjs'
import { pairedStats, recallKey } from './evolution-eval.mjs'
import { parseRepair } from './evolution-expression.mjs'

export const BENCH_VERSION = 'piazza-js-repair-v1'
export const BENCH_CASES = cases.length
const instructions = [
  '修复下面 JavaScript 函数的返回表达式。只输出表达式本身，不要函数体、变量声明、注释或说明。',
  '只能使用参数名、十进制数字、true、false、括号、+ - * / %、比较 < <= > >= === !==、! && ||、三元运算符。',
  '还可使用 Math.abs、Math.floor、Math.ceil、Math.round、Math.trunc、Math.min、Math.max。最多 128 个词法单元、512 个字符。',
].join('\n')
export const BENCH_HASH = recallKey({ version: BENCH_VERSION, instructions, cases })

function grade(task, text) {
  const failedTests = []
  let expression
  try {
    expression = parseRepair(text, task.params)
  } catch (error) {
    if (!(error instanceof SyntaxError)) throw error
  }
  for (const [index, test] of task.tests.entries()) {
    if (!expression || expression(test.slice(0, -1)) !== test.at(-1)) failedTests.push(index + 1)
  }
  return {
    validExpression: Boolean(expression),
    passed: task.tests.length - failedTests.length,
    failedTests,
    success: failedTests.length === 0,
  }
}

async function measure(task, prompt, arm, systemPrompt, complete) {
  const start = performance.now()
  const response = await complete({ prompt, systemPrompt, caseId: task.caseId, arm })
  const durationMs = Math.round(performance.now() - start)
  const { text, tokens } = response ?? {}
  if (typeof text !== 'string' || !Number.isSafeInteger(tokens) || tokens < 0) {
    throw new TypeError('Expected text and token usage for ' + task.caseId + '/' + arm)
  }
  const result = grade(task, text)
  return {
    metrics: { success: result.success, toolCalls: 0, corrections: 0, durationMs, tokens },
    trace: { ...result, responseHash: recallKey(text), contextHash: recallKey(systemPrompt) },
  }
}

function planCase(task, index, ctx, prompt) {
  if (typeof ctx?.baseline !== 'string' || typeof ctx.trial !== 'string') {
    throw new TypeError('Expected separate baseline and trial contexts')
  }
  const { caseId, tests } = task
  return {
    caseId,
    promptHash: recallKey(prompt),
    testHash: recallKey(tests),
    testCount: tests.length,
    trialEntries: Array.isArray(ctx.trialEntries) ? ctx.trialEntries : [],
    order: index % 2 === 0 ? ['baseline', 'trial'] : ['trial', 'baseline'],
  }
}

function createEvidence(caseLimit) {
  if (!Number.isInteger(caseLimit) || caseLimit < 1 || caseLimit > BENCH_CASES) {
    throw new RangeError('Invalid benchmark case limit')
  }
  return { version: BENCH_VERSION, suiteHash: BENCH_HASH, total: caseLimit, skipped: 0, cases: [] }
}

// A changed context without the candidates warrants its own observation.
// Rotate among the three positions using only actually matched cases.
function scheduleControl(ctx, trace, result) {
  if (typeof ctx.control !== 'string') return
  result.controls ??= []
  if (ctx.control !== ctx.trial) trace.order.splice(result.controls.length % 3, 0, 'control')
}

async function measureArms(task, prompt, trace, ctx, complete, signal) {
  const arms = {}
  for (const arm of trace.order) {
    signal?.throwIfAborted()
    const { metrics, trace: observed } = await measure(task, prompt, arm, ctx[arm], complete)
    arms[arm] = metrics
    trace[arm] = observed
  }
  return arms
}

// Each invocation of complete must use a fresh message list, the same model and
// settings, and no tools. No outputs or grading details are fed to the next call.
export async function runBench({
  complete, contexts, signal, caseLimit = BENCH_CASES, skipIdentical = true,
}) {
  const evidence = createEvidence(caseLimit)
  const pairs = []
  const extra = {}
  for (const task of cases.slice(0, caseLimit)) {
    signal?.throwIfAborted()
    const code = 'function solve(' + task.params.join(', ') + ') { return ' + task.broken + '; }'
    const query = task.spec + '\n' + code
    const prompt = query + '\n' + instructions
    const ctx = await contexts(query, prompt)
    const trace = planCase(task, pairs.length, ctx, prompt)
    scheduleControl(ctx, trace, extra)
    if (skipIdentical && ctx.baseline === ctx.trial) {
      evidence.skipped++
      evidence.cases.push({ ...trace, order: [], skipped: 'identical_context' })
      continue
    }
    const { control, ...metrics } = await measureArms(task, prompt, trace, ctx, complete, signal)
    const { caseId } = task
    pairs.push({ caseId, ...metrics })
    if (control) extra.controls.push({ caseId, baseline: control, trial: metrics.trial })
    evidence.cases.push(trace)
  }
  return { pairs, stats: pairedStats(pairs), evidence, ...extra }
}
