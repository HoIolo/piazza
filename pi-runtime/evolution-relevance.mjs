// Facets represent observed behaviour. A shared noun in a proposed solution
// must not turn an unrelated symptom into a match.
const subjects = {
  focus: /焦点|失焦|光标|focus/,
  editor: /输入框|编辑器|文本框|textarea|composer/,
  scroll: /滚动|上滚|滚上|往上翻|往上滑|滚到底|贴底|跟随|自动滚|scroll/,
  sidebar: /侧边?栏|左侧|会话列表|sidebar/,
  echo: /回显|气泡|占位消息|乐观更新|本地占位|发.{0,8}(?:两条|两次|重复)/,
  message: /用户消息|提问|消息.{0,5}(?:归属|分组|回传|同步|顺序)|引导|追问|插话|steer/,
  events: /事件|回调|订阅|监听|通知|callback|listener/,
  process: /子进程|启动进程|进程.{0,3}(?:启动|退出)|worker|spawn/,
  link: /重连|连接|断开|断线|就绪|rpc|断连/,
  model: /模型选择|选择模型|模型列表|模型配置|模型名|modelpicker/,
  playback: /历史(?:消息|记录)|回放|重开|重新打开|恢复会话|快照/,
  duration: /耗时|用时|计时|时长|时间戳|timestamp|duration/,
  resume: /继续(?:按钮|执行|生成|任务)|[点按].{0,5}继续|暂停|resume/,
  preferences: /偏好|本地存储|置顶|localstorage/,
  permission: /权限|信任|审批|permission/,
  picture: /图片|图像|带图|截图|看图|image/,
  tool: /工具(?:结果|调用|执行|图标|组)|状态行|toolresult/,
  db: /数据库|sqlite|索引表|sql查询/,
}

const symptoms = {
  missing: /丢失|消失|不见|看不到|找不到|失去|失焦|不稳定|没了|不显示|没有显示|丢了|漏掉/,
  duplicate: /重复|双气泡|两次|两条|两个.{0,3}气泡|多出|两份|连发|冗余/,
  split: /错分|拆成|切成|分成|分错|新一轮|两轮|另起|归错|两次独立|切断/,
  outOfOrder: /乱序|顺序.{0,4}(?:不对|错误|错乱|颠倒|不稳定)|错位/,
  stuck: /卡住|卡死|转圈|超时|一直等|无响应|没反应|timeout/,
  unready: /未就绪|没准备好|尚未准备/,
  disconnected: /断开|断线|掉线|断连|意外退出|重连失败|连接中断/,
  blocked: /禁用|点不了|不可用|灰色|灰着|置灰|无法点击|不能点|点不动/,
  stale: /没生效|不生效|旧值|未刷新|没更新|没变化|未更新|不同步|不一致/,
  failed: /失败|报错|无法(?:创建|启动|打开|读取)|启动不了|异常退出|崩溃|闪退/,
  detached: /离底|停止自动滚|停跟|不再?跟|不再?自动滚|跟随失效|不再?贴底|跟不上|不滚动/,
  forced: /拉回|拽回|弹回|跳回|强制滚|吞掉|滚不上|拉到底|自动回到|拖回/,
  covered: /遮挡|盖住|重叠|挡住|被遮/,
  slow: /卡顿|很慢|掉帧|卡得|延迟高|很卡/,
  zero: /(?:为|是|显示|成|只有|算出)\s*(?:0|零)(?!\d)|(?<![\d.])0\s*秒/,
}

const conditions = {
  stream: /流式|边写边|正在(?:回复|生成|回答)|一边.{0,5}(?:回复|生成)|(?:生成|回答|输出)(?:期间|时|中|过程)/,
  firstSend: /首条|首次|第一条|第一次|刚建|新建|新开/,
  rapid: /连发|连按|连续|快速|多次|连点|双击/,
  switch: /切换|切到|切回|换了|换完/,
  attachment: /附件|图片|截图|带图|模板|图像/,
  emptyDirectory: /空的?(?:工作目录|目录|cwd)|(?:目录|cwd)(?:是|为|被设为)?空|(?:没指定|未指定)(?:工作目录|cwd)/,
  restore: /重启|重新打开|重开|恢复|还原|回放/,
  race: /乱序|竞态|回传|先后|早于|晚于|异步|时序|抢在/,
  migrate: /升级|迁移|更名|改名|旧版|更新版本/,
}

const matched = (rules, text) => Object.keys(rules).filter(key => rules[key].test(text))
const overlap = (left, right) => left.filter(value => right.includes(value))
const normalize = value => value.normalize('NFKC').toLowerCase()
export const applicabilityText = query => normalize(query).replace(/(?:不是|并非)[^，,。\n]{0,64}?(?:，?而是|，|,)/g, ' ')

function profile(text) {
  const topics = matched(subjects, text)
  const primary = topics.filter(x => !['picture', 'link', 'playback'].includes(x))
  return {
    // A media type or connection state alone cannot connect different UI controls.
    subjects: primary.length ? primary : topics,
    symptoms: matched(symptoms, text),
    conditions: matched(conditions, text),
  }
}

// Unknown domains may enter via a specific shared tag, never via a single
// common bigram. Keep tag names and the user's original query out of reasons.
function specificTag(item, text) {
  return item.tags.some(tag => {
    if (typeof tag !== 'string' || !/^[\p{L}\p{N}_-]{3,32}$/u.test(tag)) return false
    const word = normalize(tag)
    return text.includes(word) && normalize(item.problem).includes(word) && normalize(item.cause).includes(word)
  })
}

function applies(query, problem, circumstances, fix) {
  if (problem.conditions.length && !circumstances.length) return false
  if (problem.conditions.includes('emptyDirectory') && !circumstances.includes('emptyDirectory')) return false
  // A rule acting on a single item is unsafe when the user describes a batch.
  return !(query.conditions.includes('rapid') && /最早|首个|第一个|单条|仅一条/.test(fix))
}

function align(query, problem, item, text) {
  const shared = overlap(query.subjects, problem.subjects)
  const signs = overlap(query.symptoms, problem.symptoms)
  if (!signs.length) return null
  if (!shared.length) {
    if (problem.subjects.length || !specificTag(item, text)) return null
    shared.push('specificTag')
  }
  const circumstances = overlap(query.conditions, problem.conditions)
  if (!applies(query, problem, circumstances, item.fix)) return null
  return { subjects: shared, symptoms: signs, conditions: circumstances }
}

export function relevanceFor(query) {
  const text = applicabilityText(query)
  const request = profile(text)
  return (item, lexical) => {
    const reasons = align(request, profile(normalize(item.problem)), item, text)
    if (!reasons) return null
    // Conditions in the cause can break ties, but cannot make up for a
    // different symptom or an absent object in the original failure report.
    const detail = normalize(item.cause + ' ' + item.fix)
    const related = overlap(request.subjects, matched(subjects, detail))
    const trigger = overlap(request.conditions, matched(conditions, detail))
    if (!related.length && !trigger.length && lexical < 7) return null
    const score = 4 * reasons.subjects.length + 3 * reasons.symptoms.length + 3 * reasons.conditions.length +
      2 * related.length + trigger.length + Math.min(lexical, 12) / 12
    return { score, reasons }
  }
}
