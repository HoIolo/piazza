import { resolveSubagentModel, summarizeChildTool } from './subagent.mjs'
import { SwarmKernel, normalizeKind, normalizeWorkerName } from './swarm-kernel.mjs'
import {
  discardWorkingCopy,
  isTargetWithinClaims,
  landWorkingCopy,
  measureWorkingCopy,
  openWorkingCopy,
  undoLanding,
  validatePathClaims,
} from './swarm-workspace.mjs'
import { recordBackgroundUsage } from './usage-log.mjs'

const SWARM_COORDINATOR_POLICY = [
  'Piazza 蜂巢协作（Swarm）约定：',
  '- 当用户以 `/swarm` 或 `/蜂巢` 发起任务，或明确要求用蜂巢/多工蜂并行协作时，你自动扮演蜂后（`@coordinator`），使用 `swarm_spawn` 派出多名工蜂并行分工，并用 `swarm_tasks` 维护用户可见的任务进度。',
  '- 代码修改默认 `workspace: "copy"`（每位 `general` 工蜂在独立工作副本中编辑；核实时派 `verifier` 工蜂并填 `targetWorker` 指向被核实工蜂名称，它会自动挂载到该工蜂的独立副本进行审查与验证，通过后再由你用 `swarm_land` 逐个合回主目录）；仅在多文档/互不重叠文件时选用 `workspace: "shared"` 并为每位 `general` 工蜂指定互不重叠的 `paths`。',
  '- 成员之间可通过 `board_post`（`question` 会唤醒对方，`inform` 仅告知）与 `board_read` 协同；全部完成并落地后调用 `swarm_end` 总结收尾。',
].join('\n')

const EXPLICIT_SWARM_DIRECTIVE = [
  '【当前用户已显式输入 `/swarm` 触发蜂巢模式（最高优先级）】',
  '- 此指令优先级高于「简单任务直接作答」：即便是单文件或独立任务，也必须作为蜂后拆解出清晰的并行分工（例如视觉/结构设计与动画/交互逻辑、或调研与实现等），立即调用 `swarm_spawn` 派出至少 2 名工蜂协作完成，禁止绕过 `swarm_spawn` 自己单干。',
  '- 严格尊重用户的附加要求：若用户明确说明「不测试 / 不验证 / 跳过检查」，则跳过 `verifier` 工蜂与测试步骤，待实现工蜂完成后直接用 `swarm_land` 落地并用 `swarm_end` 汇总交付；否则正常派 `verifier` 核实后再落地收尾。',
].join('\n')

const EXPLICIT_SWARM_RE = /^\/(swarm|蜂巢)(\s|$)/i
const CONTINUATION_RE = /^(继续|继续吧|请继续|接着|接着做|接着来|往下|往下做|continue|go on|keep going|resume)[！!。.\s]*$/i

export function isExplicitSwarmPrompt(text) {
  return EXPLICIT_SWARM_RE.test(String(text ?? '').trim())
}

export function isSwarmContinuation(prompt, event) {
  if (event?.message?.customType === 'piazza-resume') return true
  return CONTINUATION_RE.test(String(prompt ?? '').trim())
}

export function branchAwaitingExplicitSwarm(session) {
  const entries = session?.sessionManager?.getBranch?.()
  if (!Array.isArray(entries) || entries.length === 0) return false
  for (let i = entries.length - 1; i >= 0; i -= 1) {
    const entry = entries[i]
    if (entry?.type !== 'message' || !entry.message) continue
    const msg = entry.message
    if (msg.role === 'toolResult' && msg.toolName === 'swarm_spawn') return false
    if (msg.role === 'assistant' && Array.isArray(msg.content)) {
      if (msg.content.some((b) => b?.type === 'toolCall' && b.name === 'swarm_spawn')) {
        return false
      }
    }
    if (msg.role === 'user') {
      const text = extractMessageText(msg)
      if (!text) continue
      if (isExplicitSwarmPrompt(text)) return true
      if (CONTINUATION_RE.test(text)) continue
      return false
    }
  }
  return false
}

function extractMessageText(message) {
  if (!message) return ''
  if (typeof message.content === 'string') return message.content.trim()
  if (!Array.isArray(message.content)) return ''
  return message.content
    .filter((b) => b?.type === 'text' && typeof b.text === 'string')
    .map((b) => b.text.trim())
    .filter(Boolean)
    .join('\n\n')
}

function usageTokens(usage) {
  if (!usage || typeof usage !== 'object') return 0
  const n = (v) => (Number.isFinite(Number(v)) && Number(v) > 0 ? Math.round(Number(v)) : 0)
  return n(usage.totalTokens ?? usage.total)
    || n(usage.input ?? usage.inputTokens)
      + n(usage.output ?? usage.outputTokens)
      + n(usage.cacheRead)
      + n(usage.cacheWrite)
}

/**
 * Creates a real Pi SDK `tool_call` extension enforcing `shared` workspace write boundaries.
 * Exported for direct unit testing.
 */
