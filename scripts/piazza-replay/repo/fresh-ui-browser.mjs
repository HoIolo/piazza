// Only the UI side of navigation is exercised. No native page or remote connection.
const setup = String.raw`
  Object.assign(state,{ rightPanelOpen:true, activeTabId:'browser' })
  const calls = [], external = [], callbacks = new Map()
  let time = 0, fail = false
  globalThis.__TAURI_INTERNALS__ = {}
  globalThis.performance = {now:()=>time}
  globalThis.location = {origin:'https://app.local'}
  globalThis.addEventListener = noop
  globalThis.removeEventListener = noop
  globalThis.ResizeObserver = class { observe(){} disconnect(){} }
  globalThis.requestAnimationFrame = cb=>{callbacks.set(++serial,cb); return serial}
  globalThis.cancelAnimationFrame = id=>callbacks.delete(id)
  globalThis.URL = class {
    constructor(s) {
      const m = /^([a-z]+:)(?:\/\/)?([^/]*)(.*)$/i.exec(s)
      if (!m) throw TypeError('invalid')
      this.protocol=m[1]
      this.origin=m[1]+'//'+m[2]
      this.href=this.origin+(m[3]||'/')
      this.username=m[2].includes('@')?'user':''
    }
  }
  mock('@tauri-apps/api/core',{invoke:async (name,args)=>{
    calls.push({name,...args})
    if (fail && name==='browser_show') throw Error('preview offline')
  }})
  mock('@tauri-apps/plugin-opener',{openUrl:async url=>external.push({url})})
  mock('src/shared/api/files',{readHtmlPreview:async ()=>'<h1>preview</h1>'})
  mock('src/shared/api/pi',{openPathWith:async (_,path)=>external.push({path})})
  mock('src/design/primitives/IconButton',{IconButton:'iconButton'})
  const { BrowserView } = requireFile('src/features/rightpanel/views/BrowserView')
  const el = {getBoundingClientRect:()=>({left:40,top:100,width:760,height:430})}
  function view() {
    const tree=render(BrowserView,{tabId:'browser'},el)
    const find=fn=>tree.find(n=>n?.props && fn(n.props,n.type))?.props
    return {
      button:label=>find(p=>p.ariaLabel===label),
      address:find((_,t)=>t==='input'),
      form:find((_,t)=>t==='form'),
      error:tree.filter(n=>typeof n==='string').join(' ')
    }
  }
  async function flush() {
    for(let i=0;i<3;i++) {
      view()
      await delay(4)
      time+=400
      const pending=[...callbacks.values()]
      callbacks.clear()
      pending.forEach(cb=>cb(time))
      await delay(4)
    }
    return view()
  }
  async function enter(value) {
    view().address.onChange({target:{value}})
    view().form.onSubmit({preventDefault:noop})
    return flush()
  }
  async function click(label) {
    const button=view().button(label)
    if (button.disabled) throw Error('disabled')
    button.onClick()
    return flush()
  }
  async function localFile(address,path) {
    await enter(address)
    await click('在系统浏览器中打开')
    return external[0]?.path===path
  }
  const shows=()=>calls.filter(x=>x.name==='browser_show')
  const navigations=()=>calls.filter(x=>x.name==='browser_show'||x.name==='browser_reload')
  const a='https://example.test/a', b='https://example.test/b'
`
const check = body => '(async()=>{' + body + '})()'

export const browser = {
  id:'preview-navigation', commit:'98890a1', title:'预览地址栏重复回车无效且不识别 Windows 网页文件',
  issue:'右边网页预览里，Windows 带盘符的本地 HTML 路径打不开，正反斜杠都碰到过。' +
    '同一个地址再次回车没有反应，打开失败也没有提示。' +
    '希望重复回车能重新加载，别把历史塞满一样的地址，恢复正常后错误要消失。' +
    '切去其他标签或打开设置时，网页不能继续盖住界面。请修复前端能处理的部分。',
  setup,
  labels:[
    '盘符和反斜杠识别为本地文件', '盘符和正斜杠支持行列后缀', '同地址重载且不重复入栈',
    '预览失败可见且恢复后清除', '切换标签隐藏预览再恢复', '打开设置隐藏再恢复',
    '前进后退地址与页面一致', '本地开发服务使用 HTTP', '旧的文件地址解码兼容', '拒绝非网页协议',
  ],
  tests:[
    String.raw`localFile('C:\\my docs\\index.HTML','C:\\my docs\\index.HTML')`,
    "localFile('E:/site/page.htm:22:9','E:/site/page.htm')",
    check(`
      await enter(a)
      const before=navigations().length
      const next=await enter(a)
      return before===1 && navigations().length===2 && !!next.button('后退').disabled
    `),
    check(`
      fail=true
      const broken=await enter(a)
      fail=false
      const fixed=await enter(b)
      const error=/preview offline|失败|出错|无法打开/
      return error.test(broken.error) && !error.test(fixed.error) && shows().at(-1)?.url===b
    `),
    ...['state.activeTabId="elsewhere"', 'state.settingsOpen=true'].map(action=>check(`
      await enter(a)
      ${action}
      await flush()
      if (calls.at(-1)?.name!=='browser_hide') return false
      state.activeTabId='browser'
      state.settingsOpen=false
      await flush()
      return shows().length===2 && shows().at(-1).url===a
    `)),
    check(`
      await enter(a)
      await enter(b)
      const prior=await click('后退')
      const next=await click('前进')
      return prior.address.value===a && next.address.value===b &&
        shows().map(x=>x.url).join() === [a,b,a,b].join()
    `),
    check("await enter('localhost:9000'); return shows().at(-1)?.url==='http://localhost:9000/'"),
    "localFile('file:///tmp/my%20page.html','/tmp/my page.html')",
    check("await enter('ftp://example.test'); return !shows().length && !!view().button('重新加载网页').disabled"),
  ],
}
