import assert from 'node:assert/strict'
import test from 'node:test'
import { validateShellCommand } from './orchestration-tools.mjs'
import {
  extractStructuredJson,
  readReplyPrefix,
  repairJson,
  resolveRouterReasoning,
  routeMessage,
  salvageReplyObject,
} from './orchestration-router.mjs'

test('validateShellCommand enforces ReadOnly vs IsolatedEdit Mandate guardrails', () => {
  // Read-only allows real system/disk/git inspection commands
  assert.ok(validateShellCommand('Get-PSDrive C | Select-Object Used,Free', { writable: false }))
  assert.ok(validateShellCommand('Get-ChildItem C:\\ -Force -ErrorAction SilentlyContinue 2>&1', { writable: false }))
  assert.ok(validateShellCommand('git status && git log -n 5 --oneline', { writable: false }))
  assert.ok(validateShellCommand('cargo check --quiet > $null', { writable: false }))

  // Read-only blocks mutations, deletions, and file redirections
  assert.throws(() => validateShellCommand('Remove-Item C:\\temp\\a.txt -Force', { writable: false }), /只读授权/)
  assert.throws(() => validateShellCommand('Set-Content a.txt "hi"', { writable: false }), /只读授权/)
  assert.throws(() => validateShellCommand('echo hi > report.txt', { writable: false }), /只读授权/)
  assert.throws(() => validateShellCommand('git commit -m "x"', { writable: false }), /只读授权/)

  // Isolated edit allows builds/tests/file ops inside isolated copy, still blocks publish/OS-wipe
  assert.ok(validateShellCommand('cargo test --lib && npm run typecheck', { writable: true }))
  assert.ok(validateShellCommand('Set-Content notes.txt "ok"', { writable: true }))
  assert.throws(() => validateShellCommand('git push origin main', { writable: true }), /发布|破坏/)
  assert.throws(() => validateShellCommand('npm publish', { writable: true }), /发布|破坏/)
  assert.throws(() => validateShellCommand('Format-Volume -DriveLetter C', { writable: true }), /发布|破坏/)
  assert.throws(() => validateShellCommand('cleanmgr /sagerun:1', { writable: true }), /发布|破坏/)
})

test('watchdog route sends telemetry and parses structured verdict without streaming', async () => {
  let captured = null
  const runtime = {
    async completeSimple(_model, context) {
      captured = context
      return {
        stopReason: 'stop',
        content: [{
          type: 'text',
          text: JSON.stringify({
            verdict: 'nudge',
            reason: 'repeated missing file error',
            suggestion: 'inspect Cargo.toml first',
          }),
        }],
      }
    },
  }
  const res = await routeMessage(runtime, {}, {
    kind: 'watchdog',
    goal: 'Fix build',
    title: 'Fix module',
    instruction: 'Update imports',
    triggerReason: 'silent 180s',
    nudges: 0,
    events: [{ kind: 'tool_error', summary: 'ENOENT' }],
  })
  assert.equal(res.verdict, 'nudge')
  assert.equal(res.suggestion, 'inspect Cargo.toml first')
  assert.match(captured.systemPrompt, /Watchdog/i)
})

test('router forwards global activeTickets, memory and autonomy policy', async () => {
  let capturedUser = null
  const runtime = {
    async completeSimple(_model, context) {
      capturedUser = JSON.parse(context.messages[0].content)
      return {
        stopReason: 'stop',
        content: [{ type: 'text', text: '{"reply":"收到，已同步。","followUp":{"taskId":42,"edit":true}}' }],
      }
    },
  }
  const res = await routeMessage(runtime, {}, {
    kind: 'route',
    message: '顺便把边框也改成 1px',
    history: [],
    activeTickets: [{ taskId: 42, title: '修暗色主题', status: 'running' }],
    memory: [{ title: '视觉规范', summary: '使用 tokens.css 变量' }],
    autonomy: 'balanced',
  })
  assert.equal(res.followUp.taskId, 42)
  assert.equal(capturedUser.activeTickets.length, 1)
  assert.equal(capturedUser.memory.length, 1)
  assert.equal(capturedUser.autonomy, 'balanced')
})

