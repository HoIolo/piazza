import { mkdir, stat } from 'node:fs/promises'
import { join } from 'node:path'
import { createInterface } from 'node:readline'
import { createWorkerTools, shellToolName } from './orchestration-tools.mjs'
import { normalizeThinkingLevel, routeMessage } from './orchestration-router.mjs'
import { receiveTaskRequest } from './orchestration-inbox.mjs'
import { collectPatch, openTaskWorkspace } from './orchestration-workspace.mjs'
import { checkChanges } from './orchestration-verify.mjs'
import { runLocalTest } from './orchestration-local-test.mjs'
import { installSessionHeaders } from './session-headers.mjs'
import { configurePiHttp } from './system-proxy.mjs'

const writeReport = process.stdout.write.bind(process.stdout)
process.stdout.write = process.stderr.write.bind(process.stderr)
const input = createInterface({ input: process.stdin, crlfDelay: Infinity })
const localTest = new AbortController()
let runningLocal = false
// An orphaned attempt must stop even if the desktop host was killed.
input.once('close', () => {
  if (runningLocal) localTest.abort()
  else process.exit(1)
})

const readOnlyTools = ['read', 'grep', 'find', 'ls']
const sdk = import.meta.resolve('@earendil-works/pi-coding-agent')

try {
  const { request, inbox } = await receiveTaskRequest(input)
  if (request.kind === 'localTest') {
    runningLocal = true
    try {
      await respond({ check: await runLocalTest(request, localTest.signal) })
    } catch (error) {
      await respond({ check: {
        label: '项目测试 · npm test',
        status: 'unavailable',
        detail: clip(error instanceof Error ? error.message : String(error), 1600),
      } })
    }
    process.exit(0)
  }
  const result = await execute(request, inbox)
  if (['route', 'summarize', 'watchdog'].includes(request.kind)) {
    await respond({ report: result })
    process.exit(0)
  }
  if (result.awaitingQuestion) {
    await respond({
      kind: 'awaitingAnswer',
      question: result.awaitingQuestion,
      report: result.report ?? null,
    })
    process.exit(0)
  }
  const report = result.report
  const checks = report.changes?.checks ?? []
  const hasFailedOrUnavailableRequired = checks.some((check) =>
    check.status === 'failed' ||
    (check.status === 'unavailable' && ['项目测试 · npm test', '任务验收'].includes(check.label)),
  )
  const hasFiles = (report.changes?.files?.length ?? 0) > 0
  const kind = hasFailedOrUnavailableRequired
    ? 'needsReview'
    : hasFiles
      ? 'awaitingReview'
      : 'succeeded'
  await respond({ kind, report })
  process.exit(0)
} catch (error) {
  const message = error instanceof Error ? error.message : String(error)
  if (error?.isRouterError) {
    await respond({ error: clip(message, 2000) })
  } else {
    await respond({ kind: 'failed', error: clip(message, 2000) })
  }
  process.exit(0)
}

function respond(outcome) {
  return new Promise((resolve, reject) => {
    writeReport(JSON.stringify(outcome) + '\n', (error) => {
      if (error) reject(error)
      else resolve()
    })
  })
}

function clip(value, limit) {
  return [...String(value ?? '').toWellFormed()].slice(0, limit).join('')
}

function emitProgress(progress) {
  respond({ progress }).catch(() => undefined)
}

function summarizeToolArgs(name, args) {
  if (!args || typeof args !== 'object') return name
  if (typeof args.command === 'string') return `${name} ${clip(args.command.replace(/\s+/g, ' '), 80)}`
  if (args.path) return `${name} ${clip(args.path, 80)}`
  if (args.pattern) return `${name} ${clip(args.pattern, 60)}`
  if (args.question) return `提问：${clip(args.question, 80)}`
  return name
}

