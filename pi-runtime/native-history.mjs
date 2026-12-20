import { createHash } from 'node:crypto'
import { statSync } from 'node:fs'
import { indexNativeImages, isNativeMessage, projectHistory, readNativeImage } from './native-images.mjs'

// Pi entries are append-only. Rewinding can move the leaf without a disk write,
// and compaction/edit entries can change the branch without adding a message.
function branchIdentity(manager, branch) {
  const count = manager.getEntryCount()
  if (!Number.isSafeInteger(count) || count < branch.length) return
  const ids = []
  let parent = null
  for (const entry of branch) {
    if (entry.parentId !== parent || typeof entry.id !== 'string' || !entry.id) return
    ids.push(entry.id)
    parent = entry.id
  }
  if (manager.getLeafId() !== parent) return
  return { count, ids }
}

const sources = new WeakMap()

function fileIdentity(manager, file, session, count) {
  const stat = statSync(file, { bigint: true })
  if (!stat.isFile() || stat.size <= 0n) return
  const fields = [stat.dev, stat.ino, stat.size, stat.birthtimeNs, stat.mtimeNs, stat.ctimeNs]
  if (fields.some(value => typeof value !== 'bigint')) return
  const stamp = fields.join(':')
  const previous = sources.get(manager)
  // A file changed underneath a still-open manager. Don't label its in-memory
  // entries with the new file's revision and reuse them on a later reopen.
  if (previous?.file === file && previous.session === session && previous.count === count) {
    if (previous.stamp !== stamp) return
  }
  sources.set(manager, { file, session, count, stamp })
  return stamp
}

export function historyRevision(manager, branch) {
  try {
    if (!manager.isPersisted()) return
    const file = manager.getSessionFile()
    const session = manager.getSessionId()
    if (typeof file !== 'string' || !file || typeof session !== 'string' || !session) return
    const identity = branchIdentity(manager, branch)
    if (!identity) return
    const stamp = fileIdentity(manager, file, session, identity.count)
    if (!stamp) return
    const key = JSON.stringify(['native-history-v1', session, file, stamp, identity])
    return createHash('sha256').update(key).digest('hex')
  } catch {
    // Missing files, incompatible SDKs etc. must not prevent reading history.
    return undefined
  }
}

function nativeMessages(branch) {
  const messages = []
  let prevRole = null
  let prevSteered = false
  for (const [position, entry] of branch.entries()) {
    if (!isNativeMessage(entry)) continue
    const role = entry.message.role
    const steered = role === 'user' && (prevRole === 'toolResult' || prevSteered)
    messages.push({ entry, steered, position })
    prevRole = role
    prevSteered = steered
  }
  return messages
}

export function nativeHistoryReply(manager, command, project) {
  const branch = manager.getBranch()
  if (command.all === true) {
    const revision = historyRevision(manager, branch)
    const budget = indexNativeImages(manager, branch, revision, command)
    if (revision && command.ifRevision === revision) {
      return { success: true, data: { unchanged: true, revision } }
    }
    const messages = projectHistory(nativeMessages(branch), project, revision, budget)
    return { success: true, data: { messages, before: null, ...(revision && { revision }) } }
  }
  const messages = nativeMessages(branch)
  const end = command.before == null
    ? messages.length
    : messages.findIndex(({ entry }) => entry.id === command.before)
  if (end < 0) return { success: false, error: '会话分支已更新，请重新打开历史。' }
  const limit = Number.isInteger(command.limit) ? Math.max(1, Math.min(command.limit, 60)) : 40
  const start = Math.max(0, end - limit)
  return {
    success: true,
    data: {
      messages: messages.slice(start, end).map(project),
      before: start > 0 ? messages[start].entry.id : null,
    },
  }
}

export function nativeImageReply(manager, command) {
  const { historyRef } = command
  const data = readNativeImage(manager, historyRef, historyRevision)
  return data
    ? { success: true, data: { historyRef, data } }
    : { success: false, error: '图像引用无效或会话已更新，请重新打开历史。' }
}
