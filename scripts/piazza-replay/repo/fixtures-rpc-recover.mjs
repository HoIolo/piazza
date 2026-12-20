// Drive the actual client through its Tauri boundaries. Stalled commands never
// respond, so a deadline in the client, session layer or UI can resolve them.
const setup = `
  const listeners = new Map(), commands = [], starts = [], stops = [], background = []
  const model = { provider:'local', id:'demo' }
  let stall = ''
  function emit(event, payload, slotId = 'default') {
    listeners.get('pi://' + event)({ payload:{ slotId, payload } })
  }
  mock('@tauri-apps/api/event', { listen:async (event, fn) => {
    listeners.set(event, fn)
    return () => listeners.delete(event)
  }})
  mock('@tauri-apps/api/core', { invoke:async (name, args) => {
    if (name === 'rpc_start') {
      starts.push(args)
      if (stall === 'start') await new Promise(noop)
    } else if (name === 'rpc_stop') stops.push(args.slotId)
    else if (name === 'rpc_send') {
      const { id, type } = args.payload
      commands.push(type)
      if (type === stall) return
      const values = {
        get_state:{ model, sessionId:'a' }, get_messages:{messages:['text']},
        get_available_models:{models:[model]}, get_available_thinking_levels:{levels:[]}
      }
      emit('message', {type:'response', id, success:true, data:values[type] ?? {}}, args.slotId)
    }
  }})
  mock('src/store/chat/sessionPool', {
    applyBackgroundEvent:noop, handleBackgroundExit:id=>background.push(id),
    reattachBackground:()=>null, detachForeground:noop
  })
  mock('src/store/chat/switchHelpers', {
    prepareSwitchView:()=>true, snapshotCurrentSession:noop, startSkeletonGuard:noop,
    commitLoadedSession:(key, data)=>chat.setState({
      viewKey:key, session:data.state, messages:data.messages, error:null, rpcReady:true
    })
  })
  mock('src/store/chat', { useChatStore:chat })
  async function screen() {
    render(requireFile('src/store/chat/useAgentSession.ts').useAgentSession)
    await delay(44)
  }
  async function exit(slot = 'default') {
    emit('exit', { code:1, stderr:'connection reset' }, slot)
    await advance(2000)
  }
  async function picker() {
    const { useModelOptions } = requireFile('src/shared/components/ModelPicker/useModelOptions.ts')
    const session = { sessionId:'a', model }
    render(useModelOptions, true, session)
    await delay()
    await advance(25000)
    return render(useModelOptions, true, session)
  }
`

const check = body => '(async () => {' + body + '})()'
const mounted = body => check('await screen(); ' + body)
const busy = flag => mounted(`
  chat.setState({${flag}:true})
  await exit()
  return !!chat.getState().error && !chat.getState().rpcReady && !app.getState().reconnectNonce
`)
const stuck = command => check(`
  stall = '${command}'
  await screen()
  await advance(25000)
  const state = chat.getState()
  return commands.includes(stall) && !!state.error && !state.sessionLoading && !state.rpcReady
`)

export const recovery = {
  id: 'idle-recovery', commit: '75bf55e', title: '会话闲置断开与重连卡住',
  issue: '会话放着没操作，有时突然提示会话进程已退出，模型列表也一直转圈。空闲时偶发断开请自动恢复，连续失败要停下来报错，' +
    '正在回答或压缩时别自动重试。切换会话、加载历史和模型列表没响应时都别转圈一分钟，希望二十秒左右能恢复或提示失败，' +
    '卡住后点重新连接也要能马上重试。',
  setup,
  tests: [
    mounted(`
      await exit()
      await screen()
      const state = chat.getState()
      return starts.length === 2 && !state.error && state.rpcReady && String(state.messages) === 'text'
    `),
    mounted(`
      for (let n = 0; n < 6; n++) {
        await exit()
        if (chat.getState().error) return n > 0 && !chat.getState().rpcReady
        chat.setState({rpcReady:true})
      }
      return false
    `),
    busy('isStreaming'), busy('isCompacting'),
    mounted(`
      await exit('other')
      return String(background) === 'other' && chat.getState().rpcReady && !app.getState().reconnectNonce
    `),
    check(`
      stall = 'start'
      await screen()
      if (starts.length !== 1) return false
      stall = ''
      app.getState().reconnectSession()
      await screen()
      return starts.length === 2 && chat.getState().rpcReady && !chat.getState().error
    `),
    stuck('get_messages'), stuck('get_state'),
    check(`
      stall = 'start'
      await screen()
      await advance(25000)
      const state = chat.getState()
      return !!state.error && !state.rpcReady && !state.sessionLoading && stops.includes('default')
    `),
    mounted(`
      app.setState({ currentSessionPath:'/b' })
      stall = 'switch_session'
      chat.setState({rpcReady:false,sessionLoading:true})
      await screen()
      await advance(25000)
      const s = chat.getState()
      return !s.sessionLoading && (!!s.error || (s.rpcReady && s.viewKey === '/b'))
    `),
    check(`
      stall = 'get_available_models'
      const state = await picker()
      return commands.includes(stall) && !state.loading && !!state.error
    `),
    check(`
      const state = await picker()
      return !state.loading && !state.error && state.models[0]?.id === model.id
    `),
  ],
}
