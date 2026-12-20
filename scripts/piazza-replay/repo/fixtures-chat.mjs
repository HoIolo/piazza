// Use the real store, events and grouping, simulating the clock, transport and Zustand.
// These are client tests. Reopening uses a serialized snapshot, not the Rust disk parser.
const chat = `
  const epoch = 1770000000000
  let clock = epoch, sequence = 0
  globalThis.Date = class extends Date {
    constructor(...args) { super(...(args.length ? args : [clock])) }
    static now() { return clock }
  }
  globalThis.crypto = { randomUUID: () => String(++sequence) }
  mock('zustand', { create(init) {
    let current
    const getState = () => current
    const setState = patch => {
      current = { ...current, ...(typeof patch === 'function' ? patch(current) : patch) }
    }
    current = init(setState, getState)
    return { getState, setState }
  } })
  mock('src/rpc/types', { isDialogRequest: () => false })
  const sent = []
  let failing = false
  mock('src/rpc/client', { rpcClient: {
    getActiveSlot: () => 'a',
    async send(payload) {
      if (failing) throw new Error('offline')
      sent.push(payload)
    }
  } })
  const state = requireFile('src/store/chat/store.ts').useChatStore.getState
  const { groupIntoExchanges } = requireFile('src/features/chat/components/exchange.ts')
  const group = () => groupIntoExchanges(state().messages)
  const event = (type, message) => state().applyEvent({ type, message })
  const incoming = content => event('message_end', { role:'user', content, timestamp:clock++ })
  const answer = (timestamp, text = '答完') => ({
    role:'assistant', timestamp, content:[{type:'text',text}], stopReason:'stop'
  })
  function begin() {
    incoming('原问题')
    event('agent_start')
  }
  function end(elapsed) {
    const timestamp = clock + 27
    clock = timestamp
    event('message_start', { role:'assistant', timestamp, content:[] })
    clock = epoch + elapsed
    event('message_end', answer(timestamp))
    event('agent_settled')
  }
  function reopen() {
    const snapshot = JSON.stringify(state().messages)
    clock += 86400000
    state().reset()
    state().hydrateSession({ messages:JSON.parse(snapshot),viewKey:'reopened' })
    return group()
  }
`

const check = code => '(async () => { begin(); ' + code + ' })()'
const timing = {
  id: 'chat-elapsed', commit: 'be0fe85', title: '会话保存前后耗时异常',
  issue: '明明一轮回答等了几十秒，刚答完看耗时却是 0 秒。把这段会话保存下来再打开，耗时还是不对。' +
    '希望显示从发问到答完的实际用时，来回切换也不变，旧会话原来能显示的时间不要丢。消息旁的时间和先后顺序请保持原样。',
  setup: chat,
  tests: [
    check('end(46700); return group()[0].durationMs === 46700'),
    check('end(35251); return reopen()[0].final.timestamp === epoch + 28'),
    check('end(17209); return reopen()[0].durationMs === 17209'),
    check(`
      end(8021)
      clock = epoch + 30000
      begin()
      end(66890)
      const turns = reopen()
      return turns.length === 2 && turns[0].durationMs === 8021 && turns[1].durationMs === 36890
    `),
    check(`
      clock += 3000
      event('message_end', answer(epoch + 50, '中间进展'))
      end(50119)
      const [turn] = reopen()
      return turn.durationMs === 50119 && turn.intermediate[0].content[0].text === '中间进展'
        && turn.final.content[0].text === '答完'
    `),
    check('return group()[0].durationMs === null'),
    `groupIntoExchanges([{role:'user',timestamp:1}, answer(28456)])[0].durationMs === 28455`,
    `groupIntoExchanges([{role:'user',timestamp:44}, answer(20)])[0].durationMs === 0`,
  ],
}

const late = (before, after) => check(before + "; event('agent_settled'); " + after)
const steer = {
  id: 'chat-guidance', commit: '3d41e8e', title: '引导偶尔拆成独立提问',
  issue: '任务还在跑时点引导补一句，偶尔要等到任务结束才看到这句话，界面把它单独切成了下一轮提问。' +
    '希望它始终留在原来的过程里。连续补两句相同的话也要保留。发送失败或切走会话后，别把正常提问也并进去。',
  setup: chat + `
    const { dispatchPrompt } = requireFile('src/store/chat/sendPrompt.ts')
    const send = text => dispatchPrompt(text, 'steer', [])
    const stays = n => group().length === 1 && group()[0].others.length === n
    const separate = () => group().length === 2 && group()[1].user.content === '追加'
  `,
  tests: [
    late("await send('  追加  ')", `
      incoming('追加')
      return sent[0].type === 'steer' && stays(1) && group()[0].others[0].content === '追加'
    `),
    late("await send('追加'); await send('追加')", `
      incoming('追加')
      incoming([{type:'text',text:'追加'}])
      if (!stays(2)) return false
      incoming('追加')
      return separate()
    `),
    late("await send('追加')", `
      incoming('新问题')
      incoming('追加')
      return group().length === 2 && group()[1].user.content === '新问题'
        && group()[1].others[0].content === '追加'
    `),
    late("failing = true; const ok = await send('追加')", "incoming('追加'); return !ok && separate()"),
    late("await send('追加'); state().beginSwitch()", `
      state().hydrateSession({ messages:[],viewKey:'other' })
      incoming('追加')
      return group()[0].user.content === '追加'
    `),
    late("await send('追加'); state().reset()", "incoming('追加'); return group()[0].user.content === '追加'"),
    late("await dispatchPrompt('追加','followUp',[])", "incoming('追加'); return sent[0].type === 'follow_up' && separate()"),
    check("await send('原模板'); incoming('展开后的模板'); return stays(1)"),
    check(`
      event('agent_settled')
      await send('追加')
      event('agent_start')
      incoming('追加')
      return sent[0].type === 'prompt' && state().messages.length === 2 && separate()
    `),
  ],
}

export const chatBugs = [timing, steer]
