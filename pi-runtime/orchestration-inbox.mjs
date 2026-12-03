const marker = (id) => `[Piazza task input ${id}]`
const format = (input) => `${marker(input.id)}\n${input.text}`

export function receiveTaskRequest(input) {
  return new Promise((resolve, reject) => {
    input.once('line', (line) => {
      try {
        const request = JSON.parse(line)
        // Register synchronously so frames in the same pipe buffer are also queued.
        const inbox = request.taskId && request.kind !== 'localTest'
          ? taskInbox(input, request.inputCursor ?? 0, request.inputs ?? [])
          : null
        resolve({ request, inbox })
      } catch (error) {
        reject(error)
      }
    })
  })
}

function taskInbox(input, cursor, initial) {
  const pending = new Map(initial.map((entry) => [entry.id, entry]))
  const queued = new Set()
  let session
  let steer = Promise.resolve()
  const present = (id) => session.messages.some((message) => {
    if (message.role !== 'user') return false
    const text = typeof message.content === 'string' ? message.content
      : message.content.filter((part) => part.type === 'text').map((part) => part.text).join('\n')
    return text.startsWith(marker(id) + '\n')
  })
  const accept = (line) => {
    for (const entry of JSON.parse(line)) {
      if (entry.id <= cursor || pending.has(entry.id)) continue
      pending.set(entry.id, entry)
      if (session?.isStreaming && !present(entry.id)) {
        steer = steer.then(async () => {
          if (!session.isStreaming) return
          await session.steer(format(entry))
          queued.add(entry.id)
        }).catch(() => { /* Deliver at the next prompt if streaming already ended. */ })
      }
    }
  }
  input.on('line', accept)
  return {
    attach(worker) { session = worker },
    async drain() {
      await steer
      for (const entry of pending.values()) {
        if (!present(entry.id)) {
          if (queued.has(entry.id)) {
            await session.prompt('Continue with the queued user input.', { expandPromptTemplates: false })
          }
          if (!present(entry.id)) await session.prompt(format(entry), { expandPromptTemplates: false })
        }
        if (!present(entry.id)) throw new Error('Worker 未接收补充要求')
        cursor = entry.id
        pending.delete(entry.id)
      }
      return cursor
    },
  }
}