test('router forwards specialist agents catalog and @mentions cleanly', async () => {
  let capturedUser = null
  const runtime = {
    async completeSimple(_model, context) {
      capturedUser = JSON.parse(context.messages[0].content)
      return {
        stopReason: 'stop',
        content: [{
          type: 'text',
          text: '{"reply":"已分派审查与补测任务。","plan":{"goal":"审查并补测","tasks":[{"title":"安全审查","instruction":"检查 view.rs","edit":false,"agentId":"reviewer"},{"title":"补单测","instruction":"为 view.rs 补测试","edit":true,"agentId":"tester"}]}}',
        }],
      }
    },
  }
  const res = await routeMessage(runtime, {}, {
    kind: 'route',
    message: '@reviewer 查 @src/view.rs 同时 @tester 补测',
    history: [],
    agents: [
      { id: 'reviewer', name: '代码审查专家', description: '只读审查', access: 'readOnly', autoRoute: true },
      { id: 'tester', name: '测试专家', description: '补单测', access: 'workspaceCopy', autoRoute: true },
    ],
    mentionedAgents: ['reviewer', 'tester'],
    mentionedFiles: ['src/view.rs'],
  })
  assert.equal(capturedUser.agents.length, 2)
  assert.deepEqual(capturedUser.mentionedAgents, ['reviewer', 'tester'])
  assert.deepEqual(capturedUser.mentionedFiles, ['src/view.rs'])
  assert.equal(res.plan.tasks[0].agentId, 'reviewer')
  assert.equal(res.plan.tasks[1].agentId, 'tester')
})

test('router honors configured thinkingLevel without hardcoding maxTokens when model defines maxTokens', async () => {
  let capturedOptions = null
  let capturedUser = null
  const model = { provider: 'magpie', id: 'DeepSeek Flash', reasoning: true, maxTokens: 38400 }
  const runtime = {
    async completeSimple(_model, context, options) {
      capturedOptions = options
      capturedUser = JSON.parse(context.messages[0].content)
      return {
        stopReason: 'stop',
        content: [{
          type: 'text',
          text: '{"reply":"好的","plan":{"goal":"深度排查","tasks":[{"title":"快速查目录","instruction":"ls","edit":false,"thinkingLevel":"low"},{"title":"深挖架构","instruction":"analyze","edit":false,"thinkingLevel":"max"}]}}',
        }],
      }
    },
  }
  const res = await routeMessage(runtime, model, {
    kind: 'route',
    thinkingLevel: 'max',
    message: '分析项目',
    history: [],
  })
  assert.equal(capturedOptions.reasoning, 'max')
  assert.equal(capturedOptions.maxTokens, undefined)
  assert.equal(capturedUser.userThinkingLevel, 'max')
  assert.equal(res.plan.tasks[0].thinkingLevel, 'low')
  assert.equal(res.plan.tasks[1].thinkingLevel, 'max')
  assert.equal(resolveRouterReasoning({ kind: 'watchdog', thinkingLevel: 'max' }, model), 'low')
  assert.equal(resolveRouterReasoning({ kind: 'watchdog', thinkingLevel: 'off' }, model), undefined)
})

test('router reports precise stopReason=length diagnostics instead of opaque message', async () => {
  const model = { provider: 'magpie', id: 'DeepSeek Flash', reasoning: true, maxTokens: 38400 }
  const runtime = {
    async completeSimple() {
      return {
        stopReason: 'length',
        rawStopReason: 'length',
        usage: { input: 2400, output: 4000, reasoning: 3100 },
        content: [{ type: 'text', text: '{"reply":"半截输出' }],
      }
    },
  }
  await assert.rejects(
    () => routeMessage(runtime, model, { kind: 'route', thinkingLevel: 'max', message: '给方案', history: [] }),
    (err) => {
      assert.match(err.message, /stopReason=length/)
      assert.match(err.message, /DeepSeek Flash/)
      assert.match(err.message, /4000 tokens/)
      return true
    },
  )
})

