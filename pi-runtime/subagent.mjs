import { recordBackgroundUsage } from './usage-log.mjs'

const VALID_ROLES = new Set(['explore', 'worker', 'review'])
const MAX_STORED_STEPS = 32
const UPDATE_THROTTLE_MS = 120

const SUBAGENT_POLICY = [
  '内置子代理约定（`spawn_subagent`）：',
  '- 当任务包含多个独立调研、代码审查或可并行拆分的子目标时，可在同一轮并行调用多个 `spawn_subagent`，避免主上下文被大量中间检索撑满。',
  '- 每个子代理调用必须给出简短清晰的中文 `title`（如「排查鉴权逻辑」「梳理路由表」）与完整自包含的 `task`。只读分析优先 `role="explore"`，代码审计用 `role="review"`，需要改文件或运行命令时用 `role="worker"`（避免多个 worker 同时改同一文件）。',
].join('\n')

function clip(value, limit) {
  const text = String(value ?? '')
  if (text.length <= limit) return text
  const last = text.charCodeAt(limit - 1)
  const cut = last >= 0xd800 && last <= 0xdbff ? limit - 1 : limit
  return `${text.slice(0, cut)}…`
}

export function normalizeRole(role) {
  const lower = String(role ?? '').trim().toLowerCase()
  return VALID_ROLES.has(lower) ? lower : 'explore'
}

export function roleLabel(role) {
  switch (normalizeRole(role)) {
    case 'worker':
      return '实施'
    case 'review':
      return '审查'
    default:
      return '调研'
  }
}

export function roleToolNames(role, parentTools = []) {
  const normalized = normalizeRole(role)
  const readOnly = ['read', 'grep', 'find', 'ls']
  if (normalized !== 'worker') return readOnly
  const active = new Set(Array.isArray(parentTools) ? parentTools : [])
  const shellTool = active.has('powershell') && !active.has('bash') ? 'powershell' : 'bash'
  return [...readOnly, 'edit', 'write', shellTool]
}

export function summarizeChildTool(name, args) {
  const obj = args && typeof args === 'object' ? args : {}
  const keys = name === 'bash' || name === 'powershell'
    ? ['command']
    : ['file_path', 'path', 'filePath', 'pattern', 'query', 'queries', 'url']
  for (const key of keys) {
    const val = obj[key]
    if (typeof val === 'string' && val.trim()) {
      return clip(val.trim().replace(/\s+/g, ' '), 100)
    }
    if (Array.isArray(val)) {
      const joined = val.filter((v) => typeof v === 'string' && v.trim()).map((v) => v.trim()).join('、')
      if (joined) return clip(joined, 100)
    }
  }
  return ''
}

function actionLabel(tool, summary, running) {
  const verbMap = {
    read: running ? '正在读取' : '已读取',
    grep: running ? '正在搜索' : '已搜索',
    find: running ? '正在查找' : '已查找',
    glob: running ? '正在查找' : '已查找',
    ls: running ? '正在列出' : '已列出',
    list: running ? '正在列出' : '已列出',
    edit: running ? '正在编辑' : '已编辑',
    write: running ? '正在写入' : '已写入',
    bash: running ? '正在运行' : '已运行',
    powershell: running ? '正在运行' : '已运行',
  }
  const verb = verbMap[tool] ?? (running ? `正在 ${tool}` : `已 ${tool}`)
  return summary ? `${verb} ${summary}` : verb
}

function systemPromptForRole(role, maxSteps) {
  switch (normalizeRole(role)) {
    case 'worker':
      return [
        '你是 Piazza 内置的实施型子代理（worker），负责在当前工作区独立完成主代理委派的聚焦编码或验证任务。',
        `请高效执行，最多控制在 ${maxSteps} 次工具调用内完成；只修改任务明确涉及的文件，不要偏离目标。`,
        '完成后输出结构清晰、简洁精炼的结果报告：包含关键改动文件、验证结论以及遗留风险（如有）。',
      ].join('\n')
    case 'review':
      return [
        '你是 Piazza 内置的只读审查型子代理（review），负责审查指定代码路径、改动或架构中的缺陷、边界条件与回归风险。',
        `请使用只读工具取证，最多控制在 ${maxSteps} 次工具调用内完成。`,
        '输出按严重程度排序的简洁发现清单，附带准确的文件路径与行号引用。',
      ].join('\n')
    default:
      return [
        '你是 Piazza 内置的只读调研型子代理（explore），负责快速检索与阅读代码库，为主代理提炼准确事实与定位。',
        `请使用只读工具高效取证，最多控制在 ${maxSteps} 次工具调用内完成，不要做无关探索。`,
        '完成后输出精炼、高信息密度的结论，附带关键文件路径、符号名与行号。',
      ].join('\n')
  }
}

