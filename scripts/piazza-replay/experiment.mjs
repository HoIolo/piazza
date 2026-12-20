import { join } from 'node:path'
import { randomUUID } from 'node:crypto'
import { renameSync } from 'node:fs'
import { recallKey } from '../../pi-runtime/evolution-eval.mjs'
import { readJSON, saveJSON } from '../../pi-runtime/evolution-storage.mjs'
import { containsSensitiveSecret } from '../../pi-runtime/memory-store.mjs'
import { grade, normalizeAnswer } from './judge.mjs'
import { report } from './report.mjs'

function fresh(config, items) {
  return {
    ...config, at: Date.now(), nonce: randomUUID(),
    cases: items.map(({ audit }) => ({ ...audit, attempts: [] })),
  }
}

function schedule(run) {
  const jobs = []
  for (let round = 1; round <= run.rounds; round++) {
    for (const [index, item] of run.cases.entries()) {
      const order = (round + index) % 2 ? ['baseline', 'trial'] : ['trial', 'baseline']
      if (!item.attempts[round - 1]) item.attempts.push({ round, order })
      jobs.push({ index, attempt: item.attempts[round - 1] })
    }
  }
  return jobs
}

function validatePlan(run, config, items) {
  const { cases, at, nonce, ...prior } = run
  if (!at || !nonce || recallKey(config) !== recallKey(prior)) throw new Error('Frozen config differs')
  const audits = cases.map(({ attempts, ...audit }) => audit)
  if (recallKey(audits) !== recallKey(items.map(x => x.audit))) throw new Error('Frozen cases differ')
}

function safeSource(text) {
  const answer = normalizeAnswer(text)
  if (containsSensitiveSecret(answer) || /<piazza-memory>|[a-z]:[\\/]Users[\\/]/i.test(answer)) {
    throw new Error('Sensitive reply blocked')
  }
  return answer
}

async function observe(item, arm, send, limit) {
  const input = item.request[arm]
  const contextHash = recallKey(input)
  if (contextHash !== item.audit[arm + 'Hash']) throw new Error('Request changed')
  const { text, ...usage } = await send(input, limit)
  const answer = safeSource(text)
  const scores = await grade(item.task, answer)
  return { ...scores, ...usage, contextHash, responseHash: recallKey(answer), answer }
}

// Run paired requests serially per problem. Up to five different problems can be in
// flight. Persist each arm before continuing; transport failures are not grades.
export async function conduct(dir, plan, send, onProgress = () => {}) {
  const { config, items } = plan
  const pending = join(dir, 'pending-' + recallKey(config) + '.json')
  const run = readJSON(pending) ?? fresh(config, items)
  validatePlan(run, config, items)
  const jobs = schedule(run)
  saveJSON(pending, run)
  let failure
  async function worker() {
    while (jobs.length && !failure) {
      const { index, attempt } = jobs.shift()
      for (const arm of attempt.order) {
        if (attempt[arm] || failure) continue
        try {
          attempt[arm] = await observe(items[index], arm, retryTransport(send, attempt, arm), config.settings.maxTokens)
          saveJSON(pending, run)
          onProgress(index, attempt.round, arm)
        } catch (err) { failure = err }
      }
    }
  }
  await Promise.all(Array.from({ length: 5 }, worker))
  if (failure) throw failure
  const id = recallKey(run)
  const record = { id, ...run }
  report(record)
  saveJSON(pending, record)
  renameSync(pending, join(dir, id + '.json'))
  return record
}

function retryTransport(send, attempt, arm) {
  return async (...args) => {
    try { return await send(...args) } catch (error) {
      if (!/^MODEL_INCOMPLETE_(timeout|error|aborted|429|5\d\d)$/.test(error.message)) throw error
      attempt.retries = { ...attempt.retries, [arm]: error.message }
      return send(...args)
    }
  }
}

async function checkAnswer(sample, task, hash) {
  if (sample.contextHash !== hash) throw new Error('Context drift')
  if (sample.responseHash !== recallKey(sample.answer)) throw new Error('Answer drift')
  const result = await grade(task, sample.answer)
  if (recallKey(result.failedTests) !== recallKey(sample.failedTests) || result.passed !== sample.passed) {
    throw new Error('Score drift')
  }
}

export async function regrade(run, items) {
  const { id, ...rest } = run
  if (id !== recallKey(rest) || run.cases.length !== items.length) throw new Error('Record mismatch')
  report(run)
  let checked = 0
  for (const [index, row] of run.cases.entries()) {
    const { task, audit } = items[index]
    if (row.testHash !== audit.testHash || row.commit !== audit.commit) throw new Error('Task mismatch')
    for (const round of row.attempts) {
      for (const arm of ['baseline', 'trial']) {
        await checkAnswer(round[arm], task, audit[arm + 'Hash'])
        checked++
      }
    }
  }
  return checked
}