test('extractStructuredJson handles wrapped prose and router falls back gracefully on clean prose', async () => {
  const wrapped = '好的，以下是规划结果：\n```json\n{"reply":"已拆解","plan":{"goal":"检查","tasks":[]}}\n```\n希望有帮助。'
  assert.equal(extractStructuredJson(wrapped, 'route')?.reply, '已拆解')

  const inline = '说明一下：{"reply":"直接回答"} 完毕。'
  assert.equal(extractStructuredJson(inline, 'route')?.reply, '直接回答')

  const runtime = {
    async completeSimple() {
      return {
        stopReason: 'stop',
        content: [{ type: 'text', text: '目前没有任何 WSL 进程正在占用 Ubuntu-22.04。' }],
      }
    },
  }
  const plain = await routeMessage(runtime, { provider: 'demo', id: 'm', maxTokens: 8192 }, {
    kind: 'route',
    message: 'WSL Ubuntu 目前什么再用',
    history: [],
  })
  assert.equal(plain.reply, '目前没有任何 WSL 进程正在占用 Ubuntu-22.04。')

  const brokenRuntime = {
    async completeSimple() {
      return {
        stopReason: 'stop',
        content: [{ type: 'text', text: '{"reply":"未闭合的 JSON' }],
      }
    },
  }
  await assert.rejects(
    () => routeMessage(brokenRuntime, { provider: 'demo', id: 'm', maxTokens: 8192 }, { kind: 'route', message: 'test', history: [] }),
    /diagnostics\.log/,
  )
})

test('validateShellCommand allows read-only grep/Select-String on mutating keywords while blocking subshells', () => {
  // Read-only code searches mentioning Remove-Item / git commit / taskkill inside quotes must NOT be falsely blocked
  assert.ok(validateShellCommand('Select-String -Pattern "Remove-Item" src/', { writable: false }))
  assert.ok(validateShellCommand('rg "git commit" pi-runtime/', { writable: false }))
  assert.ok(validateShellCommand("git log --grep='taskkill' -n 5", { writable: false }))
  assert.ok(validateShellCommand('Get-ChildItem C:\\ -ErrorAction SilentlyContinue 2>$null | Where-Object { $_.Length -gt 100MB }', { writable: false }))

  // Subshell escapes attempting mutations MUST still be blocked in read-only mode
  assert.throws(() => validateShellCommand('powershell -Command "Remove-Item foo.txt"', { writable: false }), /只读授权/)
  assert.throws(() => validateShellCommand('bash -c "rm -rf build"', { writable: false }), /只读授权/)
  assert.throws(() => validateShellCommand('cmd /c "del secret.txt"', { writable: false }), /只读授权/)
  assert.throws(() => validateShellCommand('Invoke-Expression "Remove-Item x"', { writable: false }), /只读授权/)
})

test('router handles trailing-comma JSON, non-array content, isGitRepo flag, and long 18k replies', async () => {
  assert.equal(extractStructuredJson('{"reply":"修复尾逗号",}', 'route')?.reply, '修复尾逗号')

  let capturedPayload = null
  const longText = '行'.repeat(18000)
  const runtime = {
    async completeSimple(_model, context) {
      capturedPayload = JSON.parse(context.messages[0].content)
      return {
        stopReason: 'stop',
        content: JSON.stringify({ reply: longText }),
      }
    },
  }
  const res = await routeMessage(runtime, { provider: 'demo', id: 'm', maxTokens: 32000 }, {
    kind: 'route',
    message: '列出完整结果',
    history: [],
    isGitRepo: false,
  })
  assert.equal(capturedPayload.isGitRepo, false)
  assert.equal(res.reply.length, 18000)

  const toolUseRuntime = {
    async completeSimple() {
      return { stopReason: 'toolUse', content: null }
    },
  }
  await assert.rejects(
    () => routeMessage(toolUseRuntime, { provider: 'demo', id: 'm', maxTokens: 8192 }, { kind: 'route', message: 'x', history: [] }),
    /stopReason=toolUse/,
  )
})

