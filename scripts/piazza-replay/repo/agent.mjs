import { connectModel } from '../../../src-native/resources/pi-runtime/evolution-provider.mjs'
import { checkText, deepseekPayload } from '../provider.mjs'
import { parse, apply, changes } from './tools.mjs'
import { typeErrors } from './types.mjs'
import { recallKey } from '../../../pi-runtime/evolution-eval.mjs'
import { workspace } from './cases.mjs'

export const settings = { steps: 10, maxTokens: 16384, temperature: 0, thinking: 'disabled', checks: 2 }

const str = { type: 'string' }
const line = { type: 'integer' }
const work = {
  name: 'work', description: '批量在当前仓库定位、阅读、编辑、检查或提交完成。',
  parameters: { type: 'object', required: ['actions'], properties: {
    actions: { type: 'array', items: {
      type: 'object', required: ['op'], properties: {
        op: { type: 'string', enum: ['find', 'search', 'read', 'edit', 'create', 'check', 'finish'] },
        q: str, in: str, path: str, from: line, to: line, text: str,
      },
    } },
  } },
}

function message(text, index) {
  if (!index) return { role: 'user', content: text, timestamp: 1 }
  const id = 'batch_' + Math.ceil(index / 2)
  if (index % 2 === 0) return { role: 'toolResult', toolCallId: id, toolName: 'work',
    content: [{ type: 'text', text }], isError: false, timestamp: 1 }
  const call = { type: 'toolCall', name: 'work', id, arguments: { actions: parse(text) } }
  return { role: 'assistant', content: [call], timestamp: 1,
    api: 'openai-completions', provider: 'magpie', model: 'DeepSeek Flash', stopReason: 'toolUse' }
}

export async function transport(ctx) {
  if (ctx.modelName !== 'DeepSeek Flash' || ctx.provider !== 'magpie') throw Error('Unexpected evaluation model')
  const send = await connectModel({ ...ctx, allowTools: true })
  return async (systemPrompt, log) => {
    const messages = log.map(message)
    const result = await send({ systemPrompt, messages, tools: [work] }, settings.maxTokens, deepseekPayload)
    const { input, cacheRead, cacheWrite, output } = result.usage
    if (![input, cacheRead, cacheWrite, output].every(n => Number.isSafeInteger(n) && n >= 0)) {
      throw Error('Missing usage')
    }
    const calls = result.content.filter(m => m.type === 'toolCall' && m.name === 'work')
    const actions = calls.flatMap(m => m.arguments.actions ?? [])
    const text = JSON.stringify(actions)
    checkText(text)
    return { text, usage: { input, cacheRead, cacheWrite, output } }
  }
}

async function step(systemPrompt, state, send) {
  const start = Date.now()
  const failures = []
  for (let i = 0; i < 2; i++) {
    try {
      const result = await send(systemPrompt, state.log)
      return { ...result, failures, duration: Date.now() - start }
    } catch (error) {
      if (!/^MODEL_INCOMPLETE_(timeout|error|aborted|429|5\d\d|length)$/.test(error.message)) throw error
      if (error.category) console.log('Transport', error.category)
      failures.push(error.message)
    }
  }
  throw Error(failures.at(-1))
}

function initial(item, arm) {
  const original = workspace(item)
  const text = item.task.issue + (arm === 'trial' ? item.text : '')
  return { original, files: new Map(original), log: [text], checks: 0 }
}

async function advance(state, text) {
  const operations = parse(text)
  const check = async () => {
    if (++state.checks > settings.checks) return '检查次数已用完'
    const issues = await typeErrors(state.files, state.original)
    return '新增类型错误 ' + issues.length + ' ' + JSON.stringify(issues.slice(0, 20))
  }
  const { reply, done } = await apply(state.files, operations, check)
  const step = (state.log.length + 1) / 2
  const result = '操作结果（剩余 ' + (settings.steps - step) + ' 回合）\n' + reply.trim()
  checkText(result)
  state.log.push(text, result)
  const actions = operations.map(({ op, path }) => ({ op, path }))
  return { actions, done: !!done, resultHash: recallKey(result) }
}

async function replay(item, arm, steps) {
  const state = initial(item, arm)
  for (const row of steps) {
    if (row.requestHash !== recallKey([item.systemPrompt, state.log])) throw Error('Input changed')
    const result = await advance(state, row.text)
    if (result.resultHash !== row.resultHash) throw Error('Tool result changed')
  }
  return state
}

export async function solve(item, arm, steps, send, record) {
  const state = await replay(item, arm, steps)
  while (steps.length < settings.steps && !steps.at(-1)?.done) {
    const requestHash = recallKey([item.systemPrompt, state.log])
    const response = await step(item.systemPrompt, state, send)
    const result = await advance(state, response.text)
    steps.push({ ...response, requestHash, ...result })
    record()
  }
  return changes(state.original, state.files)
}
