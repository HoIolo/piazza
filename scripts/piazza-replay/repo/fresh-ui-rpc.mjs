// Exercise the public Tauri event fallback, real client, session hook and model picker.
const setup = `
  const handlers = {}, sent = [], stopped = []
  let deliver = noop, start = async()=>{throw Error('backend unavailable')}
  mock('@tauri-apps/api/event', {listen:async (k,fn)=>{handlers[k]=fn; return noop}})
  mock('@tauri-apps/api/core', {
    Channel:class {constructor(fn){this.onmessage=fn}},
    invoke:async (name,args)=>{
      if (name==='rpc_send') {sent.push(args); return deliver()}
      if (name==='rpc_stop') stopped.push(args.slotId)
    },
  })
  const {rpcClient} = requireFile('src/rpc/client')
  function answer(slotId, id, data, success = true) {
    handlers['pi://message']({payload:{slotId,payload:{type:'response',id,success,data,error:'rejected'}}})
  }
  function send(slotId) {
    const out = {}
    rpcClient.send({type:'get_state'}, slotId).then(v=>out.value=v,e=>out.error=String(e))
    return out
  }
  const s = {
    viewKey:'/a', rpcReady:false, sessionLoading:true, session:null, error:null,
    setError:e=>{s.error=typeof e==='string'?{message:e}:e},
    setRpcReady:x=>{s.rpcReady=x}, setSessionLoading:x=>{s.sessionLoading=x}
  }
  const chat = fn=>fn(s)
  chat.getState = ()=>s
  chat.setState = value=>Object.assign(s,typeof value==='function'?value(s):value)
  mock('src/store/chat',{useChatStore:chat,useSessionActions:()=>({})})
  mock('src/store/chat/store',{useChatStore:chat})
  mock('src/store/chat/useAgentEvents',{useAgentEvents:noop})
  mock('src/store/chat/sessionPool',{reattachBackground:noop,detachForeground:noop})
  mock('src/store/chat/bootSession',{
    bootSession:opts=>start(opts),startWatchdog:noop,markRpcProcessExited:noop
  })
  mock('src/store/chat/switchHelpers',{
    prepareSwitchView:()=>true,startSkeletonGuard:noop,snapshotCurrentSession:noop,
    commitLoadedSession:()=>{s.rpcReady=true}
  })
  mock('src/design/primitives/Popover',{Popover:p=>p.children(noop)})
  mock('src/design/primitives/MenuList',{MenuEmpty:'empty',MenuItem:'item',MenuSeparator:'separator'})
  mock('src/design/primitives/Spinner',{Spinner:'spinner'})
  mock('src/shared/components/ModelPicker/ModelControls',{ModelControls:'controls'})
  mock('src/shared/utils/format',{thinkingLabel:noop})
  mock('src/store/chat/modelFallback',{isPlaceholderModel:m=>!m})
  const connect = ()=>render(requireFile('src/store/chat/useAgentSession').useAgentSession)
  const picker = controller=>render(requireFile('src/shared/components/ModelPicker').ModelPicker,{controller})
    .filter(x=>typeof x==='string').join(' ')
  const failed = text=>/失败|出错|连接异常|连接断开|backend unavailable/.test(text)
`

const check = body => '(async()=>{' + body + '})()'
const request = body => check(`
  const out = send('current')
  await delay()
  const id = sent[0].payload.id
  ${body}
`)

export const rpc = {
  id: 'rpc-isolation', commit: 'a8bd353', title: '会话应答串线和连接失败后模型列表卡住',
  issue: '同时开多个会话时，偶尔有另一会话同编号的应答抢先到达，当前会话就拿到了别人的结果。' +
    '有时正确的应答已经回来，界面却还在等发送完成。启动会话报错后模型列表一直卡在正在准备。' +
    '希望各会话互不影响，启动失败时结束加载并提示连接失败，点重连后旧错误能消失。',
  setup,
  labels: [
    '其他会话的同号成功应答不抢占', '其他会话的同号错误不抢占', '应答早于发送确认时立即完成',
    '投递失败及时通知', '本会话错误正常返回', '停止单个会话不伤及其他请求',
    '启动失败结束加载并提示', '失败后模型菜单显示错误及重连入口', '重连时不残留旧错误',
    '主会话失败与侧聊隔离', '已切走的启动失败不污染新会话',
  ],
  tests: [
    request(`
      answer('old',id,'other')
      await delay()
      if (out.value || out.error) return false
      answer('current',id,'mine')
      await delay()
      return out.value==='mine'
    `),
    request(`
      answer('old',id,null,false)
      answer('current',id,42)
      await delay()
      return out.value===42
    `),
    check(`
      deliver=()=>new Promise(noop)
      const out=send('live')
      await delay()
      answer('live',sent[0].payload.id,'ok')
      await delay()
      return out.value==='ok'
    `),
    check("deliver=()=>{throw Error('no delivery')}; const out=send('a'); await delay(); return /no delivery/.test(out.error)"),
    request("answer('current',id,null,false); await delay(); return /rejected/.test(out.error)"),
    request(`
      const second=send('other')
      await delay()
      await rpcClient.stop('current')
      answer('other',sent[1].payload.id,99)
      await delay()
      return !!out.error && second.value===99
    `),
    check("connect(); await delay(); return !s.rpcReady && !s.sessionLoading && /backend unavailable/.test(s.error?.message)"),
    check("connect(); await delay(); const msg=picker(); return failed(msg) && /重连|重新连接/.test(msg)"),
    check(`
      connect()
      await delay()
      state.reconnectNonce++
      start=()=>new Promise(noop)
      connect()
      await delay()
      return !s.error && !s.rpcReady && !failed(picker())
    `),
    check(`
      connect()
      await delay()
      const msg=picker({session:null,rpcReady:false,loading:false})
      return !failed(msg) && /准备|连接/.test(msg)
    `),
    check(`
      let reject
      start=()=>new Promise((_,fail)=>{reject=fail})
      connect()
      state.currentSessionPath='/b'
      start=async()=>({session:{}})
      connect()
      await delay()
      reject(Error('late'))
      await delay()
      return !s.error && s.rpcReady
    `),
  ],
}
