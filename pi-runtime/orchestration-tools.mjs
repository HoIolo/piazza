import { realpath, stat } from 'node:fs/promises'
import { dirname, relative, sep } from 'node:path'
import { pathToFileURL } from 'node:url'
import { contains } from './orchestration-workspace.mjs'

export async function createWorkerTools(sdk, workspace, agentDir, writable = false) {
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

  const [{ createReadOnlyToolDefinitions, createWriteToolDefinition, createEditToolDefinition }, { resolveToCwd }] = await Promise.all([
    import(new URL('./core/tools/index.js', sdk)),
    import(new URL('./core/tools/path-utils.js', sdk)),
  ])

  const tools = createReadOnlyToolDefinitions(root)
  if (writable) tools.push(createWriteToolDefinition(root), createEditToolDefinition(root))
  return tools.map((tool) => ({
    ...tool,
    async execute(callId, args, signal, update, context) {
      const target = resolveToCwd(args.path || '.', root)
      const writing = tool.name === 'write' || tool.name === 'edit'
      const checked = await (writing && tool.name === 'write'
        ? checkWrite(root, target)
        : checkRead(root, target, writable))
      if (writing && !writable) {
        throw new Error('当前 Worker 为只读模式')
      }
      // A file URL preserves the canonical path through Pi's second normalization pass.
      const path = pathToFileURL(checked).href
      return tool.execute(callId, { ...args, path }, signal, update, context)
    },
  }))
}

function assertPath(root, path, rejectGit) {
  if (!contains(root, path)) throw new Error('Worker 只能访问已批准的目录')
  const parts = relative(root, path).split(sep)
  if (rejectGit && parts.some((part) =>
    part.replace(/[. ]+$/, '').toLowerCase() === '.git' || (process.platform === 'win32' && part.includes(':')),
  )) throw new Error('Worker 不能访问 Git 元数据或文件的备用数据流')
}

async function checkRead(root, path, rejectGit) {
  assertPath(root, path, rejectGit)
  const target = await realpath(path)
  assertPath(root, target, rejectGit)
  const info = await stat(target)
  if (!info.isFile() && !info.isDirectory()) throw new Error('Worker 只能访问普通文件和目录')
  return target
}

async function checkWrite(root, path) {
  assertPath(root, path, true)
  let ancestor = path
  for (;;) {
    try {
      await checkRead(root, ancestor, true)
      return path
    } catch (error) {
      if (error.code !== 'ENOENT' || ancestor === root) throw error
      ancestor = dirname(ancestor)
    }
  }
}
