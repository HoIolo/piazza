import assert from 'node:assert/strict'
import test from 'node:test'
import { applySavedContextWindow, installContextPolicy } from './context-window.mjs'

function fixture() {
  const settings = { modelContextWindows: { 'other/a': 500000 }, compaction: { modelOverrides: {} } }
  const manager = {
    getSettings: () => settings,
    getCompactionReserveTokens: () => 100000,
  }
  const listeners = new Set()
  const session = {
    agent: { state: { model: { provider: 'openai', id: 'sol', contextWindow: 272000 } } },
    get model() { return this.agent.state.model },
    subscribe(fn) { listeners.add(fn); return () => listeners.delete(fn) },
    async _checkCompaction() {
      for (const fn of listeners) fn({ type: 'compaction_end', errorMessage: 'Summarization failed: flagged for possible cybersecurity risk' })
      return true
    },
  }
  installContextPolicy(session, manager)
  return { settings, manager, session, listeners }
}

test('legacy reserve is bounded per model without mutating explicit overrides', () => {
  const { settings, manager, session } = fixture()
  assert.equal(manager.getCompactionReserveTokens(session.model), 54400)
  settings.compaction.modelOverrides['openai/sol'] = { reserveTokens: 100000 }
  assert.equal(manager.getCompactionReserveTokens(session.model), 100000)
})

test('249837 tokens: output stop below 400k skips recovery only on the 500k model', async () => {
  const { settings, manager, session } = fixture()
  const msg = { provider: 'openai', model: 'sol', stopReason: 'length',
    rawStopReason: 'incomplete.max_output_tokens', usage: { totalTokens: 249837, output: 16 } }
  assert.equal(await session._checkCompaction(msg), true)
  settings.modelContextWindows['openai/sol'] = 500000
  applySavedContextWindow(session, manager)
  assert.equal(session.model.contextWindow - manager.getCompactionReserveTokens(session.model), 400000)
  assert.equal(await session._checkCompaction(msg), false)
  assert.equal(await session._checkCompaction({ ...msg, stopReason: 'error' }), true)
  assert.equal(await session._checkCompaction({ ...msg, usage: { totalTokens: 400001, output: 16 } }), true)
})

test('failed preflight summary stops submission and releases listener', async () => {
  const { session, listeners } = fixture()
  await assert.rejects(session._checkCompaction({}, false), { message: "Summarization failed: flagged for possible cybersecurity risk" })
  assert.equal(listeners.size, 0)
})
