import { test } from 'node:test'
import assert from 'node:assert/strict'
import { BENCH_CASES, BENCH_HASH, BENCH_VERSION, runBench } from './evolution-bench.mjs'
import { cases } from './evolution-cases.mjs'
import { parseRepair } from './evolution-expression.mjs'
import { recallKey } from './evolution-eval.mjs'

// This oracle lives outside the distributed runner. No model or network is used.
const repairs = {
  wrap: 'count === 0 ? -1 : (index % count + count) % count',
  paging: 'Math.max(0, Math.ceil(total/size)-1)*size',
  overlap: 'Math.max(0, Math.min(b,d) - Math.max(a,c))',
  bill: 'Math.min(Math.max(0,Math.ceil((minutes-free)/60)*rate),cap || minutes*rate)',
  window: 'start > end ? hour >= start || hour < end : hour >= start && hour < end',
  bounce: 'count === 1 ? 0 : count-1-Math.abs(step % (2*count-2) - (count-1))',
  center: 'Math.max(1, Math.min(page - Math.floor((width-1)/2), total-width+1))',
  budget: 'Math.max(0, Math.floor((limit-spent-reserved)/block))*block',
  leap: 'year%400===0 || year%4===0 && year%100!==0',
  round: 'value<0 ? -Math.round(-value) : Math.round(value)',
  version: 'major > requiredMajor || major === requiredMajor && minor >= requiredMinor',
  hit: 'y<header || y+scroll-header >= height*count ? -1 : Math.floor((y+scroll-header)/height)',
  fit: 'Math.floor(Math.min(w,maxW,w*maxH/h))',
  clamp: 'Math.min(Math.max(a,b),Math.max(Math.min(a,b),value))',
  business: 'Math.floor(days/7)*5+Math.min(days%7,Math.max(0,5-weekday))+Math.max(0,weekday+days%7-7)',
  angle: '((to-from+180)%360+360)%360-180',
}
const contexts = () => ({ baseline: 'legacy-context', trial: 'new-context', trialEntries: ['digest'] })

test('independent paired repair tasks distinguish known defects from tested fixes', async () => {
  const requests = []
  const complete = async (input) => {
    requests.push(input)
    const item = cases.find((c) => c.caseId === input.caseId)
    assert.ok(input.prompt.includes(item.spec))
    assert.ok(input.prompt.includes(item.broken))
    assert.ok(!input.prompt.includes(JSON.stringify(item.tests)))
    assert.equal(input.systemPrompt, contexts()[input.arm])
    const text = input.arm === 'trial' ? repairs[input.caseId] : item.broken
    return { text, tokens: 80 }
  }
  const { evidence, pairs, stats } = await runBench({ contexts, complete })
  assert.equal(evidence.version, BENCH_VERSION)
  assert.equal(evidence.suiteHash, BENCH_HASH)
  assert.equal(pairs.length, BENCH_CASES)
  assert.equal(new Set(pairs.map((p) => p.caseId)).size, 16)
  assert.equal(requests.length, 2 * BENCH_CASES)
  for (const [i, trace] of evidence.cases.entries()) {
    const { caseId, baseline, trial } = trace
    assert.equal(requests[2 * i].prompt, requests[2 * i + 1].prompt)
    assert.equal(requests[2 * i].arm, i % 2 === 0 ? 'baseline' : 'trial')
    assert.ok(!baseline.success, caseId)
    assert.ok(trial.success, caseId + ' failed tests ' + trial.failedTests)
    assert.equal(trial.responseHash, recallKey(repairs[caseId]))
    assert.equal(trial.passed, trace.testCount)
    assert.ok(trace.testCount >= 6)
    assert.deepEqual(trace.trialEntries, ['digest'])
    assert.ok(!JSON.stringify(evidence).includes(repairs[caseId]))
  }
  assert.equal(stats.netGain, 16)
  assert.ok(stats.significantGain)
  assert.ok(!JSON.stringify(evidence).includes('legacy-context'))
})