export function createWorkerPathGuard(rootCwd, workerName, claims) {
  return (pi) => {
    pi.on('tool_call', (ev) => {
      if (ev?.toolName !== 'write' && ev?.toolName !== 'edit') return undefined
      const input = ev.input && typeof ev.input === 'object' ? ev.input : {}
      const raw = input.path || input.file_path || input.filePath || ''
      const check = isTargetWithinClaims(rootCwd, raw, claims)
      if (!check.ok) {
        return {
          block: true,
          reason: `越界写入拦截（@${workerName}）：${check.reason}`,
        }
      }
      return undefined
    })
  }
}

export function isVerifierPassReply(reply) {
  const text = String(reply || '')
  if (/VERDICT\s*:\s*FAIL/i.test(text)) return false
  if (/VERDICT\s*:\s*PASS/i.test(text)) return true
  return !/不通过|验证失败|测试失败|严重缺陷|存在阻塞|blocked|failed/i.test(text)
}

function workerSystemPrompt(member, state, peerNames, targetMember) {
  const peers = peerNames.filter((n) => n !== member.name).map((n) => `@${n}`).join('、') || '暂无其他工蜂'
  const base = [
    `你是 Piazza 蜂群中的工蜂 @${member.name}（角色：${member.kind}）。`,
    `蜂群总目标：${state.goal}`,
    `协作同伴：@coordinator（蜂后），其他工蜂：${peers}。`,
    '你可以在需要核对接口或求助时调用 `board_post`（`intent="question"` 会唤醒对方，`intent="inform"` 仅同步），并用 `board_read` 查看公共留言板。最终回复会自动回传给蜂后。',
  ]
  if (member.kind === 'readonly') {
    base.push('你是只读调研工蜂，只用只读工具收集准确事实、路径与行号，给出高密度结论。')
  } else if (member.kind === 'verifier') {
    base.push('你是独立核实工蜂（verifier），请严格审查对应改动并运行验证命令，明确给出结论并在末行注明 `VERDICT: PASS` 或 `VERDICT: FAIL`。')
    if (targetMember) {
      const files = targetMember.unlandedFiles?.length
        ? `（当前未落地文件：${targetMember.unlandedFiles.join(', ')}）`
        : ''
      base.push(`当前工作目录已直接挂载到 @${targetMember.name} 的独立工作副本${files}，你看到的即为该工蜂最新未落地代码。`)
    }
  } else if (state.workspace === 'shared' && member.paths?.length) {
    base.push(`当前为共用目录模式，你只允许修改以下路径范围内的文件：${member.paths.join(', ')}。严禁越界修改其他工蜂负责的文件。`)
  } else {
    base.push('当前你在独立隔离工作副本中修改代码，请专注完成你的简报任务并做好本地验证。')
  }
  return base.join('\n')
}