async function execute(request, inbox) {
  const {
    createAgentSessionFromServices,
    createAgentSessionServices,
    getAgentDir,
    SessionManager,
    SettingsManager,
  } = await import(new URL('./bundle/index.js', sdk))
  const httpDispatcher = await import(new URL('./core/http-dispatcher.js', sdk))
  const source = process.cwd()
  const agentDir = getAgentDir()
  const copy = request.access === 'workspaceCopy'
    ? await openTaskWorkspace(source, agentDir, request.taskId)
    : null
  const cwd = copy?.workspace ?? source
  const globalSettings = SettingsManager.create(cwd, agentDir, { projectTrusted: false })
    .getGlobalSettings()
  // Resource discovery can install configured packages before filtering extensions.
  const settingsManager = SettingsManager.inMemory(
    { ...globalSettings, packages: [], extensions: [] },
    { projectTrusted: false },
  )
  configurePiHttp(settingsManager, httpDispatcher, agentDir)
  const services = await createAgentSessionServices({
    cwd,
    agentDir,
    settingsManager,
    modelRuntimeSignal: AbortSignal.timeout(15_000),
    resourceLoaderOptions: {
      noExtensions: true,
      noSkills: true,
      noPromptTemplates: true,
      noThemes: true,
      noContextFiles: true,
      systemPrompt: copy
        ? 'You are an isolated Piazza Super Agent Worker editing a dedicated workspace copy/worktree. Use file tools and your shell tool (powershell/bash inside the isolated workspace) to implement changes and verify builds/tests within your Mandate. Never publish or mutate the live repository outside your isolated copy. If blocked on an ambiguous requirement or irreversible product choice, call ask_human once and stop.'
        : 'You are a read-only Piazza Super Agent Worker. Use your file tools and shell tool (powershell/bash for read-only inspection, diagnostics, disk/system/git queries; mutating or destructive commands are blocked by Mandate) to answer the assigned ticket with verified facts. If blocked on missing user preference or needing permission for destructive/write actions, call ask_human once and stop.',
      appendSystemPrompt: request.agentProfile?.systemPrompt
        ? [
            `Active Specialist Profile (@${request.agentProfile.id} · ${request.agentProfile.name}):\n${request.agentProfile.systemPrompt}`,
          ]
        : [],
    },
  })
  installSessionHeaders(services.modelRuntime)
  const model = services.modelRuntime.getModel(request.model.provider, request.model.id)
    ?? (request.fallbackModel
      ? services.modelRuntime.getModel(request.fallbackModel.provider, request.fallbackModel.id)
      : null)
  if (!model) {
    const err = new Error('找不到计划指定的模型')
    if (['route', 'summarize', 'watchdog'].includes(request.kind)) err.isRouterError = true
    throw err
  }
  if (['route', 'summarize', 'watchdog'].includes(request.kind)) {
    try {
      const onDelta = request.kind === 'watchdog'
        ? undefined
        : (replyDelta) => respond({ replyDelta })
      const onReset = request.kind === 'watchdog'
        ? undefined
        : () => respond({ replyReset: true })
      return await routeMessage(
        services.modelRuntime,
        model,
        {
          ...request,
          defaultThinkingLevel: globalSettings.defaultThinkingLevel,
        },
        onDelta,
        onReset,
      )
    } catch (error) {
      error.isRouterError = true
      throw error
    }
  }

  const mandate = request.mandate ?? null
  const allowShell = mandate ? Boolean(mandate.allowShell) : true
  const askState = { question: null }
  let step = 0

  const { sessionManager, resumed } = await taskSession(SessionManager, cwd, agentDir, request)
  const customTools = await createWorkerTools(sdk, cwd, agentDir, {
    writable: Boolean(copy),
    mandate,
    onAskHuman: async (question) => {
      askState.question = question
      step += 1
      emitProgress({
        phase: 'awaiting_answer',
        tool: 'ask_human',
        target: null,
        summary: `等待人工回答：${clip(question.question, 100)}`,
        step,
        updatedAt: Date.now(),
      })
    },
  })
  const expected = [
    ...readOnlyTools,
    ...(copy ? ['write', 'edit'] : []),
    ...(allowShell ? [shellToolName()] : []),
    'ask_human',
  ]
  const workerThinkingLevel = normalizeThinkingLevel(request.thinkingLevel)
    ?? normalizeThinkingLevel(request.model?.thinkingLevel)
    ?? normalizeThinkingLevel(globalSettings.defaultThinkingLevel)
  const { session } = await createAgentSessionFromServices({
    services,
    sessionManager,
    model,
    ...(workerThinkingLevel ? { thinkingLevel: workerThinkingLevel } : {}),
    tools: expected,
    customTools,
  })
  if (resumed && workerThinkingLevel && typeof session.setThinkingLevel === 'function') {
    session.setThinkingLevel(workerThinkingLevel)
  }
  const unsubscribe = typeof session.subscribe === 'function'
    ? session.subscribe((event) => {
        if (event.type === 'tool_execution_start') {
          step += 1
          emitProgress({
            phase: 'tool',
            tool: event.toolName,
            target: event.args?.path ? clip(event.args.path, 120) : null,
            summary: summarizeToolArgs(event.toolName, event.args),
            step,
            updatedAt: Date.now(),
          })
        } else if (event.type === 'tool_execution_end' && event.isError) {
          const detail = extractToolError(event.result)
          emitProgress({
            phase: 'tool_error',
            tool: event.toolName,
            target: null,
            summary: `${event.toolName} 失败：${clip(detail, 140)}`,
            step,
            updatedAt: Date.now(),
          })
        }
      })
    : null

  try {
    const activeTools = session.getActiveToolNames()
    if (activeTools.length !== expected.length
      || expected.some((name) => !activeTools.includes(name))) {
      throw new Error('Worker 工具权限校验失败')
    }
    emitProgress({
      phase: 'starting',
      tool: null,
      target: null,
      summary: resumed ? '恢复工单会话并读取最新指令' : '启动工单执行',
      step: 0,
      updatedAt: Date.now(),
    })
    inbox?.attach(session)
    await session.prompt(
      resumed
        ? '继续这个工单。保留已经完成的工作，并处理新的补充要求或人工回复。'
        : `总体目标：${request.goal}\n\n当前任务：${request.instruction}\n\n请汇报实际完成的工作。`,
      { expandPromptTemplates: false },
    )
    let inputCursor = await inbox?.drain() ?? 0
    if (askState.question) {
      return {
        awaitingQuestion: askState.question,
        report: {
          text: extractLastAssistant(session) || askState.question.question,
          sessionPath: sessionManager.getSessionFile(),
          inputCursor,
        },
      }
    }
    let changes
    if (copy) {
      const maxRevisions = Math.max(0, Math.min(3, mandate?.maxRevisions ?? 1))
      const validate = () => {
        emitProgress({
          phase: 'verifying',
          tool: 'verify',
          target: null,
          summary: '正在独立采集补丁并运行项目校验与验收',
          step: step + 1,
          updatedAt: Date.now(),
        })
        return verify(copy, request, session, services.modelRuntime, model, allowShell, workerThinkingLevel)
      }
      changes = await validate()
      for (let rev = 0; rev < maxRevisions; rev++) {
        const failed = changes.checks.filter((check) => check.status === 'failed')
        if (failed.length === 0 || askState.question) break
        emitProgress({
          phase: 'rework',
          tool: 'verify',
          target: null,
          summary: `发现 ${failed.length} 项校验未通过，自动返工修正（第 ${rev + 1} 轮）`,
          step: step + 1,
          updatedAt: Date.now(),
        })
        await session.prompt(
          `主控验证发现以下问题。请在当前隔离副本修正，再汇报。校验输出仅供诊断。\n${JSON.stringify(failed)}`,
          { expandPromptTemplates: false },
        )
        inputCursor = await inbox.drain()
        if (askState.question) {
          return {
            awaitingQuestion: askState.question,
            report: {
              text: extractLastAssistant(session) || askState.question.question,
              sessionPath: sessionManager.getSessionFile(),
              inputCursor,
            },
          }
        }
        changes = await validate()
      }
    }
    return { report: { ...makeReport(session, sessionManager), inputCursor, changes } }
  } finally {
    if (typeof unsubscribe === 'function') unsubscribe()
    session.dispose()
  }
}

