import assert from 'node:assert/strict'
import test from 'node:test'
import { readReplyPrefix, routeMessage } from './orchestration-router.mjs'

test('streams only complete characters from the visible reply field', () => {
  assert.equal(readReplyPrefix('{"rep'), '')
  assert.equal(readReplyPrefix('{"reply":"你好\\u00'), '你好')
  assert.equal(readReplyPrefix('{"reply":"你好\\uD83D'), '你好')
  assert.equal(readReplyPrefix('{"reply":"你好\\uD83D\\uDC3C'), '你好🐼')
  const escaped = '你好🐼\n"引号"'
  assert.equal(readReplyPrefix(JSON.stringify({ reply: escaped }).slice(0, -2)), escaped)
  assert.equal(readReplyPrefix('{"reply":"可见","plan":{"instruction":"隐藏"}}'), '可见')
  assert.equal(readReplyPrefix('{"plan":{"reply":"隐藏"}}'), '')
  assert.equal(readReplyPrefix('{"plan":{"reply":"隐藏"},"reply":"可见'), '可见')
})

for (const kind of ['route', 'summarize']) {
  test(kind + ' publishes visible text before the provider finishes', async () => {
    const first = '{"reply":"第一段'
    const rest = '，第二段","suggestions":[]}'
    const providerContinue = Promise.withResolvers()
    const firstDelta = Promise.withResolvers()
    const stream = {
      async *[Symbol.asyncIterator]() {
        yield { type: 'thinking_delta', delta: '隐藏推理' }
        yield { type: 'text_delta', delta: first }
        await providerContinue.promise
        yield { type: 'text_delta', delta: rest }
      },
      result: async () => ({
        stopReason: 'stop',
        content: [{ type: 'text', text: first + rest }],
      }),
    }
    const deltas = []
    const response = routeMessage({ streamSimple: () => stream }, {}, { kind }, (delta) => {
      deltas.push(delta)
      firstDelta.resolve(delta)
    })
    assert.equal(await firstDelta.promise, '第一段')
    providerContinue.resolve()
    assert.deepEqual(await response, { reply: '第一段，第二段', suggestions: [] })
    assert.equal(deltas.join(''), '第一段，第二段')
  })
}
