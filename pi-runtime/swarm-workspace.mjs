import { createHash } from 'node:crypto'
import { execFile } from 'node:child_process'
import {
  copyFile,
  lstat,
  mkdir,
  mkdtemp,
  readdir,
  readFile,
  realpath,
  rename,
  rm,
  unlink,
  writeFile,
} from 'node:fs/promises'
import { dirname, isAbsolute, join, relative, resolve, sep } from 'node:path'
import { promisify } from 'node:util'

const runFile = promisify(execFile)
const MAX_FILES = 15_000
const MAX_BYTES = 200 * 1024 * 1024
const MAX_PATCH = 8 * 1024 * 1024
const SKIP_DIRS = new Set(['.git', 'node_modules', 'target', '.next', 'dist', '.venv'])

export function containsPath(root, candidate) {
  const rel = relative(root, candidate)
  return rel === '' || (!isAbsolute(rel) && rel !== '..' && !rel.startsWith(`..${sep}`))
}

export function normalizeClaimPath(raw) {
  return String(raw ?? '')
    .trim()
    .replaceAll('\\', '/')
    .replace(/^\.\//, '')
    .replace(/^\/+|\/+$/g, '')
}

export function pathsOverlap(a, b) {
  const na = normalizeClaimPath(a)
  const nb = normalizeClaimPath(b)
  if (!na || !nb) return true
  if (na === nb) return true
  return na.startsWith(`${nb}/`) || nb.startsWith(`${na}/`)
}

/**
 * Checks whether a candidate tool target path (relative or absolute) stays inside `rootCwd`
 * and matches at least one claimed path in `claims`.
 */
export function isTargetWithinClaims(rootCwd, rawTarget, claims) {
  const text = String(rawTarget ?? '').trim()
  if (!text) return { ok: true, normalized: '' }
  const resolved = isAbsolute(text) ? resolve(text) : resolve(rootCwd, text)
  const root = resolve(rootCwd)
  if (!containsPath(root, resolved)) {
    return { ok: false, normalized: text, reason: `目标路径越出当前项目根目录：${text}` }
  }
  const rel = normalizeClaimPath(relative(root, resolved))
  if (!rel || rel.split('/').some((seg) => seg === '..' || seg.toLowerCase() === '.git')) {
    return { ok: false, normalized: rel || text, reason: `禁止写入敏感或非法路径：${text}` }
  }
  const allowed = (claims ?? []).some((claim) => pathsOverlap(rel, claim))
  if (!allowed) {
    return {
      ok: false,
      normalized: rel,
      reason: `路径「${rel}」不在允许范围内（仅允许：${(claims ?? []).join(', ')}）`,
    }
  }
  return { ok: true, normalized: rel }
}

export function validatePathClaims(existingMap, workerName, nextPaths) {
  const cleaned = [...new Set((nextPaths ?? []).map(normalizeClaimPath).filter(Boolean))]
  if (cleaned.length === 0) {
    return { ok: false, error: '共用目录模式下，通用工蜂必须声明至少一条负责的 paths 路径。' }
  }
  for (const p of cleaned) {
    if (p.split('/').some((seg) => seg === '..' || seg.toLowerCase() === '.git')) {
      return { ok: false, error: `非法路径声明：${p}` }
    }
  }
  for (const [owner, claimed] of existingMap.entries()) {
    if (owner === workerName) continue
    for (const mine of cleaned) {
      for (const theirs of claimed) {
        if (pathsOverlap(mine, theirs)) {
          return {
            ok: false,
            error: `路径「${mine}」与 @${owner} 已声明的「${theirs}」重叠。`,
          }
        }
      }
    }
  }
  return { ok: true, paths: cleaned }
}

function gitEnv() {
  const env = Object.fromEntries(
    Object.entries(process.env).filter(([k]) => !k.toUpperCase().startsWith('GIT_')),
  )
  Object.assign(env, {
    GIT_CONFIG_NOSYSTEM: '1',
    GIT_CONFIG_GLOBAL: process.platform === 'win32' ? 'NUL' : '/dev/null',
    GIT_TERMINAL_PROMPT: '0',
  })
  return env
}

function git(cwd, args) {
  return runFile('git', ['-c', 'core.autocrlf=false', '-c', 'core.hooksPath=.piazza-no-hooks', ...args], {
    cwd,
    env: gitEnv(),
    timeout: 25_000,
    maxBuffer: MAX_PATCH + 4096,
    windowsHide: true,
  })
}

function gitBuffer(cwd, args) {
  return runFile('git', ['-c', 'core.autocrlf=false', '-c', 'core.hooksPath=.piazza-no-hooks', ...args], {
    cwd,
    env: gitEnv(),
    encoding: 'buffer',
    timeout: 25_000,
    maxBuffer: MAX_PATCH + 4096,
    windowsHide: true,
  })
}

async function isGitRepo(cwd) {
  try {
    await git(cwd, ['rev-parse', '--is-inside-work-tree'])
    return true
  } catch {
    return false
  }
}

async function tryCleanWorktree(source, dest) {
  try {
    const status = await git(source, ['status', '--porcelain', '--untracked-files=normal'])
    if (status.stdout.trim().length > 0) return false
    await git(source, ['rev-parse', '--verify', 'HEAD'])
    await git(source, ['worktree', 'add', '--detach', '--force', dest, 'HEAD'])
    return true
  } catch {
    return false
  }
}

async function listPlainFiles(root, prefix = '', out = []) {
  if (out.length >= MAX_FILES) return out
  let entries
  try {
    entries = await readdir(join(root, prefix), { withFileTypes: true })
  } catch {
    return out
  }
  for (const entry of entries) {
    if (out.length >= MAX_FILES) break
    if (entry.isDirectory()) {
      if (SKIP_DIRS.has(entry.name)) continue
      await listPlainFiles(root, prefix ? `${prefix}/${entry.name}` : entry.name, out)
    } else if (entry.isFile()) {
      out.push(prefix ? `${prefix}/${entry.name}` : entry.name)
    }
  }
  return out
}

async function createBaselineSnapshot(source, staged) {
  let files = []
  if (await isGitRepo(source)) {
    try {
      const { stdout } = await git(source, [
        'ls-files',
        '-z',
        '--cached',
        '--others',
        '--exclude-standard',
        '--',
        '.',
      ])
      files = [...new Set(stdout.split('\0').filter(Boolean))]
    } catch {
      files = await listPlainFiles(source)
    }
  } else {
    files = await listPlainFiles(source)
  }
  if (files.length > MAX_FILES) throw new Error('隔离副本文件数超出上限')
  let bytes = 0
  for (const rel of files) {
    if (rel.split('/').some((seg) => seg.toLowerCase() === '.git')) continue
    const origin = join(source, rel)
    const info = await lstat(origin).catch(() => null)
    if (!info?.isFile()) continue
    const actual = await realpath(origin).catch(() => null)
    if (!actual || !containsPath(source, actual)) continue
    bytes += info.size
    if (bytes > MAX_BYTES) throw new Error('隔离副本大小超过 200 MiB 上限')
    const dest = join(staged, rel)
    if (!containsPath(staged, dest)) continue
    await mkdir(dirname(dest), { recursive: true })
    await copyFile(actual, dest)
  }
  const tpl = await mkdtemp(join(dirname(staged), 'git-tpl-'))
  try {
    await git(staged, ['init', '--quiet', `--template=${tpl}`])
  } finally {
    await rm(tpl, { recursive: true, force: true })
  }
  await git(staged, ['add', '--force', '--all'])
  await git(staged, [
    '-c',
    'user.name=Piazza',
    '-c',
    'user.email=piazza@localhost',
    'commit',
    '--quiet',
    '--no-gpg-sign',
    '--allow-empty',
    '-m',
    'Piazza swarm baseline',
  ])
}

/**
 * Opens or reuses an isolated working copy for a general worker.
 * Uses a fast detached Git worktree when the source repo is clean, otherwise a baseline snapshot.
 */
export async function openWorkingCopy(sourceCwd, agentDir, swarmId, workerName) {
  const sourceRoot = await realpath(sourceCwd)
  await mkdir(agentDir, { recursive: true })
  const agentRoot = await realpath(agentDir)
  const safeSwarm = String(swarmId).replace(/[^a-zA-Z0-9_-]/g, '_')
  const safeWorker = String(workerName).replace(/[^a-zA-Z0-9_-]/g, '_')
  const parent = join(agentRoot, 'swarms', 'copies', safeSwarm, safeWorker)
  const workspace = join(parent, 'work')
  await mkdir(parent, { recursive: true })

  const existing = await lstat(workspace).catch(() => null)
  if (existing?.isDirectory()) {
    const dotGit = await lstat(join(workspace, '.git')).catch(() => null)
    return {
      id: `${safeSwarm}/${safeWorker}`,
      workspace,
      parent,
      sourceRoot,
      isWorktree: Boolean(dotGit?.isFile()),
    }
  }

  if (await tryCleanWorktree(sourceRoot, workspace)) {
    return { id: `${safeSwarm}/${safeWorker}`, workspace, parent, sourceRoot, isWorktree: true }
  }

  const staged = await mkdtemp(join(parent, 'snap-'))
  try {
    await createBaselineSnapshot(sourceRoot, staged)
    await rename(staged, workspace)
  } finally {
    await rm(staged, { recursive: true, force: true })
  }
  return { id: `${safeSwarm}/${safeWorker}`, workspace, parent, sourceRoot, isWorktree: false }
}

/** Measures all modified/added/deleted files inside a worker's isolated copy relative to HEAD. */
export async function measureWorkingCopy(copy) {
  if (!copy?.workspace) return { files: [], hash: '', dirty: false }
  const exists = await lstat(copy.workspace).catch(() => null)
  if (!exists?.isDirectory()) return { files: [], hash: '', dirty: false }
  await git(copy.workspace, ['add', '--all'])
  const { stdout: statusOut } = await git(copy.workspace, ['diff', '--cached', '--name-status', '-z', 'HEAD'])
  const tokens = statusOut.split('\0').filter(Boolean)
  const files = []
  for (let i = 0; i < tokens.length; i += 2) {
    const code = tokens[i]
    const file = tokens[i + 1]
    if (!file) continue
    if (code.startsWith('R') && tokens[i + 2]) {
      files.push({ status: 'D', path: file.replaceAll('\\', '/') })
      files.push({ status: 'A', path: tokens[i + 2].replaceAll('\\', '/') })
      i += 1
    } else {
      files.push({ status: code[0] || 'M', path: file.replaceAll('\\', '/') })
    }
  }
  if (files.length === 0) return { files: [], hash: '', dirty: false }
  const { stdout: patchBuf } = await gitBuffer(copy.workspace, ['diff', '--cached', '--binary', '--no-ext-diff', 'HEAD'])
  const hash = createHash('sha256').update(patchBuf).digest('hex').slice(0, 16)
  return { files, hash, dirty: true, patch: patchBuf }
}

async function detectBaselineConflicts(sourceRoot, copy, files) {
  const conflicts = []
  for (const item of files) {
    const srcPath = join(sourceRoot, item.path)
    const srcBytes = await readFile(srcPath).catch(() => null)
    if (item.status === 'A') {
      // Add/Add conflict: source already has this file with different content.
      if (srcBytes) {
        const workerBytes = await readFile(join(copy.workspace, item.path)).catch(() => null)
        if (!workerBytes || !srcBytes.equals(workerBytes)) {
          conflicts.push(item.path)
        }
      }
      continue
    }
    const baseBytes = await gitBuffer(copy.workspace, ['show', `HEAD:${item.path}`])
      .then((r) => r.stdout)
      .catch(() => null)
    if (item.status === 'D') {
      // Delete/Modify conflict: source changed after worker deleted it.
      if (srcBytes && baseBytes && !srcBytes.equals(baseBytes)) {
        conflicts.push(item.path)
      }
      continue
    }
    // Modify/Modify or Modify/Delete conflict
    if (baseBytes && (!srcBytes || !srcBytes.equals(baseBytes))) {
      conflicts.push(item.path)
    }
  }
  return conflicts
}

/**
 * Lands a worker's isolated copy into `sourceCwd` with pre-landing backups for reliable Undo.
 * Uses `git apply --3way` on Git repos when cleanly applicable, and byte-exact baseline conflict
 * verification + atomic file sync otherwise (covering non-Git repos and binary files safely).
 */
export async function landWorkingCopy(sourceCwd, copy, landingId) {
  const measured = await measureWorkingCopy(copy)
  if (!measured.dirty || measured.files.length === 0) {
    return { status: 'clean', files: [], copyHash: '' }
  }
  const sourceRoot = await realpath(sourceCwd)
  const backupDir = join(copy.parent, 'undo', landingId)
  await mkdir(backupDir, { recursive: true })

  const backedUp = []
  const created = []
  for (const item of measured.files) {
    const dest = join(sourceRoot, item.path)
    if (!containsPath(sourceRoot, dest)) {
      await rm(backupDir, { recursive: true, force: true }).catch(() => undefined)
      return { status: 'conflicted', conflicts: [item.path], message: `非法目标路径：${item.path}` }
    }
    const info = await lstat(dest).catch(() => null)
    if (info?.isFile()) {
      const backupFile = join(backupDir, item.path)
      await mkdir(dirname(backupFile), { recursive: true })
      await copyFile(dest, backupFile)
      backedUp.push(item.path)
    } else {
      created.push(item.path)
    }
  }

  let appliedByGit = false
  if (await isGitRepo(sourceRoot)) {
    const patchFile = join(copy.parent, `${landingId}.patch`)
    try {
      await writeFile(patchFile, measured.patch)
      await git(sourceRoot, ['apply', '--check', '--3way', patchFile])
      await git(sourceRoot, ['apply', '--3way', patchFile])
      appliedByGit = true
    } catch {
      // Fall through to byte-exact baseline conflict check below.
    } finally {
      await unlink(patchFile).catch(() => undefined)
    }
  }

  if (!appliedByGit) {
    const conflicts = await detectBaselineConflicts(sourceRoot, copy, measured.files)
    if (conflicts.length > 0) {
      await rm(backupDir, { recursive: true, force: true }).catch(() => undefined)
      return {
        status: 'conflicted',
        conflicts,
        message: `主目录中以下文件已发生改动并产生冲突：${conflicts.join(', ')}`,
      }
    }
    for (const item of measured.files) {
      const dest = join(sourceRoot, item.path)
      if (item.status === 'D') {
        await unlink(dest).catch(() => undefined)
      } else {
        const src = join(copy.workspace, item.path)
        await mkdir(dirname(dest), { recursive: true })
        await copyFile(src, dest)
      }
    }
  }

  // Advance the worker's copy HEAD so subsequent edits measure incrementally.
  await git(copy.workspace, [
    '-c',
    'user.name=Piazza',
    '-c',
    'user.email=piazza@localhost',
    'commit',
    '--quiet',
    '--no-gpg-sign',
    '--allow-empty',
    '-m',
    `Landed ${landingId}`,
  ]).catch(() => undefined)

  return {
    status: 'landed',
    landingId,
    files: measured.files.map((f) => f.path),
    copyHash: measured.hash,
    undo: { backupDir, backedUp, created },
  }
}

export async function undoLanding(sourceCwd, undo) {
  if (!undo) return { ok: false, error: '该落地记录没有可撤销的快照。' }
  const sourceRoot = await realpath(sourceCwd)
  for (const rel of undo.created ?? []) {
    const target = join(sourceRoot, rel)
    if (containsPath(sourceRoot, target)) {
      await unlink(target).catch(() => undefined)
    }
  }
  for (const rel of undo.backedUp ?? []) {
    const src = join(undo.backupDir, rel)
    const target = join(sourceRoot, rel)
    if (containsPath(sourceRoot, target)) {
      await mkdir(dirname(target), { recursive: true })
      await copyFile(src, target)
    }
  }
  return { ok: true }
}

export async function discardWorkingCopy(copy) {
  if (!copy?.workspace) return
  if (copy.isWorktree && copy.sourceRoot) {
    await git(copy.sourceRoot, ['worktree', 'remove', '--force', copy.workspace]).catch(() => undefined)
    await git(copy.sourceRoot, ['worktree', 'prune']).catch(() => undefined)
  }
  await rm(copy.workspace, { recursive: true, force: true }).catch(() => undefined)
}
