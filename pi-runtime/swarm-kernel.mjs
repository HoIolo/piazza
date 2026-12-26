import { existsSync, mkdirSync, readFileSync, renameSync, unlinkSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const MAX_BOARD_POSTS = 200
const MAX_WORKER_STEPS = 24
const MAX_PEER_QUESTIONS = 3

function clip(value, limit) {
  const s = String(value ?? '')
  return s.length <= limit ? s : `${s.slice(0, limit)}…`
}

export function normalizeWorkerName(raw) {
  const clean = String(raw ?? '')
    .trim()
    .toLowerCase()
    .replace(/^@+/, '')
    .replace(/[^a-z0-9_-]/g, '-')
    .replace(/^-+|-+$/g, '')
    .slice(0, 28)
  if (!clean || ['coordinator', 'all', 'user', 'queen'].includes(clean)) return ''
  return clean
}

export function normalizeKind(raw) {
  const lower = String(raw ?? '').trim().toLowerCase()
  if (['general', 'readonly', 'verifier'].includes(lower)) return lower
  if (lower === 'worker') return 'general'
  if (lower === 'explore') return 'readonly'
  if (lower === 'review' || lower === 'checker') return 'verifier'
  return 'general'
}

export class SwarmKernel {
  constructor({ agentDir, sessionId, onChange }) {
    this.agentDir = agentDir
    this.sessionId = sessionId || ''
    this.onChange = onChange
    this.state = null
    this.undoMap = new Map()
    this.peerQuestions = new Map()
    this.lastEmitAt = 0
    this.emitTimer = null
    this.loadPersisted()
  }

  dispose() {
    if (this.emitTimer) {
      clearTimeout(this.emitTimer)
      this.emitTimer = null
    }
  }

  setSessionId(sessionId) {
    const next = String(sessionId || '')
    if (next === this.sessionId) return
    this.sessionId = next
    this.state = null
    this.undoMap.clear()
    this.peerQuestions.clear()
    this.loadPersisted()
    this.emit(true)
  }

  storePath() {
    if (!this.agentDir || !this.sessionId) return null
    const safe = this.sessionId.replace(/[^a-zA-Z0-9._-]/g, '_')
    return join(this.agentDir, 'swarms', `${safe}.json`)
  }

  loadPersisted() {
    const file = this.storePath()
    if (!file || !existsSync(file)) return
    try {
      const parsed = JSON.parse(readFileSync(file, 'utf8'))
      if (!parsed || typeof parsed !== 'object' || !parsed.id) return

      // After an app restart, an active swarm wakes in paused state with changes preserved.
      if (parsed.phase === 'running') {
        parsed.phase = 'paused'
        parsed.queen = { status: 'paused' }
      }
      const members = Array.isArray(parsed.members) ? parsed.members : []
      for (const m of members) {
        if (m.status === 'working' || m.status === 'queued' || m.status === 'waiting') {
          m.status = 'idle'
          m.currentAction = ''
        }
        if (m._copy?.workspace && !existsSync(m._copy.workspace)) {
          m._copy = null
          m.unlandedFiles = []
        }
        m.steps = Array.isArray(m.steps) ? m.steps : []
        m.paths = Array.isArray(m.paths) ? m.paths : []
        m.unlandedFiles = Array.isArray(m.unlandedFiles) ? m.unlandedFiles : []
        m.brief = typeof m.brief === 'string' ? m.brief : ''
        m.targetWorker = typeof m.targetWorker === 'string' ? m.targetWorker : ''
        m.pausedPrompt = typeof m.pausedPrompt === 'string' ? m.pausedPrompt : ''
        m.lastVerifiedHash = typeof m.lastVerifiedHash === 'string' ? m.lastVerifiedHash : ''
        m.lastCopyHash = typeof m.lastCopyHash === 'string' ? m.lastCopyHash : ''
        m.startedAt = Number.isFinite(Number(m.startedAt)) ? Number(m.startedAt) : (parsed.startedAt || Date.now())
        m.durationMs = Number.isFinite(Number(m.durationMs)) ? Number(m.durationMs) : 0
      }

      const tasks = Array.isArray(parsed.tasks) ? parsed.tasks : []
      const board = Array.isArray(parsed.board) ? parsed.board : []
      const landings = Array.isArray(parsed.landings) ? parsed.landings : []

      this.undoMap.clear()
      for (const rec of landings) {
        const undo = rec._undo
        if (rec.status === 'applied' && undo?.backupDir && existsSync(undo.backupDir)) {
          this.undoMap.set(rec.id, undo)
          rec.canUndo = true
        } else {
          rec.canUndo = false
        }
        delete rec._undo
      }

      this.peerQuestions.clear()
      if (parsed._peerQuestions && typeof parsed._peerQuestions === 'object') {
        for (const [k, v] of Object.entries(parsed._peerQuestions)) {
          if (Number.isFinite(Number(v)) && Number(v) > 0) {
            this.peerQuestions.set(k, Math.round(Number(v)))
          }
        }
      }

      const maxTaskId = tasks.reduce((max, t) => Math.max(max, Number(t.id) || 0), 0)
      const maxPostSeq = board.reduce((max, p) => Math.max(max, Number(p.seq) || 0), 0)
      parsed.nextTaskId = Number.isFinite(Number(parsed.nextTaskId))
        ? Math.max(Number(parsed.nextTaskId), maxTaskId + 1)
        : maxTaskId + 1
      parsed.nextPostSeq = Number.isFinite(Number(parsed.nextPostSeq))
        ? Math.max(Number(parsed.nextPostSeq), maxPostSeq + 1)
        : maxPostSeq + 1
      parsed.members = members
      parsed.tasks = tasks
      parsed.board = board
      parsed.landings = landings
      parsed.queen = parsed.queen && typeof parsed.queen === 'object' ? parsed.queen : { status: 'standby' }
      delete parsed._peerQuestions

      this.state = parsed
    } catch {
      // Ignore corrupt persisted swarm file.
    }
  }

  serializePersisted() {
    const view = this.snapshot()
    if (!view || !this.state) return null
    return {
      version: 1,
      ...view,
      nextTaskId: this.state.nextTaskId,
      nextPostSeq: this.state.nextPostSeq,
      _peerQuestions: Object.fromEntries(this.peerQuestions.entries()),
      members: this.state.members.map((m) => ({
        name: m.name,
        kind: m.kind,
        title: m.title,
        brief: m.brief || '',
        targetWorker: m.targetWorker || '',
        pausedPrompt: m.pausedPrompt || '',
        model: m.model,
        colorIndex: m.colorIndex,
        status: m.status,
        statusDetail: m.statusDetail,
        currentAction: m.currentAction,
        paths: m.paths,
        tokens: m.tokens,
        stepCount: m.stepCount,
        steps: m.steps.map((s) => ({
          tool: s.tool,
          summary: s.summary,
          running: false,
          isError: s.isError,
          durationMs: s.durationMs,
        })),
        unlandedFiles: m.unlandedFiles,
        verified: m.verified,
        lastVerifiedHash: m.lastVerifiedHash || '',
        lastCopyHash: m.lastCopyHash || '',
        startedAt: m.startedAt,
        durationMs: m.durationMs,
        lastReply: m.lastReply || '',
        _copy: m._copy
          ? {
              id: m._copy.id,
              workspace: m._copy.workspace,
              parent: m._copy.parent,
              sourceRoot: m._copy.sourceRoot,
              isWorktree: Boolean(m._copy.isWorktree),
            }
          : null,
      })),
      landings: this.state.landings.map((l) => {
        const undo = this.undoMap.get(l.id)
        return {
          ...l,
          canUndo: Boolean(undo && l.status === 'applied'),
          ...(undo ? { _undo: undo } : {}),
        }
      }),
    }
  }

  persist() {
    const file = this.storePath()
    if (!file || !this.state) return
    const payload = this.serializePersisted()
    if (!payload) return
    const dir = join(this.agentDir, 'swarms')
    const tmp = `${file}.${process.pid}.${Date.now()}.tmp`
    try {
      mkdirSync(dir, { recursive: true })
      writeFileSync(tmp, JSON.stringify(payload, null, 2), 'utf8')
      renameSync(tmp, file)
    } catch {
      try { unlinkSync(tmp) } catch { /* ignore */ }
    }
  }

  emit(immediate = false) {
    if (typeof this.onChange !== 'function') return
    if (immediate) {
      if (this.emitTimer) {
        clearTimeout(this.emitTimer)
        this.emitTimer = null
      }
      this.lastEmitAt = Date.now()
      this.onChange(this.snapshot())
      return
    }
    const elapsed = Date.now() - this.lastEmitAt
    if (elapsed >= 80) {
      this.lastEmitAt = Date.now()
      this.onChange(this.snapshot())
    } else if (!this.emitTimer) {
      this.emitTimer = setTimeout(() => {
        this.emitTimer = null
        this.lastEmitAt = Date.now()
        this.onChange(this.snapshot())
      }, 80 - elapsed)
    }
  }

  isRunning() {
    return this.state?.phase === 'running'
  }

  hasActiveSwarm() {
    return this.state != null && this.state.phase !== 'ended'
  }

  ensureSwarm({ goal, workspace = 'copy' }) {
    if (this.state && this.state.phase !== 'ended') {
      if (goal) this.state.goal = clip(goal, 160)
      return this.state
    }
    const now = Date.now()
    this.undoMap.clear()
    this.peerQuestions.clear()
    this.state = {
      id: `swarm-${now.toString(36)}`,
      phase: 'running',
      goal: clip(goal || '多工蜂协作任务', 160),
      workspace: workspace === 'shared' ? 'shared' : 'copy',
      startedAt: now,
      endedAt: null,
      summary: '',
      queen: { status: 'thinking' },
      members: [],
      tasks: [],
      board: [],
      landings: [],
      nextTaskId: 1,
      nextPostSeq: 1,
    }
    this.postSystem(`蜂群已开启：${this.state.goal}`)
    this.persist()
    this.emit(true)
    return this.state
  }

  setQueenStatus(status) {
    if (!this.state) return
    this.state.queen.status = status
    this.emit(false)
  }

  addWorker({ name, kind, title, brief, model, paths = [], workingCopy = null, targetWorker = '' }) {
    if (!this.state) throw new Error('尚未创建蜂群')
    if (this.state.members.some((m) => m.name === name)) {
      throw new Error(`工蜂 @${name} 已存在，请换一个唯一名称。`)
    }
    const member = {
      name,
      kind: normalizeKind(kind),
      title: clip(title || name, 80),
      brief: clip(brief, 1_200),
      targetWorker: targetWorker ? normalizeWorkerName(targetWorker) : '',
      pausedPrompt: '',
      model: clip(model || '', 80),
      colorIndex: this.state.members.length % 16,
      status: 'queued',
      statusDetail: '',
      currentAction: '等待开工…',
      paths: [...paths],
      tokens: 0,
      stepCount: 0,
      steps: [],
      unlandedFiles: [],
      verified: 'unverified',
      lastVerifiedHash: '',
      lastCopyHash: '',
      startedAt: Date.now(),
      durationMs: 0,
      lastReply: '',
      _copy: workingCopy,
    }
    this.state.members.push(member)
    this.postBoard({
      from: 'coordinator',
      to: [name],
      intent: 'question',
      text: clip(brief, 1_000),
    })
    this.persist()
    this.emit(true)
    return member
  }

  getMember(name) {
    const clean = normalizeWorkerName(name)
    return this.state?.members.find((m) => m.name === clean) ?? null
  }

  getPathClaims() {
    const map = new Map()
    for (const m of this.state?.members ?? []) {
      if (m.status !== 'retired' && m.paths?.length) {
        map.set(m.name, m.paths)
      }
    }
    return map
  }

  updateWorkerStatus(name, patch) {
    const member = this.getMember(name)
    if (!member) return
    Object.assign(member, patch)
    this.emit(false)
  }

  recordWorkerStepStart(name, { tool, summary }) {
    const member = this.getMember(name)
    if (!member) return
    member.stepCount += 1
    const entry = {
      tool: clip(tool, 40),
      summary: clip(summary, 120),
      running: true,
      isError: false,
      startedAt: Date.now(),
      durationMs: 0,
    }
    member.steps.push(entry)
    if (member.steps.length > MAX_WORKER_STEPS) member.steps.shift()
    member.currentAction = summary ? `${tool} ${summary}` : tool
    this.emit(false)
    return entry
  }

  recordWorkerStepEnd(name, entry, isError) {
    const member = this.getMember(name)
    if (!member) return
    if (entry) {
      entry.running = false
      entry.isError = Boolean(isError)
      entry.durationMs = Math.max(0, Date.now() - (entry.startedAt || member.startedAt))
    }
    this.emit(false)
  }

  addWorkerTokens(name, added) {
    const member = this.getMember(name)
    if (!member || !(added > 0)) return
    member.tokens += Math.round(added)
    this.emit(false)
  }

  recordWorkerCopy(name, measured) {
    const member = this.getMember(name)
    if (!member) return
    member.unlandedFiles = (measured.files ?? []).map((f) => f.path)
    const nextHash = measured.hash || ''
    if (member.verified === 'verified' && nextHash && nextHash !== member.lastVerifiedHash) {
      member.verified = 'stale'
    }
    member.lastCopyHash = nextHash
    this.persist()
    this.emit(true)
  }

  markWorkerVerified(name) {
    const member = this.getMember(name)
    if (!member) return
    member.verified = 'verified'
    member.lastVerifiedHash = member.lastCopyHash || ''
    this.persist()
    this.emit(true)
  }

  syncTasks(operations) {
    if (!this.state) throw new Error('当前没有活跃蜂群')
    for (const op of operations ?? []) {
      if (op.action === 'add' && op.title) {
        const worker = op.worker ? normalizeWorkerName(op.worker) : null
        this.state.tasks.push({
          id: this.state.nextTaskId++,
          title: clip(op.title, 140),
          worker: worker || null,
          status: op.status || (worker ? 'in_progress' : 'pending'),
        })
      } else if (op.id != null) {
        const task = this.state.tasks.find((t) => t.id === Number(op.id))
        if (!task) continue
        if (op.title) task.title = clip(op.title, 140)
        if (op.worker !== undefined) task.worker = op.worker ? normalizeWorkerName(op.worker) : null
        if (['pending', 'in_progress', 'done', 'cancelled'].includes(op.status)) {
          task.status = op.status
        }
      }
    }
    this.persist()
    this.emit(true)
    return this.state.tasks
  }

  postSystem(text) {
    if (!this.state) return null
    const post = {
      seq: this.state.nextPostSeq++,
      from: 'system',
      to: ['all'],
      intent: 'system',
      text: clip(text, 800),
      ts: Date.now(),
    }
    this.state.board.push(post)
    if (this.state.board.length > MAX_BOARD_POSTS) this.state.board.shift()
    this.emit(true)
    return post
  }

  /**
   * Appends a board post and determines which idle/waiting workers should be woken.
   * Implements echo-cut, call-chain cycle breaking (prevents A->B->C->A deadlocks),
   * and per-pair peer question budget.
   */
  postBoard({ from, to, intent = 'inform', text, triggeredBy = null, callChain = null }) {
    if (!this.state) throw new Error('当前没有活跃蜂群')
    const rawTargets = Array.isArray(to) ? to : [to]
    const targets = [...new Set(rawTargets.map((t) => {
      const lower = String(t ?? '').trim().toLowerCase().replace(/^@+/, '')
      if (['coordinator', 'all', 'user'].includes(lower)) return lower
      return normalizeWorkerName(lower)
    }).filter(Boolean))]
    if (targets.length === 0) targets.push('coordinator')

    let effectiveIntent = intent === 'question' ? 'question' : 'inform'
    let downgradeNote = ''

    const resolvedWorkers = targets.includes('all')
      ? this.state.members.filter((m) => m.status !== 'retired' && m.name !== from).map((m) => m.name)
      : targets.filter((t) => t !== 'coordinator' && t !== 'user' && t !== from)

    if (effectiveIntent === 'question' && from !== 'coordinator' && from !== 'user') {
      const ancestors = callChain instanceof Set ? callChain : new Set(triggeredBy ? [triggeredBy] : [])
      if (triggeredBy) ancestors.add(triggeredBy)
      const cyclic = targets.find((t) => ancestors.has(t)) || resolvedWorkers.find((w) => ancestors.has(w))
      if (cyclic) {
        effectiveIntent = 'inform'
        downgradeNote = '（已自动降级为 inform 以避免回声或循环互问死锁）'
      } else {
        for (const peer of resolvedWorkers) {
          const key = `${from}->${peer}`
          const count = this.peerQuestions.get(key) ?? 0
          if (count >= MAX_PEER_QUESTIONS) {
            effectiveIntent = 'inform'
            downgradeNote = `（对 @${peer} 的提问次数已达上限，改为仅告知）`
            break
          }
          this.peerQuestions.set(key, count + 1)
        }
      }
    }

    const post = {
      seq: this.state.nextPostSeq++,
      from,
      to: targets,
      intent: effectiveIntent,
      text: clip(text, 2_000),
      ts: Date.now(),
    }
    this.state.board.push(post)
    if (this.state.board.length > MAX_BOARD_POSTS) this.state.board.shift()

    const wake = effectiveIntent === 'question' && this.state.phase === 'running'
      ? resolvedWorkers.filter((w) => {
          const m = this.getMember(w)
          return m && m.status !== 'retired'
        })
      : []

    this.persist()
    this.emit(true)
    return { post, wake, downgradeNote }
  }

  readBoard({ from, mentions, afterSeq = 0, query = '', limit = 20 } = {}) {
    if (!this.state) return []
    const q = String(query || '').trim().toLowerCase()
    const cleanFrom = from ? String(from).trim().toLowerCase().replace(/^@+/, '') : ''
    const cleanMentions = mentions ? String(mentions).trim().toLowerCase().replace(/^@+/, '') : ''
    const cap = Math.max(1, Math.min(100, Number(limit) || 20))
    return this.state.board
      .filter((p) => {
        if (p.seq <= afterSeq) return false
        if (cleanFrom && p.from !== cleanFrom) return false
        if (cleanMentions && !p.to.includes(cleanMentions) && !p.to.includes('all')) return false
        if (q && !p.text.toLowerCase().includes(q) && !p.from.toLowerCase().includes(q)) return false
        return true
      })
      .slice(-cap)
  }

  recordLanding({ id, worker, kind, status, files, verified, note = '', undo = null }) {
    if (!this.state) return null
    const rec = {
      id,
      worker,
      kind,
      status,
      files: [...(files ?? [])],
      verified: verified || 'unverified',
      ts: Date.now(),
      note: clip(note, 240),
      canUndo: Boolean(undo),
    }
    this.state.landings.push(rec)
    if (undo) this.undoMap.set(id, undo)
    this.persist()
    this.emit(true)
    return rec
  }

  markLandingUndone(landingId) {
    if (!this.state) return
    const rec = this.state.landings.find((l) => l.id === landingId)
    if (rec) {
      rec.status = 'undone'
      rec.canUndo = false
    }
    this.undoMap.delete(landingId)
    this.persist()
    this.emit(true)
  }

  retireWorker(name) {
    const member = this.getMember(name)
    if (!member) return
    member.status = 'retired'
    member.currentAction = ''
    member.pausedPrompt = ''
    member.unlandedFiles = []
    member.paths = []
    this.persist()
    this.emit(true)
  }

  pause() {
    if (!this.state || this.state.phase === 'ended') return
    this.state.phase = 'paused'
    this.state.queen.status = 'paused'
    for (const m of this.state.members) {
      if (m.status === 'working' || m.status === 'queued' || m.status === 'waiting') {
        m.status = 'idle'
        m.currentAction = ''
      }
    }
    this.postSystem('蜂群已暂停，所有工蜂改动均已保留。')
    this.persist()
    this.emit(true)
  }

  resume() {
    if (!this.state || this.state.phase !== 'paused') return
    this.state.phase = 'running'
    this.state.queen.status = 'standby'
    this.postSystem('蜂群已继续运行。')
    this.persist()
    this.emit(true)
  }

  end(summary, unfinishedIds = []) {
    if (!this.state) return
    const unfinished = new Set((unfinishedIds ?? []).map(Number))
    for (const task of this.state.tasks) {
      if (task.status !== 'done' && task.status !== 'cancelled' && !unfinished.has(task.id)) {
        task.status = 'done'
      }
    }
    for (const m of this.state.members) {
      if (m.status !== 'retired') {
        m.status = 'retired'
        m.currentAction = ''
        m.pausedPrompt = ''
      }
    }
    this.state.phase = 'ended'
    this.state.endedAt = Date.now()
    this.state.queen.status = 'standby'
    this.state.summary = clip(summary || '蜂群协作已完成。', 1_200)
    this.postSystem(`蜂群已结束：${this.state.summary}`)
    this.persist()
    this.emit(true)
  }

  snapshot() {
    if (!this.state) return null
    return {
      id: this.state.id,
      phase: this.state.phase,
      goal: this.state.goal,
      workspace: this.state.workspace,
      startedAt: this.state.startedAt,
      endedAt: this.state.endedAt,
      summary: this.state.summary,
      queen: { status: this.state.queen.status },
      members: this.state.members.map((m) => ({
        name: m.name,
        kind: m.kind,
        title: m.title,
        model: m.model,
        colorIndex: m.colorIndex,
        status: m.status,
        statusDetail: m.statusDetail,
        currentAction: m.currentAction,
        paths: m.paths,
        tokens: m.tokens,
        stepCount: m.stepCount,
        steps: m.steps.map((s) => ({
          tool: s.tool,
          summary: s.summary,
          running: s.running,
          isError: s.isError,
          durationMs: s.durationMs,
        })),
        unlandedFiles: m.unlandedFiles,
        verified: m.verified,
        durationMs: m.durationMs,
      })),
      tasks: this.state.tasks.map((t) => ({ ...t })),
      board: this.state.board.map((p) => ({ ...p })),
      landings: this.state.landings.map((l) => ({ ...l })),
    }
  }
}
