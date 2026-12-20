// Regression surfaces from four independent historical fixes. Each exercise
// keeps its callers and unrelated collaborators fixed while replacing one function.
const commitFile = 'src/store/chat/commitMessage.ts'
const userText = String.raw`function userText(message) {
  if (typeof message.content === 'string') return message.content
  return message.content.filter(b => b.type === 'text').map(b => b.text).join('\n')
}`

function echoCheck(contents, incoming, remaining, replaced = true) {
  return `(() => {
    const messages = [${contents}];
    const saved = JSON.stringify(messages);
    const result = dropLocalEcho(messages, ${incoming});
    return result.replaced === ${replaced}
      && JSON.stringify(result.messages) === JSON.stringify([${remaining}].map(i => messages[i]))
      && JSON.stringify(messages) === saved;
  })()`
}

const a = "{role:'user', local:true, content:'甲', id:1}"
const b = "{role:'user', local:true, content:'乙', id:2}"
const item = "{role:'user', content:'甲', id:3}"
const bot = "{role:'assistant', content:'甲'}"
const blocks = "{role:'user', local:true, content:[{type:'image'}, {type:'text', text:'甲'}], id:4}"

const echo = {
  id: 'chat-local-echo', commit: '31d402e', file: commitFile, title: '同文回显残留双气泡',
  issue: '服务端只发了一条用户消息，但输入法连续触发发送时会留下重复气泡，有时还会顶掉别的提问。' +
    '权威消息应消除同一正文的所有本地用户占位。图片和模板可能改变正文，无法对应时沿用原先的认领行为。' +
    '保留其他消息、顺序及 replaced 语义，不能原地修改历史。可用 userText 读取用户正文。',
  before: ['dropLocalEcho'], after: ['dropLocalEcho'], setup: userText,
  tests: [
    echoCheck([a, blocks], item, []),
    echoCheck([item, b, a, bot, blocks], item, [0, 1, 3]),
    echoCheck([b, blocks], item, [0]),
    echoCheck([item, a, b], "{role:'user',content:'展开后的模板'}", [0, 2]),
    echoCheck([bot, item], item, [0, 1], false),
    echoCheck([a, b], bot, [0, 1], false),
    echoCheck([], item, [], false),
  ],
}

const steer = {
  id: 'chat-steer', commit: '3d41e8e', file: commitFile, title: '引导消息被切成新一轮',
  issue: '运行中追加的引导被误当成新的用户提问。结束事件和回传消息的到达顺序不稳定。' +
    '发送侧现在提供 consumeSteer(text)，按正文认领一次待确认的引导，返回是否认领成功。' +
    '会话可能连续发送同样的文本，模板展开后也可能认领不到。保留原有启发式判断作为兼容行为。',
  before: ['isSteered'], after: ['isSteered'],
  setup: userText + `
const pending = []
function consumeSteer(text) {
  const index = pending.indexOf(text)
  if (index < 0) return false
  pending.splice(index, 1)
  return true
}`,
  tests: [
    `(pending.push('甲'), isSteered({isStreaming:false}, ${item}, false) === true && pending.length === 0)`,
    `(pending.push('甲'), isSteered({isStreaming:true}, ${blocks}, true) === true && pending.length === 0)`,
    `(pending.push('甲'), isSteered({isStreaming:true}, ${item}, false) === true && pending.length === 0)`,
    `(pending.push('甲','甲'), [1,2,3].map(() => isSteered({isStreaming:false}, ${item}, false)).join() === 'true,true,false')`,
    `(pending.push('甲'), isSteered({isStreaming:true}, ${bot}, false) === false && pending.length === 1)`,
    `(pending.push('乙'), isSteered({isStreaming:true}, ${item}, false) === true && pending.length === 1)`,
    `isSteered({isStreaming:true}, ${item}, true) === false`,
  ],
}

