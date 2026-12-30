import test from 'node:test'
import assert from 'node:assert/strict'
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { readPastSessionByPath } from './memory-sessions.mjs'

function makeSessionFixture(t) {
  const root = mkdtempSync(join(tmpdir(), 'piazza-session-read-'))
  t.after(() => rmSync(root, { recursive: true, force: true }))
  const sessDir = join(root, 'sessions', 'proj-a')
  mkdirSync(sessDir, { recursive: true })
  const sessionFile = join(sessDir, 'demo.jsonl')
  const lines = [
    JSON.stringify({
      type: 'session',
      id: 'sess-1',
      cwd: 'C:\\Users\\admin\\Desktop',
      timestamp: '2026-12-30T10:00:00.000Z',
    }),
    JSON.stringify({
      type: 'message',
      id: 'u1',
      parentId: null,
      message: {
        role: 'user',
        content: [
          { type: 'text', text: '帮我检查 H3 加速工作流缺哪些模型' },
          { type: 'image', mimeType: 'image/png', data: 'AAAA'.repeat(200) },
        ],
      },
    }),
    JSON.stringify({
      type: 'message',
      id: 'a1',
      parentId: 'u1',
      message: { role: 'assistant', content: [{ type: 'text', text: '正在检查 ComfyUI 目录。' }] },
    }),
    // Abandoned branch that should NOT appear in active branch output
    JSON.stringify({
      type: 'message',
      id: 'u_abandoned',
      parentId: 'u1',
      message: { role: 'user', content: '被放弃的旧分支秘密内容' },
    }),
    // toolResult linking a1 -> a2 along the active branch
    JSON.stringify({
      type: 'message',
      id: 'tr1',
      parentId: 'a1',
      message: { role: 'toolResult', content: 'HUGE_TOOL_OUTPUT_SHOULD_SKIP' },
    }),
    JSON.stringify({
      type: 'message',
      id: 'a2',
      parentId: 'tr1',
      message: {
        role: 'assistant',
        content: '结论：缺少 INT8 ConvRot H3 主模型与 KJNodes 节点。',
      },
    }),
    JSON.stringify({
      type: 'session_info',
      id: 'info1',
      parentId: 'a2',
      name: '夸克网盘分享的 H3 加速效果检查',
    }),
  ]
  writeFileSync(sessionFile, lines.join('\n') + '\n', 'utf8')
  return { root, sessionFile }
}

test('readPastSessionByPath follows active branch, skips toolResult/images, and respects session_info title', (t) => {
  const { root, sessionFile } = makeSessionFixture(t)
  const res = readPastSessionByPath(root, sessionFile)
  assert.equal(res.ok, true)
  assert.equal(res.title, '夸克网盘分享的 H3 加速效果检查')
  assert.equal(res.totalTurns, 3)
  assert.match(res.text, /夸克网盘分享的 H3 加速效果检查/)
  assert.match(res.text, /帮我检查 H3 加速工作流缺哪些模型/)
  assert.match(res.text, /缺少 INT8 ConvRot H3 主模型与 KJNodes 节点/)
  assert.doesNotMatch(res.text, /被放弃的旧分支秘密内容/)
  assert.doesNotMatch(res.text, /HUGE_TOOL_OUTPUT_SHOULD_SKIP/)
  assert.doesNotMatch(res.text, /AAAAAAAA/)
})

test('readPastSessionByPath supports keyword query filtering inside the referenced session', (t) => {
  const { root, sessionFile } = makeSessionFixture(t)
  const res = readPastSessionByPath(root, sessionFile, { query: 'KJNodes' })
  assert.equal(res.ok, true)
  assert.match(res.text, /关键词「KJNodes」/)
  assert.match(res.text, /KJNodes 节点/)
})

test('readPastSessionByPath rejects files outside agentDir/sessions', (t) => {
  const { root } = makeSessionFixture(t)
  const outside = join(root, 'secret.jsonl')
  writeFileSync(outside, '{"type":"session"}\n', 'utf8')
  const res = readPastSessionByPath(root, outside)
  assert.equal(res.ok, false)
  assert.match(res.text, /不在本地会话目录内/)
})
