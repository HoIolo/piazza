import { guide } from './fresh-chat-guide.mjs'

// Mount the historical component functions with fresh stores per assertion.
// Only inspect their output, not names of newly introduced selectors or fields.
const ui = `
  const identity = value => value
  mock('zustand', { create(init) {
    let current
    const getState = () => current
    const setState = patch => {
      current = { ...current, ...(typeof patch === 'function' ? patch(current) : patch) }
    }
    current = init(setState, getState)
    return Object.assign((selector = identity) => selector(current), { getState, setState })
  } })
  const jsx = (type, props) => ({ type, props })
  mock('react/jsx-runtime', { jsx, jsxs:jsx, Fragment:'Fragment' })
  mock('react', {
    memo:identity, useMemo:fn => fn(), useCallback:identity,
    useState:value => [value, () => {}], useRef:current => ({ current }),
  })
  const components = 'src/features/chat/components/'
  function stub(name) { mock(components + name, { [name]:name }) }
  function walk(node, pick) {
    if (Array.isArray(node)) return node.flatMap(n => walk(n, pick))
    if (node == null || typeof node === 'boolean') return []
    if (typeof node.type === 'function') return walk(node.type(node.props), pick)
    return pick(node) ?? walk(node.props?.children, pick)
  }
`

const setup = `
  const a = '/x/7.jsonl', b = '/y/7.jsonl'
  const app = { currentCwd:'/projects/实验台', currentSessionPath:b, liveSessionPath:null }
  const chat = { messages:[{ role:'user', content:'同文发言' }], session:{}, previewName:null }
  const store = state => Object.assign((fn=identity) => fn(state), { getState:() => state })
  mock('src/store/app.store', { useAppStore:store(app) })
  mock('src/store/chat', { useChatStore:store(chat), useSessionActions:() => ({}) })
  mock('src/shared/hooks/useGitBranch', { useGitBranch:() => 'main' })
  mock('src/shared/hooks/useMinWidth', { useMinWidth:() => false })
  mock('src/shared/api/projects', { normalizeProjectPath:identity })
  mock('src/shared/utils/projectPrefs', { readProjectPrefs:() => ({ known:[] }) })
  mock('src/features/composer', { Composer:'Composer' })
  for (const name of ['ChatBody','DialogCard','EnvDock','ErrorBanner','TopBar']) stub(name)
  let scanTitle = '修复提醒频率'
  mock('src/shared/api/sessions', { scanSessions:async () => [
    { cwd:'/projects/旧版', sessions:[{ path:a, title:'分析日志' }] },
    { cwd:app.currentCwd, sessions:[
      { path:'/y/8.jsonl', title:'旧标题' }, { path:b, title:scanTitle },
    ] },
  ] })
  const projects = requireFile('src/store/projects.store.ts').useProjectsStore
  const { ChatView } = requireFile('src/features/chat/index.tsx')
  function title() {
    const bars = walk(ChatView(), n => n.type === 'TopBar' ? [n.props] : null)
    if (bars.length !== 1) throw Error('expected a single chat header')
    return bars[0].title
  }
`
const check = body => '(async () => { await projects.getState().refresh(); ' + body + ' })()'
const titles = {
  id: 'chat-title', commit: 'e855b0b', title: '会话顶栏和侧栏标题不一致',
  issue: '点开侧栏里没手动改名的旧会话，聊天顶栏只显示项目名，跟左侧的标题不一致。' +
    '切换会话时内容一出现就应显示选中那条的标题，不能等加载完成再跳变。打开后以实际会话为准，刚改的名字优先。' +
    '还没入列表的新会话仍能显示生成中的预览名，没有预览时保留项目名，空白对话不要多出标题。',
  setup,
  labels: [
    '加载中跟随选中项', '跨项目同文件名不串标题', '侧栏标题优先于临时名', '刚改名优先',
    '列表刷新后同步', '未入列表沿用预览', '未知路径回退项目', '空白对话隐藏标题', '请求切换后立即更新',
  ],
  tests: [
    check("chat.session = null; chat.sessionLoading = true; return title() === '修复提醒频率'"),
    check("app.liveSessionPath = a; return title() === '分析日志'"),
    check("chat.previewName = '自动预览'; return title() === '修复提醒频率'"),
    check("chat.session.sessionName = '新名字'; chat.previewName = '预览'; return title() === '新名字'"),
    check(`
      app.liveSessionPath = b
      const initial = title()
      scanTitle = '不同的问题'
      await projects.getState().refresh()
      return initial === '修复提醒频率' && title() === scanTitle
    `),
    check("app.currentSessionPath = null; chat.previewName = '自动预览'; return title() === '自动预览'"),
    check("app.currentSessionPath = '/missing'; return title() === '实验台'"),
    check("chat.messages = []; return title() === null"),
    check("const old = title(); app.currentSessionPath = a; return old === '修复提醒频率' && title() === '分析日志'"),
  ],
}

export const freshChat = [titles, guide].map(t => ({ ...t, setup: ui + t.setup }))