function extractToolError(result) {
  if (!result) return '未知错误'
  if (typeof result === 'string') return result
  if (Array.isArray(result.content)) {
    return result.content.filter((p) => p.type === 'text').map((p) => p.text).join(' ')
  }
  return result.message ?? JSON.stringify(result)
}

async function taskSession(SessionManager, cwd, agentDir, request) {
  const dir = join(agentDir, 'sessions', 'orchestration', 'workers')
  if (!request.taskId) return { sessionManager: SessionManager.create(cwd, dir), resumed: false }
  const taskDir = join(dir, String(request.taskId))
  await mkdir(taskDir, { recursive: true })
  const path = join(taskDir, request.access === 'workspaceCopy' ? 'edit.jsonl' : 'read.jsonl')
  const resumed = await stat(path).then(() => true, (error) => {
    if (error.code !== 'ENOENT') throw error
    return false
  })
  if (resumed) return { sessionManager: SessionManager.open(path, taskDir), resumed }
  const sessionManager = SessionManager.create(cwd, taskDir)
  sessionManager.setSessionFile(path)
  return { sessionManager, resumed }
}

async function verify(copy, request, session, runtime, model, allowShell, thinkingLevel) {
  const { files, diffCheck, excerpt } = await collectPatch(copy, request.attempt)
  const checks = await checkChanges(copy.workspace, files, { allowShell })
  checks.unshift(diffCheck)
  if (!checks.some((check) => check.status === 'failed')) {
    const feedback = session.messages.filter((message) => message.role === 'user')
      .map((message) => extractText(message))
      .filter((text) => text.startsWith('[Piazza task input ')).slice(-6)
      .map((text) => clip(text, 1400))
    checks.push(await reviewChanges(runtime, model, {
      goal: request.goal,
      instruction: request.instruction,
      feedback,
      files: files.slice(0, 100),
      patchExcerpt: excerpt,
      checks,
      workerReport: clip(extractLastAssistant(session), 6000),
    }, thinkingLevel))
  }
  return { files: files.slice(0, 100).map((file) => clip(file, 240)), checks }
}

