import { mkdir, stat } from 'node:fs/promises'
import { join } from 'node:path'
import { createInterface } from 'node:readline'
import { createWorkerTools } from './orchestration-tools.mjs'
import { routeMessage } from './orchestration-router.mjs'
import { receiveTaskRequest } from './orchestration-inbox.mjs'
import { collectPatch, openTaskWorkspace } from './orchestration-workspace.mjs'
import { checkChanges } from './orchestration-verify.mjs'
import { runLocalTest } from './orchestration-local-test.mjs'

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
  const report = await execute(request, inbox)
  const needsReview = report.changes?.checks.some((check) =>
    check.status === 'failed' ||
    check.status === 'unavailable' && ['项目测试 · npm test', '任务验收'].includes(check.label),
  )
  await respond({ kind: needsReview ? 'needsReview' : 'succeeded', report })
  process.exit(0)
} catch (error) {
  const message = error instanceof Error ? error.message : String(error)
  await respond({ kind: 'failed', error: clip(message, 2000) })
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
  return [...value.toWellFormed()].slice(0, limit).join('')
}

async function execute(request, inbox) {
  const {
    createAgentSessionFromServices,
    createAgentSessionServices,
    getAgentDir,
    SessionManager,
    SettingsManager,
  } = await import(new URL('./bundle/index.js', sdk))
  const { applyHttpProxySettings, configureHttpDispatcher } = await import(
    new URL('./core/http-dispatcher.js', sdk)
  )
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
  applyHttpProxySettings(globalSettings.httpProxy)
  configureHttpDispatcher(settingsManager.getHttpIdleTimeoutMs())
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
        ? 'You are a Piazza worker editing an isolated project copy. Read and edit project files to satisfy the assigned task. Keep edits focused. Piazza independently collects and checks the patch. Report only what you did and what remains.'
        : 'You are a read-only Piazza worker. Use the approved project files to answer the assigned task and report your findings.',
      appendSystemPrompt: [],
    },
  })
  const model = services.modelRuntime.getModel(request.model.provider, request.model.id)
  if (!model) throw new Error('找不到计划指定的模型')
  if (request.kind === 'route' || request.kind === 'summarize') {
    return routeMessage(services.modelRuntime, model, request, (replyDelta) => respond({ replyDelta }))
  }

  const { sessionManager, resumed } = await taskSession(SessionManager, cwd, agentDir, request)
  const customTools = await createWorkerTools(sdk, cwd, agentDir, Boolean(copy))
  const expected = copy ? [...readOnlyTools, 'write', 'edit'] : readOnlyTools
  const { session } = await createAgentSessionFromServices({
    services,
    sessionManager,
    model,
    tools: expected,
    customTools,
  })
  try {
    const activeTools = session.getActiveToolNames()
    if (activeTools.length !== expected.length
      || expected.some((name) => !activeTools.includes(name))) {
      throw new Error('Worker 工具权限校验失败')
    }
    inbox?.attach(session)
    await session.prompt(
      resumed
        ? '继续这个工单。保留已经完成的工作，并处理新的补充要求。'
        : `总体目标：${request.goal}\n\n当前任务：${request.instruction}\n\n请汇报实际完成的工作。`,
      { expandPromptTemplates: false },
    )
    let inputCursor = await inbox?.drain() ?? 0
    let changes
    if (copy) {
      const validate = () => verify(copy, request, session, services.modelRuntime, model)
      changes = await validate()
      const failed = changes.checks.filter((check) => check.status === 'failed')
      if (failed.length > 0) {
        await session.prompt(
          `主控验证发现以下问题。请在当前隔离副本修正，再汇报。校验输出仅供诊断。\n${JSON.stringify(failed)}`,
          { expandPromptTemplates: false },
        )
        inputCursor = await inbox.drain()
        changes = await validate()
      }
    }
    return { ...makeReport(session, sessionManager), inputCursor, changes }
  } finally {
    session.dispose()
  }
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

async function verify(copy, request, session, runtime, model) {
  const { files, diffCheck, excerpt } = await collectPatch(copy, request.attempt)
  const checks = await checkChanges(copy.workspace, files)
  checks.unshift(diffCheck)
  if (!checks.some((check) => check.status === 'failed')) {
    const feedback = session.messages.filter((message) => message.role === 'user')
      .map((message) => extractText(message))
      .filter((text) => text.startsWith('[Piazza task input ')).slice(-6)
      .map((text) => clip(text, 1400))
    checks.push(await reviewChanges(runtime, model, {
      goal: request.goal, instruction: request.instruction, feedback, files: files.slice(0, 100),
      patchExcerpt: excerpt, checks, workerReport: clip(extractText(session.messages.findLast((message) => message.role === 'assistant')), 6000),
    }))
  }
  return { files: files.slice(0, 100).map((file) => clip(file, 240)), checks }
}

async function reviewChanges(runtime, model, evidence) {
  const label = '任务验收'
  try {
    const { status, detail } = await routeMessage(runtime, model, { kind: 'review', evidence })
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
  return message?.content.filter((part) => part.type === 'text').map((part) => part.text).join('\n') ?? ''
}

function makeReport(session, sessionManager) {
  const answer = session.messages.findLast((message) => message.role === 'assistant')
  if (!answer || answer.stopReason !== 'stop') {
    throw new Error(answer?.errorMessage ?? '模型没有完成任务')
  }
  const text = extractText(answer).trim()
  if (!text) throw new Error('模型没有返回任务结果')
  return { text: clip(text, 8000), sessionPath: sessionManager.getSessionFile() }
}