export function resolveSubagentModel(modelRuntime, parentSession, requested) {
  const req = String(requested ?? '').trim()
  if (req && modelRuntime) {
    const slash = req.indexOf('/')
    if (slash > 0 && slash < req.length - 1) {
      const provider = req.slice(0, slash).trim()
      const id = req.slice(slash + 1).trim()
      const exact = modelRuntime.getModel?.(provider, id)
      if (exact) return exact
    }
    const all = modelRuntime.getModels?.() ?? []
    const lower = req.toLowerCase()
    const matched = all.find((m) => m.id?.toLowerCase() === lower || m.name?.toLowerCase() === lower)
    if (matched) return matched
  }
  if (parentSession?.model) return parentSession.model
  const models = modelRuntime?.getModels?.() ?? []
  return models[0] ?? undefined
}

function extractMessageText(message) {
  if (!message) return ''
  if (typeof message.content === 'string') return message.content.trim()
  if (!Array.isArray(message.content)) return ''
  return message.content
    .filter((block) => block?.type === 'text' && typeof block.text === 'string')
    .map((block) => block.text.trim())
    .filter(Boolean)
    .join('\n\n')
}

function usageTokens(usage) {
  if (!usage || typeof usage !== 'object') return 0
  const num = (v) => (Number.isFinite(Number(v)) && Number(v) > 0 ? Math.round(Number(v)) : 0)
  const input = num(usage.input ?? usage.inputTokens ?? usage.promptTokens)
  const output = num(usage.output ?? usage.outputTokens ?? usage.completionTokens)
  const cacheRead = num(usage.cacheRead ?? usage.cacheReadInputTokens)
  const cacheWrite = num(usage.cacheWrite ?? usage.cacheCreationInputTokens)
  const total = num(usage.totalTokens ?? usage.total)
  return total || input + output + cacheRead + cacheWrite
}

/**
 * Normalizes and bounds a `details.subagent` object so both live updates and
 * persisted history projection stay compact and deterministic.
 */
export function sanitizeSubagentDetails(raw) {
  if (!raw || typeof raw !== 'object') return undefined
  const steps = Array.isArray(raw.steps)
    ? raw.steps.slice(-MAX_STORED_STEPS).map((s) => ({
        tool: clip(s?.tool ?? 'tool', 40),
        summary: clip(s?.summary ?? '', 120),
        running: Boolean(s?.running),
        isError: Boolean(s?.isError),
        ...(Number.isFinite(Number(s?.durationMs)) && Number(s.durationMs) >= 0
          ? { durationMs: Math.round(Number(s.durationMs)) }
          : {}),
      }))
    : []
  const num = (v) => (Number.isFinite(Number(v)) && Number(v) >= 0 ? Math.round(Number(v)) : 0)
  return {
    title: clip(raw.title ?? '', 80),
    role: normalizeRole(raw.role),
    task: clip(raw.task ?? '', 400),
    model: clip(raw.model ?? '', 80),
    status: ['running', 'done', 'error', 'aborted'].includes(raw.status) ? raw.status : 'done',
    durationMs: num(raw.durationMs),
    tokens: num(raw.tokens),
    stepCount: num(raw.stepCount),
    currentAction: clip(raw.currentAction ?? '', 140),
    steps,
    summary: clip(raw.summary ?? '', 1_200),
  }
}