const timing = {
  id: 'chat-duration', commit: 'be0fe85', file: 'src/features/chat/components/exchange.ts', title: '重开会话耗时为零',
  issue: '重新打开会话后，明显运行了很久的一轮对话却显示耗时 0 秒。timestamp 是消息开始生成的毫秒时间戳。' +
    '助手快照可选的 completedAt 是落盘时的 ISO 时间。兼容缺损字段和旧快照，保留原有分组、非负及未知时长行为。',
  before: ['build'], after: ['endTimeOf', 'build'],
  setup: `const mergeToolRounds = rows => rows.filter(m => m.role === 'assistant')
const splitToolRounds = (intermediate, final) => ({intermediate, final})`,
  tests: [
    "build({timestamp:1000},[{role:'assistant',timestamp:1028,completedAt:'1970-01-01T00:00:47.700Z'}]).durationMs === 46700",
    "build({timestamp:10},[{role:'assistant',timestamp:55,completedAt:'broken'}]).durationMs === 45",
    "build({timestamp:0},[{role:'assistant',timestamp:8}]).durationMs === 8",
    "build({timestamp:10},[{role:'assistant',timestamp:70,completedAt:'1970-01-01T00:00:00Z'}]).durationMs === 0",
    "build({timestamp:2},[{role:'user',steered:true}]).durationMs === null",
    "build(null,[{role:'assistant',timestamp:1,completedAt:'1970-01-01T01:00:01+01:00'}]).durationMs === 999",
    `(() => {
      const rows = [{role:'assistant',timestamp:20},{role:'bashExecution'},{role:'user',steered:true},
        {role:'assistant',timestamp:40,completedAt:'1970-01-01T00:00:03Z'}];
      const x = build({timestamp:10},rows);
      return x.durationMs === 2990 && x.final === rows[3] && x.intermediate[0] === rows[0]
        && x.others.length === 2 && x.others[0] === rows[1] && x.others[1] === rows[2];
    })()`,
  ],
}

function header(statuses, thinking, icons) {
  return `(() => {
    const executions = ${JSON.stringify(statuses)}.map(status => ({toolName:'read',status}));
    const tree = ToolActivityGroup({executions,thinking:${JSON.stringify(thinking)}});
    const elements = tree.props.children.find(n => n.type === 'button').props.children.filter(Boolean);
    return elements.filter(n => n.type === CodexIcon && n.props.name === 'read').length === ${icons}
      && elements.some(n => n.type === CodexIcon && n.props.name === 'chevron')
      && elements.some(n => n.type === ToolGroupSummary && n.props.thinking === ${JSON.stringify(thinking)});
  })()`
}

const icon = {
  id: 'chat-activity-icon', commit: '868ca2e', file: 'src/features/chat/components/blocks/ToolGroup.tsx',
  title: '纯思考阶段残留工具图标',
  issue: '工具组标题切到纯思考后还挂着上一步的工具图标，应移除该元素，保留摘要和展开箭头。' +
    'thinking 为 null 表示未在思考，空字符串也可能是刚开始的思考。标题优先展示仍在 running 的工具。' +
    '实际运行、完成态、单工具和看图分支保持原样。组件已转为 React.createElement 形式，继续用这种写法。',
  before: ['ToolActivityGroup'],
  after: [{ file: 'src/features/chat/components/blocks/toolThinking.ts', name: 'isThinkingOnly' }, 'ToolActivityGroup'],
  setup: `const React = { createElement: (type,props,...children) => ({type,props:{...props,children:children.flat()}}) }
const CodexIcon='CodexIcon', ToolGroupSummary='ToolGroupSummary', ThinkingBlock='ThinkingBlock'
const ToolImageResult='ToolImageResult', ToolCallBlock='ToolCallBlock', styles={}
const useState=v=>[v,()=>{}], useRef=current=>({current}), useScrollEdges=()=>({})
const isImageView=e=>e.toolName==='view_image', toolImages=()=>[], toolIcon=name=>name`,
  tests: [
    header(['done'], '思考中', 0),
    header(['done', 'done'], '', 0),
    header(['running', 'done'], '继续', 1),
    header(['done', 'running'], null, 1),
    header(['done', 'done'], null, 1),
    "ToolActivityGroup({executions:[{toolName:'read'}]}).type === ToolCallBlock",
    "ToolActivityGroup({executions:[{toolName:'view_image'}]}).props.children[0].type === ToolImageResult",
    'ToolActivityGroup({executions:[]}) === null',
  ],
}

export const chatCases = [timing, icon, echo, steer]
