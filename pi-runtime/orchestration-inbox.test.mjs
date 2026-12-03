import assert from 'node:assert/strict'
import { PassThrough } from 'node:stream'
import { createInterface } from 'node:readline'
import { test } from 'node:test'
import { receiveTaskRequest } from './orchestration-inbox.mjs'

test('preserves a continuation frame received in the same buffer as the task', async () => {
  const stream = new PassThrough()
  const input = createInterface({ input: stream })
  try {
    const ready = receiveTaskRequest(input)
    const initial = { id: 11, text: 'Loaded from the task mailbox' }
    const followUp = { id: 12, text: 'Arrives in the same pipe buffer' }
    stream.write([
      JSON.stringify({ taskId: 1, inputCursor: 10, inputs: [initial] }),
      JSON.stringify([followUp, followUp]),
      '',
    ].join('\n'))
    const { inbox } = await ready
    const messages = []
    inbox.attach({
      messages,
      async prompt(content) { messages.push({ role: 'user', content }) },
    })
    assert.equal(await inbox.drain(), 12)
    assert.deepEqual(messages.map((message) => message.content.split('\n')[1]), [
      initial.text,
      followUp.text,
    ])
  } finally {
    input.close()
    stream.end()
  }
})
