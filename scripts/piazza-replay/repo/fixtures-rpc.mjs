import { recovery } from './fixtures-rpc-recover.mjs'
import { resume } from './fixtures-rpc-resume.mjs'

// Each test gets its own clock, hook state and in-memory stores. The historical
// components and session event handlers run against the same simulated screen.
const common = `
  const noop = () => {}
  const delay = async (steps = 24) => { for (let i = 0; i < steps; ++i) await Promise.resolve() }
  let serial = 0, time = 500000
  const timers = new Map()
  Date.now = () => time
  globalThis.crypto = { randomUUID: () => String(++serial) }
  globalThis.setTimeout = (fn, ms = 0) => {
    timers.set(++serial, { fn, due: time + ms })
    return serial
  }
  globalThis.clearTimeout = id => timers.delete(id)
  globalThis.window = globalThis
  globalThis.innerHeight = 900
  async function advance(ms) {
    const end = time + ms
    for (let i = 0; i < 24; i++) {
      const next = [...timers].filter(([,t]) => t.due <= end).sort((a,b) => a[1].due - b[1].due)[0]
      if (!next) break
      const [id, {fn,due}] = next
      timers.delete(id)
      time = due
      fn()
      await delay(8)
    }
    time = end
    await delay()
  }
  function store(initial) {
    let state = initial
    const subscribers = new Set()
    const hook = (select = x => x) => select(state)
    hook.getState = () => state
    hook.setState = patch => {
      const prev = state
      state = { ...prev, ...(typeof patch === 'function' ? patch(prev) : patch) }
      subscribers.forEach(fn => fn(state, prev))
    }
    hook.subscribe = fn => { subscribers.add(fn); return () => subscribers.delete(fn) }
    return hook
  }
  const app = store({
    currentCwd: '/project', currentSessionPath: '/a', liveSessionPath: null,
    sessionNonce: 1, reconnectNonce: 0,
    reconnectSession: () => app.setState(s => ({sessionNonce:s.sessionNonce+1, reconnectNonce:s.reconnectNonce+1}))
  })
  const chat = store({
    session: null, draft: '', viewKey:'/a', messages:[], paused:true, rpcReady:false,
    isCompacting:false, isStreaming:false, sessionLoading:false, pendingDialog:null, error:null,
    applyEvent:noop, setError:error=>chat.setState({ error }),
    setRpcReady:rpcReady=>chat.setState({ rpcReady }),
    setSessionLoading:sessionLoading=>chat.setState({sessionLoading})
  })
  mock('src/store/app.store', { useAppStore:app })
  mock('src/store/chat/store', { useChatStore:chat })
  mock('src/store/projects.store', { useProjectsStore:store({refresh:noop}) })
  const hooks = []
  let cursor = 0
  function render(component, ...args) {
    cursor = 0
    return component(...args)
  }
  function useState(initial) {
    const idx = cursor++
    if (!(idx in hooks)) hooks[idx] = typeof initial === 'function' ? initial() : initial
    return [hooks[idx], x => { hooks[idx] = typeof x === 'function' ? x(hooks[idx]) : x }]
  }
  function useEffect(fn, deps) {
    const idx = cursor++
    const old = hooks[idx]
    if (deps && old?.deps && deps.every((d,i) => Object.is(old.deps[i],d))) return
    old?.cleanup?.()
    hooks[idx] = { deps, cleanup:fn() }
  }
  const jsx = (type, props) => ({ type, props:props ?? {} })
  const react = {
    useState, useRef:current=>useState({current})[0], useCallback:fn=>fn, useMemo:fn=>fn(),
    useEffect, useLayoutEffect:useEffect, Fragment:'fragment',
    createElement:(type,props,...children)=>jsx(type,{...props,children})
  }
  globalThis.React = react
  mock('react', react)
  mock('react/jsx-runtime', {jsx,jsxs:jsx,Fragment:'fragment'})
  mock('src/design/primitives/Spinner', {Spinner:'spinner'})
  mock('lucide-react', new Proxy({}, {get:(_,k)=>String(k)}))
  function flatten(node) {
    if (Array.isArray(node)) return node.flatMap(flatten)
    if (!node || !node.props) return []
    if (typeof node.type === 'function') return flatten(node.type(node.props))
    return [node,...flatten(node.props.children)]
  }
`

export const rpcBugs = [recovery, resume].map(bug => ({ ...bug, setup:common + bug.setup }))