test('only the fixed primitive expression grammar can be interpreted', () => {
  const invalid = [
    'process.exit()', 'globalThis', '({}).constructor', 'x.constructor', '__proto__',
    'Math.constructor("throw 42")()', 'Math.random()', 'Math.floor(1,2)', 'x[0]',
    'require("node:fs")', 'fetch("https://example.com")', 'eval(0)', '1;throw 1',
    'while(true){}', 'new Array(1e9)', '1'.repeat(513), '- '.repeat(150) + '1',
    'x = 2', 'x++', '0 ? 1', '1 +', '(1', '1 2', 'x || unknown', '1/2/* hidden */',
  ]
  for (const text of invalid) assert.throws(() => parseRepair(text, ['x']), SyntaxError, text)
  assert.equal(parseRepair('```js\nreturn 2 + x * 3;\n```', ['x'])([2]), 8)
  assert.equal(parseRepair('x ? 2 : 3 ? 4 : 5', ['x'])([0]), 4)
  assert.equal(parseRepair('!x && Math.trunc(-2.5) === -2', ['x'])([0]), true)
})

test('untrusted answers remain unexecuted and their text stays out of the report', async () => {
  const complete = async () => ({ text: 'throw new Error("private")', tokens: 10 })
  const out = await runBench({ complete, contexts, caseLimit: 1 })
  assert.equal(out.evidence.cases[0].trial.validExpression, false)
  assert.equal(out.pairs[0].trial.success, false)
  assert.ok(!JSON.stringify(out).includes('private'))
})

test('skips identical contexts, limits spending, rejects bad usage and aborted calls', async () => {
  const equal = () => ({ baseline: '', trial: '' })
  let calls = 0
  const complete = async () => {
    calls++
    return { text: '1', tokens: 100 }
  }
  const out = await runBench({ complete, contexts: equal })
  assert.equal(calls, 0)
  assert.equal(out.evidence.skipped, 16)
  assert.equal(out.stats.count, 0)
  await runBench({ complete, contexts: equal, skipIdentical: false, caseLimit: 2 })
  assert.equal(calls, 4)
  await assert.rejects(runBench({ complete, contexts, caseLimit: 17 }), RangeError)
  await assert.rejects(runBench({ complete, contexts, signal: AbortSignal.abort() }), /abort/i)
  await assert.rejects(runBench({ complete, contexts: () => ({}) }), TypeError)
  await assert.rejects(runBench({ complete: async () => ({ text: '0' }), contexts }), TypeError)
  assert.equal(calls, 4)
})

test('only changed candidate contexts trigger a control, rotating position and reusing each trial', async () => {
  const calls = []
  let index = 0
  const source = (query, prompt) => {
    assert.ok(prompt.startsWith(query))
    assert.ok(prompt.slice(query.length).includes('JavaScript'))
    const control = ['without', 'new-context', 'without', undefined, 'without'][index++]
    return { ...contexts(), control }
  }
  const complete = async ({ caseId, arm, systemPrompt }) => {
    calls.push([caseId, arm])
    if (arm === 'control') assert.equal(systemPrompt, 'without')
    const text = arm === 'trial' ? repairs[caseId] : cases.find(c => c.caseId === caseId).broken
    return { text, tokens: arm === 'control' ? 30 : 40 }
  }
  const { pairs, controls, evidence } = await runBench({ contexts: source, complete, caseLimit: 5 })
  assert.equal(calls.length, 13)
  assert.equal(pairs.length, 5)
  assert.deepEqual(evidence.cases.map(c => c.order.indexOf('control')), [0, -1, 1, -1, 2])
  assert.equal(controls.length, 3)
  controls.forEach((p, i) => {
    const trace = evidence.cases[i * 2]
    assert.equal(trace.control.contextHash, recallKey('without'))
    assert.equal(trace.caseId, p.caseId)
    assert.equal(p.baseline.tokens, 30)
    assert.equal(p.baseline.success, false)
    assert.equal(p.trial.success, true)
    assert.equal(p.trial, pairs[i * 2].trial)
    assert.ok(!('control' in pairs[i * 2]))
    assert.deepEqual(calls.filter(c => c[0] === p.caseId).map(c => c[1]), trace.order)
  })
  assert.ok(!JSON.stringify(evidence).includes('without'))
})

test('no control is added to legacy results and unchanged controls cost no calls', async () => {
  let calls = 0
  const complete = async () => ({ text: '0', tokens: ++calls })
  const legacy = await runBench({ contexts, complete, caseLimit: 1 })
  assert.ok(!('controls' in legacy))
  const same = () => ({ ...contexts(), control: 'new-context' })
  const result = await runBench({ contexts: same, complete, caseLimit: 1 })
  assert.deepEqual(result.controls, [])
  assert.ok(!('control' in result.evidence.cases[0]))
  assert.equal(calls, 4)
})
