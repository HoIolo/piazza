import { execFile } from 'node:child_process'
import { copyFile, lstat, mkdir, mkdtemp, readFile, realpath, rename, rm, stat, symlink, writeFile } from 'node:fs/promises'
import { dirname, isAbsolute, join, relative, sep } from 'node:path'
import { promisify } from 'node:util'

export const runFile = promisify(execFile)
const maxFiles = 20_000
const maxBytes = 256 * 1024 * 1024
const maxPatch = 2 * 1024 * 1024

export function contains(root, candidate) {
  const rel = relative(root, candidate)
  return rel === '' || (!isAbsolute(rel) && rel !== '..' && !rel.startsWith('..' + sep))
}

function git(cwd, args) {
  const env = Object.fromEntries(Object.entries(process.env).filter(([key]) => !key.toUpperCase().startsWith('GIT_')))
  Object.assign(env, {
    GIT_CONFIG_NOSYSTEM: '1',
    GIT_CONFIG_GLOBAL: process.platform === 'win32' ? 'NUL' : '/dev/null',
    GIT_TERMINAL_PROMPT: '0',
  })
  return runFile('git', ['-c', 'core.autocrlf=false', '-c', 'core.hooksPath=.piazza-no-hooks', ...args], {
    cwd, env, timeout: 25_000, maxBuffer: maxPatch + 1024, windowsHide: true,
  })
}

async function tryCleanWorktree(source, workspace) {
  try {
    const status = await git(source, ['status', '--porcelain', '--untracked-files=normal'])
    // Only use fast git worktree when working tree has no uncommitted edits;
    // otherwise snapshot preserves the user's current dirty working files faithfully.
    if (status.stdout.trim().length > 0) return false
    await git(source, ['rev-parse', '--verify', 'HEAD'])
    await git(source, ['worktree', 'add', '--detach', '--force', workspace, 'HEAD'])
    return true
  } catch {
    return false
  }
}

export async function openTaskWorkspace(source, agentDir, taskId, existingOnly = false) {
  const sourceRoot = await realpath(source)
  const appData = await realpath(dirname(agentDir))
  if (contains(appData, sourceRoot) || contains(sourceRoot, appData)) {
    throw new Error('项目目录与 Piazza 数据目录重叠')
  }
  if (!Number.isSafeInteger(taskId) || taskId < 1) throw new Error('无效的工单编号')
  const parent = join(appData, 'orchestration', 'workspaces', String(taskId))
  const workspace = join(parent, 'project')
  await mkdir(parent, { recursive: true })
  if (!contains(appData, await realpath(parent))) throw new Error('工单目录已变更')
  const existing = await lstat(workspace).catch((error) => {
    if (error.code !== 'ENOENT') throw error
    return null
  })
  if (existing) {
    if (!existing.isDirectory() || existing.isSymbolicLink()) throw new Error('工单副本已变更')
    return { workspace, parent }
  }
  if (existingOnly) throw new Error('工单副本已不存在，请先重新执行任务。')

  if (await tryCleanWorktree(sourceRoot, workspace)) {
    return { workspace, parent }
  }

  const staged = await mkdtemp(join(parent, 'snapshot-'))
  try {
    await snapshot(sourceRoot, staged)
    await rename(staged, workspace)
  } finally {
    await rm(staged, { recursive: true, force: true })
  }
  return { workspace, parent }
}

async function snapshot(source, staged) {
  const { stdout } = await git(source, ['ls-files', '-z', '--cached', '--others', '--exclude-standard', '--', '.'])
    .catch(() => { throw new Error('隔离修改需要 Git 项目，以建立补丁基线') })
  const files = [...new Set(stdout.split('\0').filter(Boolean))]
  if (files.length > maxFiles) throw new Error('隔离副本的文件数量超出上限')
  let bytes = 0
  for (const file of files) {
    if (file.split('/').some((part) => part.toLowerCase() === '.git')) continue
    const origin = join(source, file)
    const info = await lstat(origin).catch((error) => {
      if (error.code !== 'ENOENT') throw error
      return null
    })
    if (!info?.isFile()) continue
    const actual = await realpath(origin)
    if (!contains(source, actual)) continue
    bytes += info.size
    if (bytes > maxBytes) throw new Error('隔离副本大于 256 MiB')
    const dest = join(staged, file)
    if (!contains(staged, dest)) throw new Error('项目文件路径无效')
    await mkdir(dirname(dest), { recursive: true })
    await copyFile(actual, dest)
  }
  const template = await mkdtemp(join(dirname(staged), 'git-template-'))
  try {
    await git(staged, ['init', '--quiet', `--template=${template}`])
  } finally {
    await rm(template, { recursive: true, force: true })
  }
  await git(staged, ['add', '--force', '--all'])
  await git(staged, ['-c', 'user.name=Piazza', '-c', 'user.email=piazza@localhost',
    'commit', '--quiet', '--no-gpg-sign', '--allow-empty', '-m', 'Piazza task baseline'])
}

export async function collectPatch({ workspace, parent }, attempt) {
  await git(workspace, ['add', '--all'])
  const { stdout: names } = await git(workspace, ['diff', '--cached', '--name-only', '-z', 'HEAD'])
  const files = names.split('\0').filter(Boolean)
  const patch = await readIndexPatch(workspace)
  if (files.length > 0) {
    await writeFile(join(parent, `${attempt}.patch`), patch, 'utf8')
  }
  const diffCheck = await git(workspace, ['diff', '--cached', '--check', 'HEAD']).then(
    () => ({ label: '补丁格式', status: 'passed', detail: '' }),
    (error) => ({ label: '补丁格式', status: 'failed', detail: String(error.stdout || error.stderr || error.message).slice(0, 1400) }),
  )
  return { files, diffCheck, excerpt: patch.slice(0, 12_000) }
}

async function readIndexPatch(workspace) {
  const { stdout } = await git(workspace, ['diff', '--cached', '--binary', '--no-ext-diff', '--no-textconv', 'HEAD'])
  if (Buffer.byteLength(stdout) > maxPatch) throw new Error('补丁大于 2 MiB')
  return stdout
}

export async function prepareLocalTest(source, agentDir, taskId, attempt, hasPatch) {
  const { workspace, parent } = await openTaskWorkspace(source, agentDir, taskId, true)
  const approved = hasPatch ? await readFile(join(parent, `${attempt}.patch`), 'utf8') : ''
  await git(workspace, ['add', '--all'])
  if (await readIndexPatch(workspace) !== approved) {
    throw new Error('工单副本在批准后发生了变化，请先重新生成补丁。')
  }
  const scratch = await mkdtemp(join(parent, 'local-test-'))
  try {
    const prefix = scratch.replaceAll('\\', '/') + '/'
    await git(workspace, ['checkout-index', '--all', `--prefix=${prefix}`])
    const dependencies = join(source, 'node_modules')
    const hasDependencies = await stat(dependencies).then((info) => info.isDirectory(), () => false)
    if (hasDependencies && !await lstat(join(scratch, 'node_modules')).then(() => true, () => false)) {
      await symlink(await realpath(dependencies), join(scratch, 'node_modules'), process.platform === 'win32' ? 'junction' : 'dir')
    }
    return scratch
  } catch (error) {
    await rm(scratch, { recursive: true, force: true })
    throw error
  }
}
