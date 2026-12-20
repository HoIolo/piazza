import { Buffer } from 'node:buffer'

// The index references existing entries only. Changing the active session
// drops access to its predecessor even if an old request is still in flight.
const indexes = new WeakMap()

export function isNativeMessage(entry) {
  return entry?.type === 'message' && ['user', 'assistant', 'toolResult'].includes(entry.message?.role)
}

export function isNativeImage(block) {
  return block?.type === 'image' && typeof block.data === 'string' && block.data.length > 0
}

export function indexNativeImages(manager, branch, revision, command) {
  if (!revision) {
    indexes.delete(manager)
    return
  }
  const budget = command.imageBudgetBytes
  const limited = Number.isSafeInteger(budget) && budget > 0
  if (limited || command.ifRevision === revision) {
    indexes.set(manager, { revision, entries: branch.slice() })
  }
  return limited ? budget : undefined
}

// Only change projected objects, never the blocks stored in the SDK. Inspect
// base64 lengths first so a huge skipped image doesn't require a byte scan.
export function projectHistory(rows, project, revision, budget) {
  const messages = rows.map(project)
  if (!budget) return messages
  for (let i = messages.length - 1; i >= 0; i--) {
    const images = messages[i].images
    if (!images?.length) continue
    const projected = images.slice()
    for (let n = images.length - 1; n >= 0; n--) {
      const image = images[n]
      const size = image.data.length > budget ? Infinity : Buffer.byteLength(image.data)
      if (size <= budget) {
        budget -= size
      } else {
        const historyRef = JSON.stringify([revision, rows[i].position, n])
        projected[n] = { ...image, data: '', historyRef }
      }
    }
    messages[i] = { ...messages[i], images: projected }
  }
  return messages
}

function parseRef(value, revision) {
  if (typeof value !== 'string' || value.length > 128) return
  try {
    const token = JSON.parse(value)
    if (!Array.isArray(token) || token.length !== 3 || token[0] !== revision) return
    if (token.slice(1).every(n => Number.isSafeInteger(n) && n >= 0)) return token
  } catch {
    return undefined
  }
}

export function readNativeImage(manager, historyRef, historyRevision) {
  const index = indexes.get(manager)
  if (!index) return
  const token = parseRef(historyRef, index.revision)
  if (!token) return
  const [, position, ordinal] = token
  const entry = index.entries[position]
  if (!isNativeMessage(entry) || !Array.isArray(entry.message.content)) return
  const branch = manager.getBranch()
  if (historyRevision(manager, branch) !== index.revision) return
  let n = 0
  for (const block of entry.message.content) {
    if (isNativeImage(block) && n++ === ordinal) return block.data
  }
}
