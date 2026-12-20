// Render the composer and its toolbar together. Keep the historical chat action
// and send functions in the loop instead of calling a new implementation hook.
const setup = `
  let slot = 'first', reading = false, onSend = noop
  const sent = []
  mock('src/rpc/client', { rpcClient:{
    getActiveSlot:()=>slot,
    send:async ({type, message}, id = slot) => { sent.push([type,message,id]); onSend() }
  }})
  mock('src/store/chat', {useChatStore:chat,
    useChatActions:()=>requireFile('src/store/chat/useChatActions.ts').useChatActions()
  })
  mock('src/store/chat/sessionCache', {})
  mock('src/store/chat/stopConfirm', {stopNow:noop})
  mock('src/shared/api/sessions', {})
  mock('src/shared/hooks/useAutoResize', {useAutoResize:noop})
  mock('src/shared/hooks/useImeGuard', {useImeGuard:()=>({})})
  mock('src/shared/components/TrustPicker', {TrustPicker:'trust'})
  mock('src/shared/components/ModelPicker', {ModelPicker:'model'})
  mock('src/shared/utils/platform', {shortcut:k=>k})
  const root = 'src/features/composer/'
  for (const id of ['useMentionItems','useMentionPanel','useSlashMenu','useComposerSubmit']) {
    mock(root+'hooks/'+id, {[id]:()=>({})})
  }
  mock(root+'hooks/useAttachments', {useAttachments:()=>({ files:[], reading })})
  for (const id of ['ContextBar','ComposerInput','TaskChecklist','QueuedMessages','AttachmentTray','ContextUsageRing']) {
    mock(root+'components/'+id, {[id]:id})
  }
  mock(root+'components/AttachMenu', {AttachButton:'attach'})
  function button() {
    const { Composer } = requireFile(root+'index.tsx')
    const tree = render(Composer, {projectName:'alpha',branch:null,showContextBar:false})
    return flatten(tree).find(x => x.type === 'button').props
  }
  function click() {
    const b = button()
    if (b.disabled) throw Error('disabled')
    b.onClick()
    button()
  }
  async function ready(patch = {}) {
    chat.setState({rpcReady:true, ...patch})
    button()
    await advance(500)
  }
  const resumed = id => sent.length === 1 && String(sent[0]) === 'prompt,/piazza-resume-session,'+id
`

const check = body => '(async () => {' + body + '})()'
const pending = body => check(`
  click()
  await advance(200)
  if (sent.length) return false
  ${body}
`)

export const resume = {
  id: 'resume-click', commit: '7100d3a', title: '切换项目后立即继续暂停的会话',
  issue: '刚切到另一个项目里暂停的会话，历史已经显示，但「继续」按钮灰着，得等一会儿再点。' +
    '希望能立即点一次，等待时能看出正在准备，就绪后自动继续。等待期间如果我又切去别的会话，别把这次继续发过去。',
  setup,
  tests: [
    pending(`
      slot = 'fresh'
      await ready()
      await ready()
      return resumed(slot)
    `),
    pending(`
      app.setState({currentSessionPath:'/b', sessionNonce:2})
      await ready({ viewKey:'/b' })
      return !sent.length
    `),
    pending('await ready({paused:false}); return !sent.length'),
    pending('await ready({isStreaming:true}); return !sent.length'),
    pending('await ready({messages:[{role:"user",local:true}]}); return !sent.length'),
    pending(`
      const b = button()
      const hint = JSON.stringify([b.title, b['aria-label'], b.children])
      return !!b['aria-busy'] || /等待|正在|准备|连接|加载|启动|转圈|spinner|loader|loading/i.test(hint)
    `),
    check(`
      chat.setState({rpcReady:true})
      click()
      await delay()
      return resumed('first')
    `),
    check(`
      chat.setState({rpcReady:true})
      onSend = () => { chat.setState({viewKey:'/b'}); throw Error('gone') }
      click()
      await delay()
      return resumed('first') && !chat.getState().error
    `),
    check(`
      chat.setState({rpcReady:true})
      onSend = () => { throw Error('broken') }
      click()
      await delay()
      return resumed('first') && !!chat.getState().error
    `),
    check(`
      chat.setState({draft:'hello'})
      if (!button().disabled) return false
      chat.setState({draft:'',pendingDialog:{}})
      if (!button().disabled) return false
      chat.setState({pendingDialog:null,isCompacting:true})
      if (!button().disabled) return false
      chat.setState({isCompacting:false})
      reading = true
      return !!button().disabled
    `),
  ],
}
