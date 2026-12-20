import { browser } from './fresh-ui-browser.mjs'
import { rpc } from './fresh-ui-rpc.mjs'

// Minimal stateful React host. Flush effects only after assigning the rendered refs.
const common = `
  const noop = () => {}
  const delay = async (n = 20) => { for (let i=0; i<n; i++) await Promise.resolve() }
  const state = { currentCwd:'/project', currentSessionPath:'/a', sessionNonce:1, reconnectNonce:0 }
  const app = select => select(state)
  app.getState = () => state
  mock('src/store/app.store', { useAppStore:app })
  let serial = 0
  globalThis.window = globalThis
  globalThis.crypto = { randomUUID: () => String(++serial) }
  globalThis.setTimeout = () => ++serial
  globalThis.clearTimeout = noop
  const hooks = new Map()
  let slots, cursor, effects
  function useState(value) {
    const idx = cursor++, bag = slots
    if (!(idx in bag)) bag[idx] = typeof value === 'function' ? value() : value
    return [bag[idx], next => { bag[idx] = typeof next === 'function' ? next(bag[idx]) : next }]
  }
  function same(a,b) {
    return a && b && a.length===b.length && a.every((x,i)=>Object.is(x,b[i]))
  }
  function useMemo(fn,deps) {
    const idx = cursor++
    if (!same(deps, slots[idx]?.deps)) slots[idx] = {deps,value:fn()}
    return slots[idx].value
  }
  function useEffect(fn,deps) {
    const idx = cursor++, bag = slots
    if (same(deps,bag[idx]?.deps)) return
    effects.push(()=>{ bag[idx]?.cleanup?.(); bag[idx] = {deps,cleanup:fn()} })
  }
  const react = {
    useState, useRef:current=>useState({current})[0], useMemo,
    useCallback:(fn,deps)=>useMemo(()=>fn,deps), useLayoutEffect:useEffect, useEffect
  }
  const jsx = (type, props) => ({type, props:props ?? {}})
  globalThis.React = react
  mock('react', react)
  mock('react/jsx-runtime', {jsx,jsxs:jsx,Fragment:'fragment'})
  mock('lucide-react', new Proxy({}, {get:(_,k)=>String(k)}))
  function flatten(node, ref) {
    if (Array.isArray(node)) return node.flatMap(n=>flatten(n,ref))
    if (!node?.props) return [node]
    if (typeof node.type === 'function') return flatten(node.type(node.props),ref)
    if (ref && node.props.ref) node.props.ref.current = ref
    return [node,...flatten(node.props.children,ref)]
  }
  function render(component, props, ref) {
    if (!hooks.has(component)) hooks.set(component,[])
    slots = hooks.get(component)
    cursor = 0
    effects = []
    const nodes = flatten(component(props),ref)
    effects.forEach(fn=>fn())
    return nodes
  }
`

export const freshUI = [rpc, browser].map(bug => ({ ...bug, setup: common + bug.setup }))
