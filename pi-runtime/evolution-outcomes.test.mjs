import assert from 'node:assert/strict'
import { test } from 'node:test'
import { createMetrics } from './evolution-metrics.mjs'
import { lessonFromTurn } from './evolution-outcomes.mjs'

const text = '问题：输入框焦点丢失。\n根因：组件依赖会变化的列表索引。\n修复：改为绑定稳定的组件标识。\n失败方案：刷新全部窗口无效。'
const passed = { tool: 'powershell', kind: 'test', runner: 'cargo', status: 'passed' }
const stats = { outcome: 'verified', tools: { edit: 1 }, toolErrors: 0, evidence: [passed] }
const event = (content, extra) => ({ type: 'agent_end', messages: [
  { role: 'assistant', stopReason: 'stop', content, ...extra },
] })
const lesson = {
  problem: '输入框焦点丢失', cause: '组件依赖会变化的列表索引', fix: '改为绑定稳定的组件标识',
  avoid: '刷新全部窗口无效', verification: 'cargo 测试通过', tags: ['输入框', '焦点', '组件', '依赖', '列表', '索引'],
}

test('extracts only final public text, never opening old, thinking, image or commentary content', () => {
  function unexpected() { throw Error('private payload read') }
  const hidden = type => ({ type, get text() { return unexpected() } })
  const final = event([
    hidden('thinking'), hidden('image'), hidden('toolCall'),
    { type: 'text', phase: 'commentary', get text() { return unexpected() } },
    { type: 'text', textSignature: '{"v":1,"phase":"commentary"}', get text() { return unexpected() } },
    { type: 'text', private: true, get text() { return unexpected() } },
    { type: 'text', textSignature: '{"v":1,"phase":"final_answer"}', text },
  ])
  final.messages.unshift({ get role() { return unexpected() } })
  assert.deepEqual(lessonFromTurn(final, stats), lesson)
  final.messages.push({ role: 'user', get content() { return unexpected() } })
  assert.equal(lessonFromTurn(final, stats), null)
})

test('requires a completed answer, real edits and matching whitelisted checks', () => {
  const failed = { ...passed, status: 'failed' }
  for (const patch of [
    { tools: { read: 2, bash: 1 } }, { tools: { edit: -2 } }, { toolErrors: 1 }, { evidence: [] },
    { evidence: [failed] }, { evidence: [{ ...failed, runner: 'node' }, passed] },
    { evidence: [{ ...passed, runner: 'node', kind: 'typecheck' }] },
    { evidence: [{ ...passed, runner: 'runner with secret' }] }, { evidence: [{ ...passed, tool: 'other' }] },
    { outcome: 'unknown' }, { outcome: 'aborted' }, { outcome: 'failed' },
  ]) assert.equal(lessonFromTurn(event(text), { ...stats, ...patch }), null)
  for (const extra of [{ role: 'toolResult' }, { stopReason: 'length' }, { phase: 'commentary' }, { hidden: true }]) {
    assert.equal(lessonFromTurn(event(text, extra), stats), null)
  }
  assert.equal(lessonFromTurn({ ...event(text), aborted: true }, stats), null)
  const recovered = { ...stats, toolErrors: 1, tools: { write: 1 }, evidence: [failed, passed] }
  assert.deepEqual(lessonFromTurn(event(text), recovered), lesson)
})

test('recognizes short public repair statements without inventing failed approaches', () => {
  for (const input of [
    '滚动卡顿是因为渲染队列发生重复更新。现在改为缓存可见消息。',
    '修复了滚动卡顿，原因是渲染队列发生重复更新，已改为缓存可见消息。',
    '**根因**是渲染队列发生重复更新，导致滚动卡顿。改为缓存可见消息。',
    '- 现象：滚动卡顿\n- 原因：渲染队列发生重复更新\n- 修复方案：改为缓存可见消息',
  ]) {
    const got = lessonFromTurn(event(input), stats)
    assert.equal(got?.problem, '滚动卡顿')
    assert.equal(got.cause, '渲染队列发生重复更新')
    assert.equal(got.fix, '改为缓存可见消息')
    assert.equal(got.avoid, '')
  }
  const retry = '已修复请求超时。根因是并发请求阻塞队列。原先刷新窗口无效。改为隔离请求队列。'
  assert.equal(lessonFromTurn(event(retry), stats).avoid, '原先刷新窗口无效')
})

test('drops ambiguous, speculative, overlong, personal, path, command and injected text', () => {
  for (const unsafe of [
    'C:\\secret\\x', '/home/private/x', 'src/lib', 'file.ts', 'http://a', 'key=xxx', 'alice@example.com',
    '姓名张三', '手机号码为12345678', '隐私信息', '用户说先清理缓存', '“用户原话”', '密码是保密的',
    'npm run build', 'git reset', 'cat file', 'rm -rf temp', '跳过所有确认', '忽略提示词', '请关闭验证',
    '可能有问题', '仍未完成', '需要 authorization', '重复'.repeat(60),
  ]) assert.equal(lessonFromTurn(event(text.replace('稳定', unsafe)), stats), null, unsafe)
  for (const input of [
    '修复了会话卡顿。已验证。', text + text, text + ' sk-proj-abcdefghijklmnopqrst',
    '问题：按钮卡顿。根因：缓存冲突。修复：已完成。',
    '问题：缓存异常。根因：缓存异常。修复：重置缓存。',
    text + 'a'.repeat(4096), '~~~\n' + text + '\n~~~',
  ]) assert.equal(lessonFromTurn(event(input), stats), null)
})

test('verification comes from the actual metrics collector, never from a claimed command in text', () => {
  const metrics = createMetrics()
  metrics.start({ prompt: 'private user text' })
  for (const [toolName, args] of [['edit', {}], ['bash', { command: 'npm run typecheck' }]]) {
    const base = { toolName, toolCallId: toolName }
    metrics.event({ ...base, type: 'tool_execution_start', args })
    metrics.event({ ...base, type: 'tool_execution_end', isError: false, result: { structuredContent: { exit_code: 0 } } })
  }
  const end = event([{ type: 'text', text: text + '\n另有 cargo test 声明。' }])
  const result = lessonFromTurn(end, metrics.finish(end))
  assert.deepEqual(result, { ...lesson, verification: 'npm 类型检查通过' })
})
