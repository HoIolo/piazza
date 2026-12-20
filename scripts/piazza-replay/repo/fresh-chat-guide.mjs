// Verify visible output from the live send, reducer, grouping, process, and
// composer queue modules, without requiring the historical patch's data format.
const setup = `
  let tick = 1000, failing = false
  const sent = []
  globalThis.crypto = { randomUUID:() => String(++tick) }
  Date.now = () => ++tick
  mock('src/rpc/types', { isDialogRequest:() => false })
  mock('src/rpc/client', { rpcClient:{ async send(payload) {
    sent.push(payload)
    if (failing) throw Error('offline')
  } } })
  mock('src/store/app.store', { useAppStore:{ getState:() => ({}) } })
  const { useChatStore } = requireFile('src/store/chat/store.ts')
  const state = useChatStore.getState
  mock('src/store/chat', { useChatStore, useChatActions:() => ({}) })
  mock('lucide-react', { CornerDownRight:'CornerDownRight', ListEnd:'ListEnd' })
  mock(components + 'FileChangeCard/collect', { exchangeFileChanges:() => [] })
  for (const name of ['UserMessage','AssistantMessage','BashExecutionItem','StatusLine']) stub(name)
  const { dispatchPrompt } = requireFile('src/store/chat/sendPrompt.ts')
  const { groupIntoExchanges } = requireFile(components + 'exchange.ts')
  const { ExchangeGroup } = requireFile(components + 'ExchangeGroup.tsx')
  const { QueuedMessages } = requireFile('src/features/composer/components/QueuedMessages.tsx')
  const send = (text, behavior='steer', images=[]) => dispatchPrompt(text, behavior, images)
  const event = (type, extra={}) => state().applyEvent({ type, ...extra })
  const message = (role, content) => event('message_end', { message:{ role, content, timestamp:++tick } })
  const reply = text => message('assistant', [{ type:'text', text }])
  const incoming = text => message('user', text)
  const turns = () => groupIntoExchanges(state().messages)
  function visible() {
    const rows = turns().map(exchange => ExchangeGroup({
      exchange, tools:state().tools, cwd:null, active:state().isStreaming,
    }))
    return walk(rows, n => {
      if (n.props?.inert === true || n.props?.hidden === true) return []
      if (n.type === 'UserMessage' || n.type === 'AssistantMessage') return [n.props.message]
    })
  }
  function bubbles() {
    return visible().map(m => typeof m.content === 'string'
      ? m.content : m.content.map(x => x.text ?? '').join('')).join('/')
  }
  function queue(steering, followUp) {
    event('queue_update', { steering, followUp })
    return walk(QueuedMessages(), n => typeof n === 'string' ? [n] : null).join('/')
  }
  incoming('主问题')
  event('agent_start')
  reply('正在查')
`
const check = body => '(async () => { ' + body + ' })()'
export const guide = {
  id:'chat-pending-guide', commit:'253b84b', title:'进行中的引导气泡不能立即看到',
  issue:'正在回答时点引导补一句，在聊天里看不到刚发的气泡，输入框上面还一直提示等待引导。' +
    '希望一发送就在当前回答下方出现，回传后只有一份。还没收到回复的引导应留在底部，即便过程收起也能看到。' +
    '回复后按原顺序放回过程里。发送失败要撤回，普通提问和明确选择排队的消息保持原样，待发列表只显示排队消息。',
  setup,
  labels:[
    '发送后立即出现在本轮底部', '回传后只显示一次且仍在底部', '过程收起时未回应消息仍可见',
    '回复后进入过程并可收起', '两条不同引导按顺序保留', '发送失败撤回', '只展示明确排队的消息',
    '仅有引导时不显示排队项', '普通排队消息不提前上屏', '空闲发送仍单独成轮', '带图片的引导立即上屏',
  ],
  tests:[
    check(`
      const sending = send('追加')
      const now = bubbles()
      return (await sending) && sent[0].type === 'steer' && turns().length === 1 && now === '主问题/正在查/追加'
    `),
    check("await send('追加'); incoming('追加'); return turns().length === 1 && bubbles() === '主问题/正在查/追加'"),
    check(`
      await send('补充')
      incoming('补充')
      event('agent_settled')
      return bubbles() === '主问题/正在查/补充'
    `),
    check(`
      await send('补充')
      incoming('补充')
      reply('收到')
      const running = bubbles()
      event('agent_settled')
      return running === '主问题/正在查/补充/收到' && bubbles() === '主问题/收到'
    `),
    check("await send('先'); await send('后'); return turns().length === 1 && bubbles() === '主问题/正在查/先/后'"),
    check("failing = true; const ok = await send('不该保留'); return !ok && bubbles() === '主问题/正在查'"),
    check("const q = queue(['追加'], ['等完再说']); return !q.includes('追加') && q.includes('等完再说')"),
    check("return queue(['追加'], []) === ''"),
    check("await send('稍后', 'followUp'); return sent[0].type === 'follow_up' && bubbles() === '主问题/正在查'"),
    check(`
      event('agent_settled')
      await send('下一个')
      return sent[0].type === 'prompt' && turns().length === 2 && bubbles() === '主问题/正在查/下一个'
    `),
    check(`
      await send('看图', 'steer', [{ type:'image', data:'YWJj', mimeType:'image/png' }])
      const last = visible().at(-1)
      return bubbles() === '主问题/正在查/看图' && last.content.some(x => x.type === 'image' && x.data === 'YWJj')
    `),
  ],
}