export function createSwarmExtension({
  cwd,
  agentDir,
  settingsManager,
  sdk,
  getSession,
  getModelRuntime,
  onView,
  onController,
}) {
  const kernel = new SwarmKernel({
    agentDir,
    sessionId: '',
    onChange: (view) => onView?.(view),
  })

  const activeAborts = new Map()
  const workerSessions = new Map()
  const workerQueues = new Map()
  let landChain = Promise.resolve()
  let explicitSwarmPending = false
  let awaitingExplicitSpawn = false

  function abortAllWorkers() {
    for (const ctrl of activeAborts.values()) {
      try { ctrl.abort() } catch { /* ignore */ }
    }
    activeAborts.clear()
  }

  async function disposeWorkerSession(name) {
    const sess = workerSessions.get(name)
    workerSessions.delete(name)
    if (sess) {
      try { await sess.dispose?.() } catch { /* ignore */ }
    }
  }

  function resolveWorkerCwd(member) {
    if (member._copy?.workspace) return member._copy.workspace
    if (member.kind === 'verifier' && member.targetWorker) {
      const target = kernel.getMember(member.targetWorker)
      if (target?._copy?.workspace) return target._copy.workspace
    }
    return cwd
  }

  async function ensureWorkerSession(member, parentSession, modelRuntime) {
    if (workerSessions.has(member.name)) return workerSessions.get(member.name)

    const {
      createAgentSessionFromServices,
      createAgentSessionServices,
      SessionManager,
      SettingsManager,
    } = await import(new URL('./bundle/index.js', sdk))

    const workDir = resolveWorkerCwd(member)
    const targetMember = member.targetWorker ? kernel.getMember(member.targetWorker) : null
    const globalSettings = settingsManager?.getGlobalSettings?.() ?? {}
    const childSettings = SettingsManager.inMemory(
      { ...globalSettings, packages: [], extensions: [] },
      { projectTrusted: false },
    )
    const peerNames = (kernel.state?.members ?? [])
      .filter((m) => m.status !== 'retired')
      .map((m) => m.name)

    const extensionFactories = []
    if (kernel.state.workspace === 'shared' && member.kind === 'general' && member.paths?.length) {
      extensionFactories.push(createWorkerPathGuard(workDir, member.name, member.paths))
    }

    const services = await createAgentSessionServices({
      cwd: workDir,
      agentDir,
      settingsManager: childSettings,
      modelRuntime,
      resourceLoaderOptions: {
        noExtensions: true,
        noSkills: true,
        noPromptTemplates: true,
        noThemes: true,
        noContextFiles: true,
        ...(extensionFactories.length > 0 ? { extensionFactories } : {}),
        systemPrompt: workerSystemPrompt(member, kernel.state, peerNames, targetMember),
      },
    })

    const model = resolveSubagentModel(modelRuntime, parentSession, member.model)
    if (!model) throw new Error(`工蜂 @${member.name} 找不到可用模型`)
    member.model = String(model.name || model.id || member.model)

    const parentTools = typeof parentSession?.getActiveToolNames === 'function'
      ? parentSession.getActiveToolNames()
      : []
    const shellTool = parentTools.includes('powershell') && !parentTools.includes('bash')
      ? 'powershell'
      : 'bash'
    const readOnly = ['read', 'grep', 'find', 'ls']
    const tools = member.kind === 'general'
      ? [...readOnly, 'edit', 'write', shellTool]
      : member.kind === 'verifier'
        ? [...readOnly, shellTool]
        : readOnly

    const customTools = [
      {
        name: 'board_post',
        label: '留言板发帖',
        description: '向蜂群公共留言板发帖。intent="question" 会唤醒被点名同伴，intent="inform" 仅同步信息。',
        parameters: {
          type: 'object',
          properties: {
            to: { type: 'array', items: { type: 'string' }, description: '收件人名称数组（如 ["coordinator"]、["backend"] 或 ["all"]）' },
            intent: { type: 'string', enum: ['question', 'inform'] },
            text: { type: 'string', minLength: 1 },
          },
          required: ['to', 'intent', 'text'],
        },
        async execute(_id, params) {
          const chain = member._callChain instanceof Set ? member._callChain : new Set()
          const { post, wake, downgradeNote } = kernel.postBoard({
            from: member.name,
            to: params.to,
            intent: params.intent,
            text: params.text,
            triggeredBy: member._triggeredBy || null,
            callChain: chain,
          })
          if (wake.length > 0) {
            const nextChain = new Set([...chain, member.name])
            const prevAction = member.currentAction
            kernel.updateWorkerStatus(member.name, {
              status: 'waiting',
              statusDetail: `等待 ${wake.map((w) => `@${w}`).join('、')} 回复`,
              currentAction: `等待 ${wake.map((w) => `@${w}`).join('、')} 回复`,
            })
            let peerReplies = []
            try {
              peerReplies = await Promise.all(
                wake.map((peer) =>
                  enqueueWorkerTurn(peer, `来自 @${member.name} 的提问：\n${params.text}`, member.name, undefined, nextChain),
                ),
              )
            } finally {
              if (kernel.isRunning() && member.status === 'waiting') {
                kernel.updateWorkerStatus(member.name, {
                  status: 'working',
                  statusDetail: '',
                  currentAction: prevAction || '继续处理任务…',
                })
              }
            }
            const summary = peerReplies.map((r) => `@${r.name}: ${r.text}`).join('\n\n')
            return {
              content: [{ type: 'text', text: `已发帖 #${post.seq}${downgradeNote}\n\n收到同伴回复：\n${summary}` }],
              details: { seq: post.seq, woken: wake },
            }
          }
          return {
            content: [{ type: 'text', text: `已发帖 #${post.seq}${downgradeNote}` }],
            details: { seq: post.seq, woken: wake },
          }
        },
      },
      {
        name: 'board_read',
        label: '查看留言板',
        description: '读取蜂群公共留言板帖子，可按发帖人、点名或关键词筛选。',
        parameters: {
          type: 'object',
          properties: {
            from: { type: 'string' },
            mentions: { type: 'string' },
            afterSeq: { type: 'number' },
            query: { type: 'string' },
            limit: { type: 'number', minimum: 1, maximum: 100 },
          },
        },
        async execute(_id, params) {
          const posts = kernel.readBoard(params)
          const text = posts.length === 0
            ? '留言板暂无匹配帖子。'
            : posts.map((p) => `#${p.seq} @${p.from} → ${p.to.map((t) => `@${t}`).join(', ')} [${p.intent}]: ${p.text}`).join('\n')
          return { content: [{ type: 'text', text }], details: { count: posts.length } }
        },
      },
    ]

    const thinkingLevel = typeof parentSession?.thinkingLevel === 'string'
      ? parentSession.thinkingLevel
      : undefined
    const { session } = await createAgentSessionFromServices({
      services,
      sessionManager: SessionManager.inMemory(workDir),
      model,
      ...(thinkingLevel ? { thinkingLevel } : {}),
      tools,
      customTools,
    })

    workerSessions.set(member.name, session)
    return session
  }

  /**
   * Serializes turns per worker so concurrent peer questions or direct user instructions
   * never collide on the same Pi `AgentSession`.
   */
  function enqueueWorkerTurn(name, promptText, triggeredBy, parentSignal, callChain = new Set()) {
    const clean = normalizeWorkerName(name)
    const prev = workerQueues.get(clean) ?? Promise.resolve()
    const next = prev.then(() => runWorkerTurn(clean, promptText, triggeredBy, parentSignal, callChain))
    workerQueues.set(clean, next.catch(() => undefined))
    return next
  }

  async function runWorkerTurn(name, promptText, triggeredBy, parentSignal, callChain = new Set()) {
    const member = kernel.getMember(name)
    if (!member || member.status === 'retired' || !kernel.isRunning()) {
      return { name, ok: false, text: '工蜂已退役或蜂群未在运行。' }
    }
    const parentSession = getSession?.() ?? null
    const modelRuntime = getModelRuntime?.() ?? null
    const startedAt = Date.now()
    const ctrl = new AbortController()
    activeAborts.set(name, ctrl)
    const onParentAbort = () => ctrl.abort()
    parentSignal?.addEventListener('abort', onParentAbort, { once: true })

    member._triggeredBy = triggeredBy || 'coordinator'
    member._callChain = callChain
    member.pausedPrompt = promptText
    kernel.updateWorkerStatus(name, {
      status: 'working',
      statusDetail: '',
      currentAction: '正在分析任务…',
    })

    let session
    let unsub = null
    let lastText = ''
    let stepCount = 0
    const stepMap = new Map()
    const maxSteps = member.kind === 'general' ? 18 : 12

    try {
      session = await ensureWorkerSession(member, parentSession, modelRuntime)
      const onAbort = () => session.abort?.().catch(() => undefined)
      ctrl.signal.addEventListener('abort', onAbort, { once: true })

      unsub = typeof session.subscribe === 'function'
        ? session.subscribe((event) => {
            if (event.type === 'tool_execution_start') {
              stepCount += 1
              const tool = String(event.toolName ?? 'tool')
              const summary = summarizeChildTool(tool, event.args)
              const entry = kernel.recordWorkerStepStart(name, { tool, summary })
              if (event.toolCallId && entry) stepMap.set(event.toolCallId, entry)
              if (stepCount > maxSteps) session.abort?.().catch(() => undefined)
            } else if (event.type === 'tool_execution_end') {
              const entry = event.toolCallId ? stepMap.get(event.toolCallId) : null
              kernel.recordWorkerStepEnd(name, entry, event.isError)
            } else if (event.type === 'message_end' && event.message?.role === 'assistant') {
              const text = extractMessageText(event.message)
              if (text) lastText = text
              const added = usageTokens(event.message.usage)
              if (added > 0) {
                kernel.addWorkerTokens(name, added)
                recordBackgroundUsage({
                  agentDir,
                  kind: 'subagent',
                  model: session.model,
                  response: event.message,
                })
              }
            }
          })
        : null

      await session.prompt(promptText)
      const elapsed = Date.now() - startedAt
      member.durationMs += elapsed

      if (ctrl.signal.aborted || !kernel.isRunning()) {
        kernel.updateWorkerStatus(name, { status: 'idle', currentAction: '', statusDetail: '' })
        return { name, ok: false, text: '已暂停' }
      }

      member.pausedPrompt = ''
      const reply = lastText.trim() || '已完成本轮执行。'
      member.lastReply = reply

      if (member._copy) {
        const measured = await measureWorkingCopy(member._copy).catch(() => ({ files: [], hash: '', dirty: false }))
        kernel.recordWorkerCopy(name, measured)
      }

      if (member.kind === 'verifier' && isVerifierPassReply(reply)) {
        if (member.targetWorker) {
          kernel.markWorkerVerified(member.targetWorker)
        } else {
          for (const other of kernel.state?.members ?? []) {
            if (other.name !== name && other.unlandedFiles.length > 0 && member.brief.includes(other.name)) {
              kernel.markWorkerVerified(other.name)
            }
          }
        }
      }

      kernel.updateWorkerStatus(name, {
        status: 'idle',
        currentAction: '',
        statusDetail: '',
      })
      kernel.postBoard({
        from: name,
        to: [triggeredBy || 'coordinator'],
        intent: 'inform',
        text: reply,
      })
      return { name, ok: true, text: reply, unlanded: member.unlandedFiles }
    } catch (error) {
      const elapsed = Date.now() - startedAt
      member.durationMs += elapsed
      const aborted = ctrl.signal.aborted || !kernel.isRunning()
      const errMsg = error instanceof Error ? error.message : String(error)
      if (!aborted) member.pausedPrompt = ''
      kernel.updateWorkerStatus(name, {
        status: aborted ? 'idle' : 'blocked',
        statusDetail: aborted ? '' : errMsg.slice(0, 120),
        currentAction: '',
      })
      if (!aborted) {
        kernel.postBoard({
          from: name,
          to: ['coordinator'],
          intent: 'inform',
          text: `执行受阻：${errMsg.slice(0, 400)}`,
        })
      }
      return { name, ok: false, text: aborted ? '已暂停' : errMsg }
    } finally {
      parentSignal?.removeEventListener('abort', onParentAbort)
      activeAborts.delete(name)
      try { unsub?.() } catch { /* ignore */ }
    }
  }

  function serialLand(workerName) {
    const op = landChain.then(async () => {
      const member = kernel.getMember(workerName)
      if (!member) return { ok: false, error: `找不到工蜂 @${workerName}` }
      if (!member._copy) return { ok: false, error: `@${workerName} 没有独立工作副本（可能为只读或共用目录模式）。` }
      const landingId = `land-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 6)}`
      const res = await landWorkingCopy(cwd, member._copy, landingId)
      if (res.status === 'clean') {
        member.unlandedFiles = []
        kernel.persist()
        kernel.emit(true)
        return { ok: true, status: 'clean', files: [], message: `@${workerName} 当前没有未落地的改动。` }
      }
      if (res.status === 'conflicted') {
        kernel.updateWorkerStatus(workerName, {
          status: 'blocked',
          statusDetail: `同步冲突 · ${res.conflicts.length} 个文件`,
        })
        kernel.recordLanding({
          id: landingId,
          worker: workerName,
          kind: 'conflicted',
          status: 'conflicted',
          files: res.conflicts,
          verified: member.verified,
          note: res.message,
        })
        kernel.postSystem(`@${workerName} 落地冲突：${res.conflicts.join(', ')}`)
        return { ok: false, status: 'conflicted', files: res.conflicts, error: res.message }
      }
      const verifiedState = member.verified
      member.unlandedFiles = []
      member.statusDetail = ''
      if (member.status === 'blocked') member.status = 'idle'
      kernel.recordLanding({
        id: res.landingId,
        worker: workerName,
        kind: 'landed',
        status: 'applied',
        files: res.files,
        verified: verifiedState,
        undo: res.undo,
      })
      kernel.postSystem(`@${workerName} 的 ${res.files.length} 个文件改动已落地主目录。`)
      return { ok: true, status: 'landed', landingId: res.landingId, files: res.files }
    })
    landChain = op.catch(() => undefined)
    return op
  }

  async function cleanupCleanCopies() {
    for (const m of kernel.state?.members ?? []) {
      if (m._copy && (!m.unlandedFiles || m.unlandedFiles.length === 0)) {
        await discardWorkingCopy(m._copy)
        m._copy = null
      }
    }
  }

  const controller = {
    getView: () => kernel.snapshot(),
    syncSession: (sessionId) => kernel.setSessionId(sessionId),
    handleAction: async (action) => {
      switch (action?.kind) {
        case 'get_view':
          return { ok: true, view: kernel.snapshot() }
        case 'pause':
          abortAllWorkers()
          try { await getSession?.()?.abort?.() } catch { /* ignore */ }
          kernel.pause()
          return { ok: true, view: kernel.snapshot() }
        case 'resume': {
          kernel.resume()
          // Automatically resume any workers interrupted mid-turn when paused.
          const toResume = (kernel.state?.members ?? []).filter(
            (m) => m.status !== 'retired' && m.pausedPrompt,
          )
          for (const m of toResume) {
            const prompt = m.pausedPrompt
            m.pausedPrompt = ''
            void enqueueWorkerTurn(m.name, `蜂群已恢复，请继续完成此前任务：\n${prompt}`, 'coordinator', undefined)
          }
          return { ok: true, view: kernel.snapshot() }
        }
        case 'end': {
          abortAllWorkers()
          for (const m of kernel.state?.members ?? []) {
            await disposeWorkerSession(m.name)
          }
          await cleanupCleanCopies()
          kernel.end(action.summary || '用户手动结束了本次蜂群协作。')
          return { ok: true, view: kernel.snapshot() }
        }
        case 'direct_message': {
          const target = String(action.to || 'all').replace(/^@+/, '')
          const text = String(action.text || '').trim()
          if (!text) return { ok: false, error: '消息内容不能为空' }
          if (kernel.state?.phase === 'paused') kernel.resume()
          const { wake } = kernel.postBoard({
            from: 'user',
            to: [target],
            intent: 'question',
            text,
          })
          for (const w of wake) {
            void enqueueWorkerTurn(w, `来自用户的直接指示：\n${text}`, 'user', undefined)
          }
          return { ok: true, view: kernel.snapshot() }
        }
        case 'land': {
          const res = await serialLand(action.worker)
          return { ...res, view: kernel.snapshot() }
        }
        case 'undo_landing': {
          const undo = kernel.undoMap.get(action.landingId)
          const res = await undoLanding(cwd, undo)
          if (res.ok) {
            kernel.markLandingUndone(action.landingId)
            kernel.postSystem(`已撤销落地记录 ${action.landingId}。`)
          }
          return { ...res, view: kernel.snapshot() }
        }
        case 'discard': {
          const member = kernel.getMember(action.worker)
          if (!member) return { ok: false, error: '未找到该工蜂' }
          if (member._copy) {
            const files = [...member.unlandedFiles]
            await discardWorkingCopy(member._copy)
            member._copy = null
            member.unlandedFiles = []
            kernel.recordLanding({
              id: `discard-${Date.now().toString(36)}`,
              worker: member.name,
              kind: 'discarded',
              status: 'discarded',
              files,
              verified: member.verified,
              note: '用户丢弃了未落地改动',
            })
            kernel.postSystem(`@${member.name} 的未落地改动已丢弃。`)
          }
          return { ok: true, view: kernel.snapshot() }
        }
        default:
          return { ok: false, error: `未知蜂巢操作：${action?.kind}` }
      }
    },
  }
  onController?.(controller)

  return (pi) => {
    pi.on('session_start', () => {
      explicitSwarmPending = false
      awaitingExplicitSpawn = false
      const sid = getSession?.()?.sessionManager?.getSessionId?.() ?? ''
      kernel.setSessionId(sid)
    })
    pi.on('session_shutdown', async () => {
      abortAllWorkers()
      kernel.dispose()
      for (const name of [...workerSessions.keys()]) {
        await disposeWorkerSession(name)
      }
    })
    pi.on('agent_start', () => {
      if (kernel.isRunning()) kernel.setQueenStatus('thinking')
    })
    pi.on('agent_end', () => {
      if (kernel.isRunning()) kernel.setQueenStatus('standby')
    })
    pi.on('input', (event) => {
      const text = typeof event?.text === 'string' ? event.text.trim() : ''
      if (!isExplicitSwarmPrompt(text)) return undefined
      explicitSwarmPending = true
      const cleaned = text.replace(/^\/(swarm|蜂巢)\s*/i, '').trim()
      if (cleaned) {
        // 保留用户原始的 `/swarm ...` 前缀，既让历史气泡可见，也让模型确认是用户显式触发。
        return undefined
      }
      return {
        action: 'transform',
        text: `${text} 请启动蜂巢模式：先简明询问我本次要并行拆解的目标，或根据上下文给出分工建议。`,
        ...(event.images ? { images: event.images } : {}),
      }
    })
    pi.on('before_agent_start', (event) => {
      const sid = getSession?.()?.sessionManager?.getSessionId?.() ?? ''
      if (sid) kernel.setSessionId(sid)
      if (event.messageType !== 'user' && event.message?.customType !== 'piazza-resume') return
      const prompt = typeof event.prompt === 'string' ? event.prompt.trim() : ''
      const triggeredNow = explicitSwarmPending || isExplicitSwarmPrompt(prompt)
      explicitSwarmPending = false
      const continuing = isSwarmContinuation(prompt, event)
      if (triggeredNow) {
        awaitingExplicitSpawn = true
      } else if (!continuing) {
        awaitingExplicitSpawn = false
      }
      const explicitSwarm = triggeredNow
        || (continuing && (awaitingExplicitSpawn || branchAwaitingExplicitSwarm(getSession?.())))
      let nextSystem = typeof event.systemPrompt === 'string' ? event.systemPrompt : ''
      if (!nextSystem.includes(SWARM_COORDINATOR_POLICY)) {
        nextSystem = `${nextSystem}\n\n${SWARM_COORDINATOR_POLICY}`
      }
      if (explicitSwarm && !nextSystem.includes(EXPLICIT_SWARM_DIRECTIVE)) {
        nextSystem = `${nextSystem}\n\n${EXPLICIT_SWARM_DIRECTIVE}`
      }
      return { systemPrompt: nextSystem }
    })

    pi.registerTool({
      name: 'swarm_spawn',
      label: '蜂巢派工',
      description: '开启或扩展蜂巢协作，同时派出多名并行工蜂（general / readonly / verifier），并声明总目标与任务清单。',
      promptSnippet: 'swarm_spawn: 作为蜂后开启或扩展蜂巢，并行派出多名带隔离工作副本与共享留言板的工蜂',
      parameters: {
        type: 'object',
        properties: {
          goal: { type: 'string', minLength: 1, description: '本次蜂群总目标（简洁中文一行）' },
          workspace: {
            type: 'string',
            enum: ['copy', 'shared'],
            description: '工作区隔离方式：copy（默认，独立 Git worktree/副本）或 shared（共用目录+paths 声明）',
          },
          tasks: {
            type: 'array',
            items: {
              type: 'object',
              properties: {
                title: { type: 'string', minLength: 1 },
                worker: { type: 'string' },
              },
              required: ['title'],
            },
          },
          workers: {
            type: 'array',
            minItems: 1,
            maxItems: 8,
            items: {
              type: 'object',
              properties: {
                name: { type: 'string', description: '简短唯一英文/数字标识（如 frontend、backend、checker）' },
                kind: { type: 'string', enum: ['general', 'readonly', 'verifier'] },
                title: { type: 'string', description: '中文短标题' },
                brief: { type: 'string', minLength: 1, description: '完整自包含的任务简报' },
                model: { type: 'string' },
                paths: { type: 'array', items: { type: 'string' } },
                targetWorker: {
                  type: 'string',
                  description: '当 kind="verifier" 时可选填写被核实的工蜂名称，自动挂载到其独立工作副本审查未落地改动',
                },
              },
              required: ['name', 'kind', 'brief'],
            },
          },
        },
        required: ['goal', 'workers'],
      },
      async execute(_id, params, signal, onUpdate) {
        awaitingExplicitSpawn = false
        const sid = getSession?.()?.sessionManager?.getSessionId?.() ?? ''
        if (sid) kernel.setSessionId(sid)
        const state = kernel.ensureSwarm({ goal: params.goal, workspace: params.workspace })
        if (state.phase === 'paused') kernel.resume()

        const existingClaims = kernel.getPathClaims()
        const spawned = []

        for (const spec of params.workers ?? []) {
          const name = normalizeWorkerName(spec.name)
          if (!name) throw new Error(`无效工蜂名称：${spec.name}`)
          const kind = normalizeKind(spec.kind)
          let claimedPaths = []
          let copy = null

          if (kind === 'general') {
            if (state.workspace === 'shared') {
              const check = validatePathClaims(existingClaims, name, spec.paths)
              if (!check.ok) throw new Error(check.error)
              claimedPaths = check.paths
              existingClaims.set(name, claimedPaths)
            } else {
              copy = await openWorkingCopy(cwd, agentDir, state.id, name)
            }
          }

          const member = kernel.addWorker({
            name,
            kind,
            title: spec.title || name,
            brief: spec.brief,
            model: spec.model || '',
            paths: claimedPaths,
            workingCopy: copy,
            targetWorker: spec.targetWorker || '',
          })
          spawned.push(member)
        }

        const taskOps = []
        if (Array.isArray(params.tasks) && params.tasks.length > 0) {
          for (const t of params.tasks) {
            taskOps.push({ action: 'add', title: t.title, worker: t.worker })
          }
        } else {
          for (const m of spawned) {
            taskOps.push({ action: 'add', title: m.title, worker: m.name })
          }
        }
        kernel.syncTasks(taskOps)
        onUpdate?.({
          content: [{ type: 'text', text: `已派出 ${spawned.length} 只工蜂并行执行：${spawned.map((m) => `@${m.name}`).join('、')}` }],
          details: { swarmId: state.id, swarm: kernel.snapshot() },
        })

        const results = await Promise.all(
          spawned.map((m) => enqueueWorkerTurn(m.name, m.brief, 'coordinator', signal)),
        )
        const report = results
          .map((r) => {
            const filesNote = r.unlanded?.length ? `（未落地改动：${r.unlanded.join(', ')}）` : ''
            return `### @${r.name} ${r.ok ? '已完成' : '受阻'}${filesNote}\n${r.text}`
          })
          .join('\n\n')
        return {
          content: [{ type: 'text', text: report }],
          details: { swarmId: state.id, workers: spawned.map((m) => m.name), swarm: kernel.snapshot() },
        }
      },
    })

    pi.registerTool({
      name: 'swarm_tasks',
      label: '更新蜂群任务',
      description: '新增、更新状态（pending / in_progress / done / cancelled）或改派蜂群任务清单。',
      parameters: {
        type: 'object',
        properties: {
          operations: {
            type: 'array',
            items: {
              type: 'object',
              properties: {
                action: { type: 'string', enum: ['add', 'update'] },
                id: { type: 'number' },
                title: { type: 'string' },
                worker: { type: 'string' },
                status: { type: 'string', enum: ['pending', 'in_progress', 'done', 'cancelled'] },
              },
            },
          },
        },
        required: ['operations'],
      },
      async execute(_id, params) {
        const tasks = kernel.syncTasks(params.operations)
        const lines = tasks.map((t) => `#${t.id} [${t.status}] ${t.title}${t.worker ? ` (@${t.worker})` : ''}`)
        return { content: [{ type: 'text', text: lines.join('\n') || '任务列表为空。' }] }
      },
    })

    pi.registerTool({
      name: 'board_post',
      label: '蜂群留言板发帖',
      description: '作为蜂后在共享留言板发帖。向工蜂发送 intent="question" 会唤醒该工蜂执行返工或追问并返回其结果。',
      parameters: {
        type: 'object',
        properties: {
          to: { type: 'array', items: { type: 'string' } },
          intent: { type: 'string', enum: ['question', 'inform'] },
          text: { type: 'string', minLength: 1 },
        },
        required: ['to', 'intent', 'text'],
      },
      async execute(_id, params, signal) {
        const { post, wake } = kernel.postBoard({
          from: 'coordinator',
          to: params.to,
          intent: params.intent,
          text: params.text,
        })
        if (wake.length === 0) {
          return { content: [{ type: 'text', text: `已发帖 #${post.seq}` }] }
        }
        const replies = await Promise.all(
          wake.map((w) => enqueueWorkerTurn(w, `来自蜂后的追问/指令：\n${params.text}`, 'coordinator', signal)),
        )
        const digest = replies.map((r) => `### @${r.name}\n${r.text}`).join('\n\n')
        return { content: [{ type: 'text', text: `已发帖 #${post.seq} 并收到回应：\n\n${digest}` }] }
      },
    })

    pi.registerTool({
      name: 'board_read',
      label: '读取蜂群留言板',
      description: '按发帖人、收件人或关键词检索蜂群公共留言板。',
      parameters: {
        type: 'object',
        properties: {
          from: { type: 'string' },
          mentions: { type: 'string' },
          afterSeq: { type: 'number' },
          query: { type: 'string' },
          limit: { type: 'number', minimum: 1, maximum: 100 },
        },
      },
      async execute(_id, params) {
        const posts = kernel.readBoard(params)
        const text = posts.length === 0
          ? '留言板暂无匹配帖子。'
          : posts.map((p) => `#${p.seq} @${p.from} → ${p.to.map((t) => `@${t}`).join(', ')} [${p.intent}]: ${p.text}`).join('\n')
        return { content: [{ type: 'text', text }] }
      },
    })

    pi.registerTool({
      name: 'swarm_land',
      label: '落地工蜂改动',
      description: '将指定工蜂独立工作副本里的代码改动安全合回当前主项目目录，并生成可撤销的落地记录。',
      parameters: {
        type: 'object',
        properties: {
          worker: { type: 'string', minLength: 1 },
        },
        required: ['worker'],
      },
      async execute(_id, params) {
        const res = await serialLand(params.worker)
        if (!res.ok) {
          return {
            content: [{ type: 'text', text: res.error || '落地失败' }],
            isError: true,
          }
        }
        return {
          content: [{
            type: 'text',
            text: res.files?.length
              ? `已将 @${params.worker} 的 ${res.files.length} 个文件落地主目录：${res.files.join(', ')}`
              : res.message,
          }],
        }
      },
    })

    pi.registerTool({
      name: 'swarm_remove',
      label: '退役工蜂',
      description: '退役不再需要的工蜂，并显式处理其未落地改动（land 或 discard）。',
      parameters: {
        type: 'object',
        properties: {
          worker: { type: 'string', minLength: 1 },
          changes: { type: 'string', enum: ['land', 'discard'] },
        },
        required: ['worker'],
      },
      async execute(_id, params) {
        const member = kernel.getMember(params.worker)
        if (!member) return { content: [{ type: 'text', text: `未找到工蜂 @${params.worker}` }], isError: true }
        if (member.unlandedFiles.length > 0) {
          if (params.changes === 'land') {
            const res = await serialLand(member.name)
            if (!res.ok) return { content: [{ type: 'text', text: res.error }], isError: true }
          } else if (params.changes === 'discard') {
            const files = [...member.unlandedFiles]
            if (member._copy) await discardWorkingCopy(member._copy)
            member._copy = null
            kernel.recordLanding({
              id: `discard-${Date.now().toString(36)}`,
              worker: member.name,
              kind: 'discarded',
              status: 'discarded',
              files,
              verified: member.verified,
            })
          } else {
            return {
              content: [{ type: 'text', text: `@${member.name} 还有未落地改动（${member.unlandedFiles.join(', ')}），请指定 changes="land" 或 "discard"。` }],
              isError: true,
            }
          }
        }
        if (member._copy) {
          await discardWorkingCopy(member._copy)
          member._copy = null
        }
        await disposeWorkerSession(member.name)
        kernel.retireWorker(member.name)
        return { content: [{ type: 'text', text: `工蜂 @${member.name} 已退役。` }] }
      },
    })

    pi.registerTool({
      name: 'swarm_end',
      label: '结束蜂群',
      description: '汇总本次蜂群协作成果、关闭所有活跃工蜂并恢复为普通会话。',
      parameters: {
        type: 'object',
        properties: {
          summary: { type: 'string', minLength: 1, description: '给用户的简明成果总结' },
          unfinished: { type: 'array', items: { type: 'number' }, description: '未完成任务编号列表' },
        },
        required: ['summary'],
      },
      async execute(_id, params) {
        abortAllWorkers()
        for (const m of kernel.state?.members ?? []) {
          await disposeWorkerSession(m.name)
        }
        await cleanupCleanCopies()
        kernel.end(params.summary, params.unfinished)
        return { content: [{ type: 'text', text: `蜂群已结束：${params.summary}` }] }
      },
    })
  }
}