export function createSubagentExtension({
  cwd,
  agentDir,
  settingsManager,
  sdk,
  getSession,
  getModelRuntime,
}) {
  return (pi) => {
    pi.on('before_agent_start', (event) => {
      if (event.messageType !== 'user' && event.message?.customType !== 'piazza-resume') return
      if (typeof event.systemPrompt !== 'string' || event.systemPrompt.includes(SUBAGENT_POLICY)) return
      return { systemPrompt: `${event.systemPrompt}\n\n${SUBAGENT_POLICY}` }
    })

    pi.registerTool({
      name: 'spawn_subagent',
      label: '子代理',
      description: '启动独立的内置子代理完成聚焦调研、代码审查或实施任务；支持同一轮并行调用多个子代理，各自拥有隔离上下文与实时进度展示。',
      promptSnippet: 'spawn_subagent: 委派独立子代理并行完成代码调研、代码审查或编码实施，隔离上下文并返回精炼结论',
      promptGuidelines: [
        '多个独立模块排查、并发阅读或分工任务时，在同一轮并行发起多个 spawn_subagent，并填写简短清晰的中文 title。',
        '只读分析用 role="explore"（默认），审查缺陷用 role="review"，修改代码/运行命令用 role="worker"。',
      ],
      executionMode: 'parallel',
      parameters: {
        type: 'object',
        properties: {
          title: {
            type: 'string',
            minLength: 1,
            maxLength: 80,
            description: '子代理简短中文标题（如「排查鉴权中间件」「梳理配置读取」），直接显示在界面卡片标题栏',
          },
          task: {
            type: 'string',
            minLength: 1,
            description: '完整、自包含的任务说明与期望返回的内容格式',
          },
          role: {
            type: 'string',
            enum: ['explore', 'worker', 'review'],
            description: '子代理角色：explore（只读调研，默认）、review（只读审查）、worker（读写实施）',
          },
          maxSteps: {
            type: 'number',
            minimum: 2,
            maximum: 24,
            description: '最大工具调用步数限制（默认 explore/review 为 10，worker 为 16）',
          },
          model: {
            type: 'string',
            description: '可选模型覆盖（如 provider/model 或模型 id），默认继承当前主对话模型',
          },
        },
        required: ['title', 'task'],
      },
      async execute(_toolCallId, params, signal, onUpdate) {
        const title = String(params.title || '子代理任务').trim()
        const task = String(params.task || '').trim()
        const role = normalizeRole(params.role)
        const defaultMax = role === 'worker' ? 16 : 10
        const maxSteps = Number.isFinite(Number(params.maxSteps))
          ? Math.max(2, Math.min(24, Math.round(Number(params.maxSteps))))
          : defaultMax

        const startedAt = Date.now()
        const parentSession = getSession?.() ?? null
        const modelRuntime = getModelRuntime?.() ?? null
        const model = resolveSubagentModel(modelRuntime, parentSession, params.model)
        const modelLabel = model ? String(model.name || model.id || '') : ''
        const parentTools = typeof parentSession?.getActiveToolNames === 'function'
          ? parentSession.getActiveToolNames()
          : []
        const tools = roleToolNames(role, parentTools)

        const steps = []
        const stepById = new Map()
        let stepCount = 0
        let tokens = 0
        let currentAction = '正在启动子代理…'
        let lastOutput = ''
        let streamDraft = ''
        let stepLimitHit = false
        let lastEmitAt = 0

        const buildSnapshot = (status, summaryOverride) => sanitizeSubagentDetails({
          title,
          role,
          task,
          model: modelLabel,
          status,
          durationMs: Math.max(0, Date.now() - startedAt),
          tokens,
          stepCount,
          currentAction: status === 'running' ? currentAction : '',
          steps,
          summary: summaryOverride ?? (lastOutput || streamDraft),
        })

        const emitUpdate = (force = false) => {
          if (typeof onUpdate !== 'function') return
          const now = Date.now()
          if (!force && now - lastEmitAt < UPDATE_THROTTLE_MS) return
          lastEmitAt = now
          const snap = buildSnapshot('running', streamDraft || currentAction)
          onUpdate({
            content: [{ type: 'text', text: currentAction }],
            details: { subagent: snap },
          })
        }

        if (!model || !modelRuntime) {
          const msg = '子代理启动失败：当前会话未配置可用模型。'
          return {
            content: [{ type: 'text', text: msg }],
            details: { subagent: buildSnapshot('error', msg) },
            isError: true,
          }
        }

        emitUpdate(true)

        const {
          createAgentSessionFromServices,
          createAgentSessionServices,
          SessionManager,
          SettingsManager,
        } = await import(new URL('./bundle/index.js', sdk))

        const globalSettings = settingsManager?.getGlobalSettings?.() ?? {}
        const childSettings = SettingsManager.inMemory(
          { ...globalSettings, packages: [], extensions: [] },
          { projectTrusted: false },
        )
        const services = await createAgentSessionServices({
          cwd,
          agentDir,
          settingsManager: childSettings,
          modelRuntime,
          resourceLoaderOptions: {
            noExtensions: true,
            noSkills: true,
            noPromptTemplates: true,
            noThemes: true,
            noContextFiles: true,
            systemPrompt: systemPromptForRole(role, maxSteps),
          },
        })

        const thinkingLevel = typeof parentSession?.thinkingLevel === 'string'
          ? parentSession.thinkingLevel
          : undefined
        const { session } = await createAgentSessionFromServices({
          services,
          sessionManager: SessionManager.inMemory(cwd),
          model,
          ...(thinkingLevel ? { thinkingLevel } : {}),
          tools,
        })

        const onAbort = () => {
          session.abort?.().catch(() => undefined)
        }
        if (signal?.aborted) {
          await session.dispose?.()
          const msg = '子代理已取消。'
          return {
            content: [{ type: 'text', text: msg }],
            details: { subagent: buildSnapshot('aborted', msg) },
          }
        }
        signal?.addEventListener('abort', onAbort, { once: true })

        const unsubscribe = typeof session.subscribe === 'function'
          ? session.subscribe((event) => {
              if (event.type === 'tool_execution_start') {
                stepCount += 1
                const tool = String(event.toolName ?? 'tool')
                const summary = summarizeChildTool(tool, event.args)
                const entry = {
                  tool,
                  summary,
                  running: true,
                  isError: false,
                  startedAt: Date.now(),
                  durationMs: 0,
                }
                steps.push(entry)
                if (steps.length > MAX_STORED_STEPS) steps.shift()
                if (event.toolCallId) stepById.set(event.toolCallId, entry)
                currentAction = actionLabel(tool, summary, true)
                emitUpdate(true)
                if (stepCount > maxSteps && !stepLimitHit) {
                  stepLimitHit = true
                  currentAction = `已达步数上限（${maxSteps} 步），正在收尾…`
                  emitUpdate(true)
                  session.abort?.().catch(() => undefined)
                }
              } else if (event.type === 'tool_execution_end') {
                const entry = event.toolCallId ? stepById.get(event.toolCallId) : steps[steps.length - 1]
                if (entry) {
                  entry.running = false
                  entry.isError = Boolean(event.isError)
                  entry.durationMs = Math.max(0, Date.now() - (entry.startedAt || startedAt))
                }
                const runningStep = [...steps].reverse().find((s) => s.running)
                currentAction = runningStep
                  ? actionLabel(runningStep.tool, runningStep.summary, true)
                  : '正在整理结论…'
                emitUpdate(true)
              } else if (event.type === 'message_update') {
                const sub = event.assistantMessageEvent
                if (sub?.type === 'text_delta' && typeof sub.delta === 'string') {
                  streamDraft += sub.delta
                  if (streamDraft.length > 1600) streamDraft = streamDraft.slice(-1600)
                  if (!steps.some((s) => s.running)) {
                    currentAction = '正在总结结果…'
                    emitUpdate(false)
                  }
                } else if (sub?.type === 'thinking_delta' && !steps.some((s) => s.running)) {
                  currentAction = '正在分析推理…'
                  emitUpdate(false)
                }
              } else if (event.type === 'message_end' && event.message?.role === 'assistant') {
                const text = extractMessageText(event.message)
                if (text) lastOutput = text
                const added = usageTokens(event.message.usage)
                if (added > 0) {
                  tokens += added
                  recordBackgroundUsage({
                    agentDir,
                    kind: 'subagent',
                    model,
                    response: event.message,
                  })
                }
                emitUpdate(false)
              }
            })
          : null

        try {
          await session.prompt(task)
          for (const s of steps) s.running = false
          const aborted = Boolean(signal?.aborted)
          const rawText = (lastOutput || streamDraft).trim()
          const finalText = rawText
            || (stepLimitHit
              ? `子代理达到步数上限（${maxSteps} 步）前未输出最终总结。`
              : aborted
                ? '子代理已被用户中止。'
                : '子代理执行完成，未返回文本内容。')
          const status = aborted ? 'aborted' : 'done'
          const snap = buildSnapshot(status, finalText)
          return {
            content: [{ type: 'text', text: finalText }],
            details: { subagent: snap },
          }
        } catch (error) {
          for (const s of steps) s.running = false
          if (signal?.aborted) {
            const msg = lastOutput.trim() || '子代理已被用户中止。'
            return {
              content: [{ type: 'text', text: msg }],
              details: { subagent: buildSnapshot('aborted', msg) },
            }
          }
          if (stepLimitHit && (lastOutput.trim() || streamDraft.trim())) {
            const msg = `${(lastOutput || streamDraft).trim()}\n\n（注：已达到 ${maxSteps} 步上限，以上为阶段结论）`
            return {
              content: [{ type: 'text', text: msg }],
              details: { subagent: buildSnapshot('done', msg) },
            }
          }
          const errMsg = clip(error instanceof Error ? error.message : String(error), 800)
          const text = `子代理执行出错：${errMsg}`
          return {
            content: [{ type: 'text', text }],
            details: { subagent: buildSnapshot('error', text) },
            isError: true,
          }
        } finally {
          signal?.removeEventListener('abort', onAbort)
          try { unsubscribe?.() } catch { /* ignore */ }
          try { await session.dispose?.() } catch { /* ignore */ }
        }
      },
    })
  }
}
