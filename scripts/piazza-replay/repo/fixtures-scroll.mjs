const setup = `
  const pending = [], observed = [], layout = [], effects = []
  const handlers = new Map()
  let top = 800, saved = null, stored = null
  const addEventListener = (k, cb) => handlers.set(k, [...(handlers.get(k)||[]), cb])
  const removeEventListener = (k, cb) => handlers.set(k, handlers.get(k).filter(x=>x!==cb))
  globalThis.HTMLElement = class {}
  globalThis.window = {addEventListener, removeEventListener, matchMedia:()=>({matches:true})}
  globalThis.ResizeObserver = class {
    constructor(fn){observed.push(fn)}
    observe() {}
    disconnect() {}
  }
  globalThis.requestAnimationFrame = f => pending.push(f)
  globalThis.cancelAnimationFrame = () => {}
  globalThis.performance = { now: () => 80 }
  globalThis.getComputedStyle = el => ({overflowY:el.overflowY || 'auto'})
  const host = new HTMLElement()
  Object.assign(host, {
    dataset:{}, scrollHeight:1200, clientHeight:400, firstElementChild:{children:[]},
    getBoundingClientRect:()=>({top:0}), addEventListener, removeEventListener,
    scrollTo: opts => { host.scrollTop=opts.top },
  })
  Object.defineProperty(host,'scrollTop',{get:()=>top,set:v=>{top=Math.max(0,Math.min(v,host.scrollHeight-400))}})
  function frame() {
    const now=pending.splice(0)
    for (const f of now) f(80)
  }
  function fire(key, options={}) {
    for (const f of handlers.get(key)||[]) f({target:host, deltaX:0, ...options})
    frame()
  }
  function grow(delta=180) {
    host.scrollHeight+=delta
    for (const obs of observed) obs([{target:host.firstElementChild}])
    frame()
  }
  function wheel(delta) {
    fire('wheel',{deltaY:delta})
    host.scrollTop+=delta
    fire('scroll')
  }
  const jsx = (type,props) => {
    if (type==='div' && props.ref && typeof props.ref==='object') props.ref.current=host
    return {type,props}
  }
  mock('react/jsx-runtime',{jsx,jsxs:jsx})
  mock('react',{
    useCallback:f=>f, useMemo:f=>f(), useState:v=>[v,()=>{}], useRef:current=>({current}),
    useEffect:f=>effects.push(f), useLayoutEffect:f=>layout.push(f),
  })
  mock('lucide-react',{})
  mock('src/store/chat',{
    useChatStore:f=>f({messages:[{},{}],viewKey:'key',isStreaming:true}),
    getSessionScroll:()=>saved, saveSessionScroll:(_,top,atBottom)=>{stored={top,atBottom}},
  })
  mock('src/store/app.store',{useAppStore:f=>f({})})
  mock('src/shared/hooks/useElapsed',{useElapsed:()=>0})
  mock('src/features/chat/hooks/useActiveExchange',{useActiveExchange:()=>0})
  const prefix='src/features/chat/components/'
  for(const name of ['ExchangeGroup','ExchangeRail','ScrollThumb']) mock(prefix+name,{[name]:name})
  mock(prefix+'exchange',{groupIntoExchanges:m=>m})
  function mount(pos) {
    if(pos!=null) saved={scrollTop:pos,atBottom:false}
    const tree=requireFile(prefix+'MessageList').MessageList()
    for (const f of [...layout,...effects]) f()
    frame()
    return tree.props.children
  }
`

const run = code => '(()=>{'+code+'})()'
export const scrollBugs = [{
  id: 'scroll-stream', commit: 'b2b5fd0', title: '流式回答翻阅历史时被拽回底部',
  issue: '聊天正在流式输出时，稍微往上滚一点看历史，马上又被拽回底部。键盘往上翻或点左边的历史刻度也留不住。' +
    '希望我翻上去能停住，主动滚到底部后再跟随。没碰过滚动条时，长回答应该一直自动滚到底，切回会话要保留上次阅读位置。',
  setup,
  tests: [
    run('mount(); grow(); grow(); return top===1160'),
    run('mount(); grow(); wheel(-24); grow(); return top===956'),
    run('mount(); wheel(-12); grow(); grow(); return top===788'),
    run("mount(); fire('keydown',{key:'ArrowUp'}); host.scrollTop-=32; fire('scroll'); grow(); return top===768"),
    run("const children=mount(); children.find(c=>c?.type==='ExchangeRail').props.onJump(0); grow(); return top===800"),
    run('mount(); wheel(-200); grow(); return top===600'),
    run('mount(); wheel(-55); grow(); wheel(400); grow(); return top===1160'),
    run('mount(753); grow(); grow(); return top===753'),
    run("mount(); host.scrollHeight+=180; fire('scroll'); grow(); return top===1160"),
    run('mount(); wheel(-200); return stored?.top===600 && stored.atBottom===false'),
  ],
}]
