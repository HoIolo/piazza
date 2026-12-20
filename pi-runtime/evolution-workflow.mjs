import { recallKey } from './evolution-eval.mjs'

// Only fixed labels leave the turn. Never persist file names, command lines or query fragments.
const topics = {
  steer: /引导|插话|补充消息|追问|steer/i,
  browser: /浏览器|网页|本地\s*html|webview|地址栏|导航失败|browser/i,
  rpc: /\brpc\b|应答|请求.{0,8}(?:超时|串|错|卡)|连接|通道|重连|断开|断线|退出进程/i,
  title: /标题|会话名|项目名|顶栏|命名|title/i,
  list: /会话列表|侧栏|侧边栏|项目列表|sidebar/i,
  session: /会话|session|切项目|切换项目/i,
  input: /输入框|编辑框|光标|composer/i,
  scroll: /滚动|翻页|贴底|滚轮|scroll/i,
  echo: /气泡|回显|重复发送|重复消息/i,
  render: /字体|渲染|像素|排版|绘制/i,
  model: /模型|提供商|provider/i,
  store: /数据库|持久化|缓存|保存后|重启后|sqlite/i,
  tests: /回归测试|单元测试|测试失败|类型错误/i,
}
const roles = {
  test: ['测试', /(?:^|[/.])(?:tests?|spec|__tests__)(?:[/.]|$)/],
  delivery: ['消息投递与回传', /(?:sendprompt|commitmessage|pendingsteer|dispatchmessage|sendmessage)/],
  lifecycle: ['会话加载与事件监听', /(?:useagentsession|useagentevents|bootsession|sessionmanager|usesession)/],
  navigation: ['页面导航与嵌入视图', /(?:browser|webview|navigation)/],
  options: ['选项加载与选择', /(?:modelpicker|modeloptions|optionlist|modelselector)/],
  channel: ['通信层', /(?:rpc|transport|channel|protocol|connection|client\.)/],
  persistence: ['持久化', /(?:storage|persistence|cache|repository|database|sqlite)/],
  hook: ['交互钩子', /(?:\/hooks\/|\/use[A-Z])/],
  state: ['状态管理', /(?:\/store\/|reducer|state|store\.|slice\.|model\.)/],
  style: ['样式', /\.(?:css|scss|less)$/],
  view: ['界面组件', /(?:\/(?:views?|components?|ui|screens?)\/|\.tsx$|\.jsx$|\.vue$)/],
  logic: ['业务逻辑', /\.(?:[cm]?[jt]s|rs|py|go|java|kt|swift|cs|cpp|c|h)$/],
}
const checks = { typecheck: '类型检查', test: '测试', build: '构建', lint: '静态检查' }
const names = {
  steer: '引导消息', browser: '浏览器', rpc: '通信与连接', title: '标题', list: '侧栏列表',
  session: '会话', input: '输入框', scroll: '滚动', echo: '消息回显', render: '渲染',
  model: '模型', store: '持久化', tests: '测试',
}

export function roleFor(path) {
  if (typeof path !== 'string' || path.length > 512) return
  const name = '/' + path.replaceAll('\\', '/')
  return Object.keys(roles).find(k => roles[k][1].test(k === 'hook' ? name : name.toLowerCase()))
}

export function topicKeys(query) {
  return Object.keys(topics).filter(k => topics[k].test(query.slice(0, 2048))).slice(0, 5)
}

function safeKeys(list, allowed) {
  if (!Array.isArray(list)) return []
  return [...new Set(list.filter(k => typeof k === 'string' && Object.hasOwn(allowed, k)))].slice(0, 5)
}

export function workflow({ subjects, located, edited, verified, multi, recovered }) {
  const data = {
    subjects: safeKeys(subjects, topics), located: safeKeys(located, roles),
    edited: safeKeys(edited, roles), verified: safeKeys(verified, checks),
    multi: multi === true, recovered: recovered === true,
  }
  if (data.subjects.length && data.located.length && data.edited.length && data.verified.length) return data
}

export function workflowText(data, inferred = false) {
  const flow = workflow(data)
  if (!flow) return ''
  const layers = keys => keys.map(k => roles[k][0]).join('、')
  const verify = flow.verified.map(k => checks[k]).join('、')
  const label = flow.subjects.map(k => names[k]).join('、')
  const location = inferred ? '从旧提交推断可先查' : '曾查看'
  const verified = inferred ? '该提交未新增类型错误' + (flow.verified.includes('test') ? '，旧问题行为测试通过' : '') :
    verify + (flow.recovered ? '失败后复查通过' : '通过')
  return label + '的历史改动。' + location + layers(flow.located) + '。曾' + (flow.multi ? '跨文件' : '') +
    '修改' + layers(flow.edited) + '。' + verified + '。需按当前问题重新验证。'
}

export function pickWorkflow(pool, query) {
  const wanted = topicKeys(query)
  let best
  for (const item of pool) {
    const flow = workflow(item)
    if (!flow) continue
    const shared = flow.subjects.filter(k => wanted.includes(k))
    if (!shared.some(k => k !== 'session')) continue
    const score = 5 * shared.length - flow.subjects.length + Number(flow.verified.includes('test')) +
      2 * Number(shared.includes(wanted[0]))
    if (best && best.score >= score) continue
    const text = workflowText(flow, Boolean(item.commit))
    best = { item, text, score, id: recallKey(flow) }
  }
  return best
}

function usable(row, now) {
  return row.session && row.workflow && row.mode === 'shadow' && row.outcome === 'verified' &&
    row.at >= now - 14 * 86400000 && row.at <= now
}

export function recentWorkflows(rows, now) {
  const result = [], next = new Map()
  for (let i = rows.length - 1; i >= 0 && result.length < 48; --i) {
    const row = rows[i]
    const newer = next.get(row.session)
    next.set(row.session, row)
    if (!usable(row, now)) continue
    if (newer?.correction && newer.at - row.at <= 86400000) continue
    const safe = workflow(row.workflow)
    if (safe) result.push({ ...safe, at: row.at, session: row.session, source: row.id })
  }
  return result
}
