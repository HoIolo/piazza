import { readdir, realpath, stat } from 'node:fs/promises'
import { dirname, join, relative, sep } from 'node:path'
import { pathToFileURL } from 'node:url'
import { contains } from './orchestration-workspace.mjs'

const ALWAYS_BLOCKED_SHELL = [
  /\bgit\s+push\b/i,
  /\bnpm\s+publish\b/i,
  /\bcargo\s+publish\b/i,
  /\bgh\s+pr\s+merge\b/i,
  /\bformat-volume\b/i,
  /\bdiskpart\b/i,
  /\bcleanmgr\b/i,
  /\bshutdown\b/i,
  /\brestart-computer\b/i,
  /\bstop-computer\b/i,
  /\brm\s+-[^\n]*r[^\n]*f[^\n]*\s+\/(\s|$)/i,
  /\bdel\s+\/[sqf].*c:\\/i,
]

const READONLY_MUTATING_SHELL = [
  /\bremove-item\b/i,
  /\bclear-content\b/i,
  /\bset-content\b/i,
  /\badd-content\b/i,
  /\bout-file\b/i,
  /\bnew-item\b/i,
  /\bmove-item\b/i,
  /\bcopy-item\b/i,
  /\brename-item\b/i,
  /\bset-itemproperty\b/i,
  /\bremove-itemproperty\b/i,
  /\bstop-process\b/i,
  /\btaskkill\b/i,
  /\bkill\s+-9\b/i,
  /(?:^|[;&|'"`]\s*)(?:rm|del|erase|rmdir|rd|mv|cp|mkdir|md|touch|chmod|chown|icacls|takeown)\b/i,
  /\bgit\s+(?:commit|reset|checkout|clean|rebase|merge|cherry-pick|stash\s+(?:drop|pop|apply|clear)|branch\s+-[dD])\b/i,
  /\b(?:npm|pnpm|yarn)\s+(?:install|i|add|remove|uninstall|update)\b/i,
  /\bpip3?\s+(?:install|uninstall)\b/i,
  /\bcargo\s+(?:install|uninstall)\b/i,
]

const SUBSHELL_EXEC = /\b(?:powershell|pwsh|bash|sh|zsh|cmd(?:\.exe)?)\b[^\n]*(?:-c(?:ommand)?|\/c)\b|\b(?:invoke-expression|iex)\b/i

export function validateShellCommand(command, { writable = false, canPublish = false } = {}) {
  const text = String(command ?? '').trim()
  if (!text) throw new Error('命令不能为空')
  if (!canPublish) {
    for (const pattern of ALWAYS_BLOCKED_SHELL) {
      if (pattern.test(text)) {
        throw new Error('授权契约禁止执行发布或破坏性系统命令；如确需执行请调用 ask_human 向用户确认。')
      }
    }
  }
  if (!writable) {
    // Strip quoted string literals when checking non-subshell commands so read-only
    // search commands like `rg "Remove-Item"` or `git log --grep="git commit"` are not falsely blocked.
    const unquoted = text.replace(/'[^']*'|"[^"]*"/g, '""')
    const inspectTarget = SUBSHELL_EXEC.test(text) ? text : unquoted
    for (const pattern of READONLY_MUTATING_SHELL) {
      if (pattern.test(inspectTarget)) {
        throw new Error('当前工单为只读授权，禁止执行写入、删除或修改命令；如需执行改动请调用 ask_human 征求用户确认。')
      }
    }
    // Block shell output redirection to files (allow 2>&1, >/dev/null, > $null, *>$null)
    const stripped = unquoted
      .replace(/2>&1|1>&2|>&\d+/g, '')
      .replace(/(?:\d+|\*)?>\s*(?:\$null|\/dev\/null|nul)\b/gi, '')
    if (/(?:^|[^-=<>])>>?(?!=)/.test(stripped)) {
      throw new Error('当前工单为只读授权，禁止使用重定向写入文件。')
    }
  }
  return text
}

export function shellToolName() {
  return process.platform === 'win32' ? 'powershell' : 'bash'
}

export async function createWorkerTools(sdk, workspace, agentDir, options = {}) {
  const writable = typeof options === 'boolean' ? options : Boolean(options.writable)
  const mandate = typeof options === 'object' && options ? options.mandate ?? null : null
  const allowShell = mandate ? Boolean(mandate.allowShell) : true
  const canPublish = Boolean(mandate?.canPublish)
  const allowedPaths = Array.isArray(mandate?.allowedPaths)
    ? mandate.allowedPaths.map((p) => String(p).replaceAll('\\', '/').replace(/^\/+|\/+$/g, '')).filter(Boolean)
    : []
  const onAskHuman = typeof options === 'object' && options ? options.onAskHuman : null

  const [root, appData, privateAgent] = await Promise.all([
    realpath(workspace),
    realpath(dirname(agentDir)),
    realpath(agentDir),
  ])
  if (!writable && [appData, privateAgent].some((privateRoot) =>
    contains(root, privateRoot) || contains(privateRoot, root),
  )) {
    throw new Error('编排任务的项目目录不能与 Piazza 数据目录重叠')
  }

  const [
    {
      createReadOnlyToolDefinitions,
      createWriteToolDefinition,
      createEditToolDefinition,
      createBashToolDefinition,
      createPowerShellToolDefinition,
    },
    { resolveToCwd },
  ] = await Promise.all([
    import(new URL('./core/tools/index.js', sdk)),
    import(new URL('./core/tools/path-utils.js', sdk)),
  ])

  const tools = createReadOnlyToolDefinitions(root)
  if (writable) tools.push(createWriteToolDefinition(root), createEditToolDefinition(root))

  const wrapped = tools.map((tool) => ({
    ...tool,
    async execute(callId, args, signal, update, context) {
      const target = resolveToCwd(args.path || '.', root)
      const writing = tool.name === 'write' || tool.name === 'edit'
      const checked = await (writing && tool.name === 'write'
        ? checkWrite(root, target, allowedPaths)
        : checkRead(root, target, writable, writing ? allowedPaths : []))
      if (writing && !writable) {
        throw new Error('当前 Worker 为只读模式')
      }
      // A file URL preserves the canonical path through Pi's second normalization pass.
      const path = pathToFileURL(checked).href
      try {
        return await tool.execute(callId, { ...args, path }, signal, update, context)
      } catch (error) {
        if (tool.name === 'find' && /fd is not available/i.test(String(error?.message ?? error))) {
          return await fallbackFind(checked, args.pattern, args.limit ?? 200)
        }
        throw error
      }
    },
  }))

  if (allowShell) {
    const nativeShell = process.platform === 'win32'
      ? createPowerShellToolDefinition(root)
      : createBashToolDefinition(root)
    wrapped.push({
      ...nativeShell,
      description: writable
        ? `${nativeShell.description} Runs inside the isolated task workspace within Mandate guardrails (external publish and destructive OS commands are blocked).`
        : `${nativeShell.description} Read-only Mandate: use for system/disk/git/project inspection and non-mutating diagnostics; file mutations and destructive commands are blocked.`,
      async execute(callId, args, signal, update, context) {
        validateShellCommand(args?.command, { writable, canPublish })
        const boundedTimeout = Math.min(Math.max(Number(args?.timeout) || 60, 5), 180)
        return nativeShell.execute(
          callId,
          { ...args, timeout: boundedTimeout },
          signal,
          update,
          context,
        )
      },
    })
  }

  wrapped.push({
    name: 'ask_human',
    label: 'Ask Human',
    description:
      'Pause this ticket and ask the human operator a concise, concrete question when blocked by missing requirements or an irreversible product decision. Provide 2-3 recommended options when possible.',
    parameters: {
      type: 'object',
      properties: {
        question: { type: 'string', description: 'Clear question for the human operator.' },
        options: {
          type: 'array',
          items: { type: 'string' },
          description: 'Optional 2-3 concise recommended choices.',
        },
        context: {
          type: 'string',
          description: 'Brief context explaining why human judgment is needed.',
        },
      },
      required: ['question'],
    },
    async execute(_callId, args) {
      const question = String(args?.question ?? '').trim().slice(0, 600)
      if (!question) throw new Error('ask_human 需要提供明确的问题内容')
      const optionsList = Array.isArray(args?.options)
        ? args.options.map((o) => String(o).trim().slice(0, 80)).filter(Boolean).slice(0, 4)
        : []
      const contextText = String(args?.context ?? '').trim().slice(0, 600)
      if (onAskHuman) {
        await onAskHuman({ question, options: optionsList, context: contextText })
      }
      return {
        content: [{
          type: 'text',
          text: 'Question submitted to the human Attention Inbox. Stop executing further tools and summarize what is waiting for the user.',
        }],
      }
    },
  })

  return wrapped
}

async function fallbackFind(root, pattern = '*', limit = 200) {
  const regex = globToRegex(String(pattern || '*'))
  const hits = []
  const maxDepth = 6
  const skip = new Set(['.git', 'node_modules', 'target', '.next', 'dist'])

  async function walk(dir, depth) {
    if (depth > maxDepth || hits.length >= limit) return
    let entries
    try {
      entries = await readdir(dir, { withFileTypes: true })
    } catch {
      return
    }
    for (const entry of entries) {
      if (hits.length >= limit) break
      if (entry.isDirectory() && skip.has(entry.name)) continue
      const full = join(dir, entry.name)
      const rel = relative(root, full).replaceAll('\\', '/')
      if (regex.test(rel) || regex.test(entry.name)) {
        hits.push(rel)
      }
      if (entry.isDirectory()) {
        await walk(full, depth + 1)
      }
    }
  }

  await walk(root, 0)
  return {
    content: [{
      type: 'text',
      text: hits.length > 0 ? hits.join('\n') : 'No matching files found.',
    }],
  }
}

function globToRegex(pattern) {
  const escaped = pattern
    .replaceAll('\\', '/')
    .replace(/[.+^${}()|[\]\\]/g, '\\$&')
    .replaceAll('**/', '(?:.*/)?')
    .replaceAll('*', '[^/]*')
    .replaceAll('?', '[^/]')
  return new RegExp(`^${escaped}$`, 'i')
}

function assertPath(root, path, rejectGit, allowedPaths = []) {
  if (!contains(root, path)) throw new Error('Worker 只能访问已批准的目录')
  const rel = relative(root, path)
  const parts = rel.split(sep)
  if (rejectGit && parts.some((part) =>
    part.replace(/[. ]+$/, '').toLowerCase() === '.git' || (process.platform === 'win32' && part.includes(':')),
  )) throw new Error('Worker 不能访问 Git 元数据或文件的备用数据流')
  if (allowedPaths.length > 0 && rel !== '') {
    const normalized = rel.replaceAll('\\', '/')
    const permitted = allowedPaths.some(
      (prefix) => normalized === prefix || normalized.startsWith(prefix + '/'),
    )
    if (!permitted) {
      throw new Error(`路径超出授权契约允许范围：${normalized}`)
    }
  }
}

async function checkRead(root, path, rejectGit, allowedPaths = []) {
  assertPath(root, path, rejectGit, allowedPaths)
  const target = await realpath(path)
  assertPath(root, target, rejectGit, allowedPaths)
  const info = await stat(target)
  if (!info.isFile() && !info.isDirectory()) throw new Error('Worker 只能访问普通文件和目录')
  return target
}

async function checkWrite(root, path, allowedPaths = []) {
  assertPath(root, path, true, allowedPaths)
  let ancestor = path
  for (;;) {
    try {
      await checkRead(root, ancestor, true, [])
      return path
    } catch (error) {
      if (error.code !== 'ENOENT' || ancestor === root) throw error
      ancestor = dirname(ancestor)
    }
  }
}
