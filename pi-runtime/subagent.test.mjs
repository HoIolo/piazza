import test from 'node:test'
import assert from 'node:assert/strict'
import {
  normalizeRole,
  resolveSubagentModel,
  roleToolNames,
  sanitizeSubagentDetails,
  summarizeChildTool,
} from './subagent.mjs'

test('normalizeRole defaults safely and preserves known roles', () => {
  assert.equal(normalizeRole('explore'), 'explore')
  assert.equal(normalizeRole('worker'), 'worker')
  assert.equal(normalizeRole('REVIEW'), 'review')
  assert.equal(normalizeRole('unknown'), 'explore')
  assert.equal(normalizeRole(undefined), 'explore')
})

test('roleToolNames enforces read-only tools for explore/review and adapts shell for worker', () => {
  assert.deepEqual(roleToolNames('explore', ['bash', 'edit']), ['read', 'grep', 'find', 'ls'])
  assert.deepEqual(roleToolNames('review', ['powershell', 'edit']), ['read', 'grep', 'find', 'ls'])
  assert.deepEqual(roleToolNames('worker', ['read', 'bash']), ['read', 'grep', 'find', 'ls', 'edit', 'write', 'bash'])
  assert.deepEqual(roleToolNames('worker', ['read', 'powershell']), ['read', 'grep', 'find', 'ls', 'edit', 'write', 'powershell'])
})

test('summarizeChildTool extracts concise target strings', () => {
  assert.equal(summarizeChildTool('read', { path: 'src-native/src/app.rs' }), 'src-native/src/app.rs')
  assert.equal(summarizeChildTool('bash', { command: 'cargo  test\n  --lib' }), 'cargo test --lib')
  assert.equal(summarizeChildTool('grep', { pattern: 'spawn_subagent' }), 'spawn_subagent')
})

test('resolveSubagentModel supports explicit provider/id, bare id, and parent fallback', () => {
  const models = [
    { provider: 'magpie', id: 'deepseek-flash', name: 'DeepSeek Flash' },
    { provider: 'anthropic', id: 'claude-sonnet-4', name: 'Sonnet 4' },
  ]
  const runtime = {
    getModel: (p, id) => models.find((m) => m.provider === p && m.id === id),
    getModels: () => models,
  }
  const parent = { model: models[0] }
  assert.equal(resolveSubagentModel(runtime, parent, undefined), models[0])
  assert.equal(resolveSubagentModel(runtime, parent, 'anthropic/claude-sonnet-4'), models[1])
  assert.equal(resolveSubagentModel(runtime, parent, 'Sonnet 4'), models[1])
  assert.equal(resolveSubagentModel(runtime, parent, 'missing/model'), models[0])
})

test('sanitizeSubagentDetails bounds steps and normalizes status', () => {
  const manySteps = Array.from({ length: 45 }, (_, i) => ({
    tool: 'read',
    summary: `file_${i}.rs`,
    running: false,
    isError: false,
    durationMs: 120.4,
  }))
  const out = sanitizeSubagentDetails({
    title: '排查路由',
    role: 'worker',
    status: 'invalid-status',
    durationMs: 2450.7,
    tokens: 3200,
    stepCount: 45,
    steps: manySteps,
    summary: '完成检查',
  })
  assert.equal(out.title, '排查路由')
  assert.equal(out.role, 'worker')
  assert.equal(out.status, 'done')
  assert.equal(out.durationMs, 2451)
  assert.equal(out.steps.length, 32)
  assert.equal(out.steps[0].summary, 'file_13.rs')
  assert.equal(out.steps[31].durationMs, 120)
})