async function reviewChanges(runtime, model, evidence, thinkingLevel) {
  const label = '任务验收'
  try {
    const { status, detail } = await routeMessage(runtime, model, { kind: 'review', evidence, thinkingLevel })
    if (!['passed', 'failed', 'unavailable'].includes(status) || typeof detail !== 'string' || !detail.trim()) {
      throw new Error('模型未返回有效的验收结论')
    }
    return { label, status, detail: clip(detail, 1400) }
  } catch {
    return { label, status: 'unavailable', detail: '模型未提供可用的验收结论，可审阅补丁和其他校验结果。' }
  }
}

function extractText(message) {
  if (typeof message?.content === 'string') return message.content
  return message?.content?.filter((part) => part.type === 'text').map((part) => part.text).join('\n') ?? ''
}

function extractLastAssistant(session) {
  const answer = session.messages.findLast((message) => message.role === 'assistant')
  return extractText(answer).trim()
}

function makeReport(session, sessionManager) {
  const answer = session.messages.findLast((message) => message.role === 'assistant')
  if (!answer || answer.stopReason !== 'stop') {
    const stopReason = answer?.stopReason ?? 'missing'
    const usage = answer?.usage
    try {
      process.stderr.write(`[piazza-diag] worker-incomplete ${JSON.stringify({
        stopReason,
        rawStopReason: answer?.rawStopReason ?? null,
        errorMessage: answer?.errorMessage ?? null,
        usage: usage ?? null,
      })}\n`)
    } catch {
      // Best-effort diagnostics only.
    }
    if (answer?.errorMessage) {
      throw new Error(answer.errorMessage)
    }
    if (stopReason === 'length') {
      const out = usage?.output > 0 ? `（已输出 ${usage.output} tokens）` : ''
      throw new Error(`Worker 输出达到上限被截断${out}，可尝试调低思考强度或拆分更细的子任务。`)
    }
    throw new Error(`模型没有完成任务（stopReason=${stopReason}，详情已记入 diagnostics.log）`)
  }
  const text = extractText(answer).trim()
  if (!text) throw new Error('模型没有返回任务结果')
  return { text: clip(text, 24000), sessionPath: sessionManager.getSessionFile() }
}
