const asyncCheck = body => '(async () => { ' + body + ' })()'

export const resume = {
  id: 'resume-ready',
  commit: '7100d3a',
  file: 'src/store/chat/sendPrompt.ts',
  title: '刚切换会话时点继续',
  issue: '切换到暂停会话后 RPC 尚在冷启动，点击继续不应被丢弃。等待函数 waitForRpcReady(stillWanted) 接收回调，返回 Promise<boolean>。' +
    '就绪后仅能恢复最初选中的会话，等待失败、已切走或暂停状态失效都返回 false。发送给就绪时的槽位，' +
    '保留原有流式、末条本地消息及发送失败保护，不能向已切换的页面报旧错误。',
  before: ['resumeTurn'],
  after: ['canResume', 'resumeTurn'],
  setup: `
    const RESUME_COMMAND = 'resume'
    const app = { currentSessionPath: '/a' }
    const errors = [], sent = []
    let state = { paused:true, isStreaming:false, messages:[], rpcReady:false, viewKey:1, setError: e => errors.push(e) }
    const useAppStore = { getState: () => app }
    const useChatStore = { getState: () => state }
    const errorMessage = error => error.message
    let slot = 'a', waits = 0
    let onWait = () => true, onSend = () => {}
    const rpcClient = {
      getActiveSlot: () => slot,
      send: async (payload, id) => { sent.push([payload.type, payload.message, id]); onSend() },
    }
    async function waitForRpcReady(stillWanted) {
      waits++
      const ok = onWait(stillWanted)
      state = { ...state, rpcReady: ok }
      return ok
    }
  `,
  tests: [
    asyncCheck(`
      onWait = () => { slot = 'b'; return true }
      return await resumeTurn() === true && waits === 1 && String(sent) === 'prompt,/resume,b'
    `),
    asyncCheck(`
      onWait = () => { app.currentSessionPath = '/b'; return true }
      return await resumeTurn() === false && !sent.length
    `),
    asyncCheck(`
      onWait = () => { state = { ...state, paused:false }; return true }
      return await resumeTurn() === false && !sent.length
    `),
    asyncCheck('onWait = () => false; return await resumeTurn() === false && waits === 1 && !sent.length'),
    asyncCheck("state.rpcReady = true; return await resumeTurn() === true && !waits && String(sent) === 'prompt,/resume,a'"),
    asyncCheck('state.isStreaming = true; return await resumeTurn() === false && !waits && !sent.length'),
    asyncCheck('state.messages = [{ local:true }]; return await resumeTurn() === false && !waits && !sent.length'),
    asyncCheck(`
      state.rpcReady = true
      onSend = () => { state = { ...state, viewKey:2 }; throw new Error('gone') }
      return await resumeTurn() === false && !errors.length
    `),
    asyncCheck(`
      state.rpcReady = true
      onSend = () => { throw new Error('broken') }
      return await resumeTurn() === false && String(errors) === 'broken'
    `),
  ],
}

const opts = "{ slotId:'p', cwd:'w', sessionPath:'saved', current:() => true, previous:null, forceCold:false }"
const start = body => asyncCheck('const opts = ' + opts + '; ' + body)
const blocking = body => start(`
  let release
  slotLaunches.set('p', new Promise(resolve => { release = resolve }))
  const settle = async () => { for (let i = 0; i < 20; ++i) await Promise.resolve() }
  ${body}
`)

export const boot = {
  id: 'boot-reconnect',
  commit: '75bf55e',
  file: 'src/store/chat/bootSession.ts',
  title: '重连被上次启动卡住',
  issue: '点重新连接后仍一直转圈。forceCold 要立即发起冷启动，即使同槽位上次启动尚未结束。普通切换仍要串行并优先尝试热切换。' +
    '启动后的状态与历史查询要使用 BOOT_QUERY_TIMEOUT_MS，rpcClient.send 的第三个参数是超时毫秒数。' +
    '保留未恢复历史的新会话行为、取消检查、模型补全与错误处理。',
  before: ['bootSession'],
  after: ['bootSession'],
  setup: `
    const BOOT_QUERY_TIMEOUT_MS = 15000
    const slotLaunches = new Map(), calls = []
    let warm = true
    const tryWarmSwitch = async () => { calls.push('warm'); return warm }
    const coldStart = async () => { calls.push('cold') }
    const adoptModelIfMissing = async raw => ({ ...raw, model:'adopted' })
    const rpcClient = { send: async ({type}, slotId, timeout) => {
      calls.push([type, slotId, timeout].join('/'))
      if (type === 'get_state') return { name:'current' }
      if (type === 'get_messages') return { messages:['history'] }
      throw new Error('unexpected query')
    } }
  `,
  tests: [
    blocking(`
      const job = bootSession({ ...opts, forceCold:true })
      await settle()
      const active = calls[0] === 'cold'
      release()
      await job
      return active && !calls.includes('warm') && calls.filter(x => x === 'cold').length === 1
    `),
    blocking(`
      const job = bootSession(opts)
      await settle()
      const queued = calls.length === 0
      release()
      const result = await job
      return queued && calls[0] === 'warm' && !calls.includes('cold') && result.state.model === 'adopted'
    `),
    start(`
      const result = await bootSession(opts)
      return calls.includes('get_state/p/15000') && calls.includes('get_messages/p/15000')
        && result.state.name === 'current' && String(result.messages) === 'history'
    `),
    start(`
      const result = await bootSession({ ...opts, sessionPath:null })
      return result.messages === null && calls.length === 2 && calls.includes('get_state/p/15000')
    `),
    start("warm = false; await bootSession(opts); return String(calls.slice(0, 2)) === 'warm,cold'"),
    start('return await bootSession({ ...opts, current:() => false }) === null && !calls.length'),
    start(`
      let live = true
      rpcClient.send = async () => { live = false; return {} }
      return await bootSession({ ...opts, current:() => live }) === null
    `),
  ],
}