test('repairs real DeepSeek Flash literal newlines, Windows paths, and unescaped PowerShell quotes without retrying or failing', async () => {
  // Exact failure shape captured in diagnostics.log: literal newlines + Windows paths inside JSON string!
  const realDefectivePayload = `{"reply":"先明确一句：**我还没有删除任何东西**。

## 第 1 步：预览命令
\`\`\`powershell
$root = 'C:\\Users\\admin\\Downloads'
Get-ChildItem -LiteralPath \\"$root\\AyuGram Desktop\\" -Force
\`\`\`","suggestions":[{"label":"只看预览","prompt":"先跑只读预览"}]}`

  assert.throws(() => JSON.parse(realDefectivePayload))
  const repaired = JSON.parse(repairJson(realDefectivePayload))
  assert.match(repaired.reply, /我还没有删除任何东西/)
  assert.match(repaired.reply, /C:\\Users\\admin\\Downloads/)
  assert.equal(repaired.suggestions[0].label, '只看预览')

  // Live streaming prefix must NOT stall at the first literal newline!
  const streamed = readReplyPrefix(realDefectivePayload)
  assert.match(streamed, /第 1 步：预览命令/)

  // Even when inner double-quotes inside PowerShell are completely unescaped, salvageReplyObject recovers both reply & suggestions!
  const unescapedQuotes = `{"reply":"先跑命令：\n$a = Get-ChildItem "$root\\AyuGram Desktop" -Force\n完成。","suggestions":[{"label":"确认","prompt":"继续"}]}`
  const salvaged = salvageReplyObject(unescapedQuotes, 'route')
  assert.match(salvaged.reply, /Get-ChildItem "\$root\\AyuGram Desktop"/)
  assert.equal(salvaged.suggestions[0].label, '确认')
})

test('router silently auto-retries on invalid JSON or length truncation with stepped-down reasoning and stream reset', async () => {
  let calls = 0
  let resets = 0
  const seenReasoning = []
  const model = { provider: 'magpie', id: 'DeepSeek Flash', reasoning: true, maxTokens: 38400 }

  // 1. First call returns broken JSON; second call succeeds cleanly after onReset.
  const retryJsonRuntime = {
    streamSimple(_m, _ctx, opts) {
      calls++
      seenReasoning.push(opts.reasoning)
      const text = calls === 1 ? '{"broken":' : '{"reply":"重试后成功返回。","suggestions":[]}'
      return {
        async *[Symbol.asyncIterator]() {
          yield { type: 'text_delta', delta: text }
        },
        result: async () => ({ stopReason: 'stop', content: [{ type: 'text', text }] }),
      }
    },
  }
  const deltas = []
  const res1 = await routeMessage(
    retryJsonRuntime,
    model,
    { kind: 'route', thinkingLevel: 'max', message: '测试自动重试', history: [] },
    (d) => deltas.push(d),
    () => { resets++; deltas.length = 0 },
  )
  assert.equal(calls, 2)
  assert.equal(resets, 1)
  assert.equal(res1.reply, '重试后成功返回。')
  assert.equal(deltas.join(''), '重试后成功返回。')

  // 2. First call hits stopReason=length at max reasoning; auto-retries at stepped-down medium reasoning and succeeds!
  calls = 0
  seenReasoning.length = 0
  const lengthRetryRuntime = {
    async completeSimple(_m, _ctx, opts) {
      calls++
      seenReasoning.push(opts.reasoning)
      if (calls === 1) {
        return {
          stopReason: 'length',
          usage: { input: 2000, output: 4000, reasoning: 3500 },
          content: [{ type: 'text', text: '{"reply":"半截' }],
        }
      }
      return {
        stopReason: 'stop',
        content: [{ type: 'text', text: '{"reply":"降档思考后完整输出。"}' }],
      }
    },
  }
  const res2 = await routeMessage(lengthRetryRuntime, model, {
    kind: 'route',
    thinkingLevel: 'max',
    message: '给完整方案',
    history: [],
  })
  assert.equal(calls, 2)
  assert.deepEqual(seenReasoning, ['max', 'medium'])
  assert.equal(res2.reply, '降档思考后完整输出。')

  // 3. Even if BOTH attempts truncate on length, substantial salvaged prose is delivered instead of throwing an error!
  const doubleLengthRuntime = {
    async completeSimple() {
      return {
        stopReason: 'length',
        content: [{ type: 'text', text: '{"reply":"这是一段已经生成了很长很有价值的分析内容，涵盖了目录大小、风险评估以及具体的清理命令预览，只是在结尾处刚好达到了上限' }],
      }
    },
  }
  const res3 = await routeMessage(doubleLengthRuntime, model, {
    kind: 'route',
    thinkingLevel: 'max',
    message: '超长报告',
    history: [],
  })
  assert.match(res3.reply, /这是一段已经生成了很长/)
  assert.match(res3.reply, /继续补充/)
  assert.equal(res3.suggestions[0].label, '继续补充')
})
