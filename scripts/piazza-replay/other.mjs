import { boot, resume } from './other-rpc.mjs'
import { trust } from './other-trust.mjs'

const modelLabel = {
  id: 'model-label',
  commit: '8f8faa0',
  file: 'src/shared/components/ModelPicker/index.tsx',
  title: '空白模型名与占位模型',
  issue: '模型选择器有时空白或显示 unknown。模型含可选字符串 name、id，名称优先，空白名称用 id 兜底。' +
    '显示时去掉首尾空白。无模型，或无有效名称且 id 缺失、空白或为占位值 unknown，均显示「未选择模型」。',
  before: ['modelLabel'],
  after: ['modelLabel'],
  setup: '',
  tests: [
    "modelLabel(null) === '未选择模型'",
    "modelLabel({ name:'', id:'unknown' }) === '未选择模型'",
    "modelLabel({ name:'   ', id:'  x-2  ' }) === 'x-2'",
    "modelLabel({ name:'  Model X  ', id:'x' }) === 'Model X'",
    "modelLabel({ id:'models/known' }) === 'models/known'",
    "modelLabel({ name:'\t', id:'  ' }) === '未选择模型'",
    "modelLabel({ id:'unknown-experimental' }) === 'unknown-experimental'",
  ],
}

const basename = {
  id: 'windows-basename',
  commit: '0fa9b95',
  file: 'src/shared/utils/path.ts',
  title: 'Windows 路径展示名',
  issue: 'Windows 目录被展示为完整路径。basename 应返回最后一个非空路径分段，支持盘符路径、UNC 共享路径及混合分隔符。' +
    '保留 POSIX 和相对路径原有语义，文件名可含反斜线。',
  before: ['basename'],
  after: ['basename'],
  setup: '',
  tests: [
    ['C:\\Piazza\\repo', 'repo'],
    ['e:/workspace\\目录\\', '目录'],
    ['\\\\host\\share\\repo\\\\', 'repo'],
    ['/home/user/project//', 'project'],
    ['/tmp/file\\name', 'file\\name'],
    ['a/b\\c', 'b\\c'],
    ['file', 'file'],
    ['', ''],
  ].map(([arg, expected]) => 'basename(' + JSON.stringify(arg) + ') === ' + JSON.stringify(expected)),
}

const order = {
  id: 'sidebar-session-order',
  commit: '4973410',
  file: 'src/features/sidebar/projectOrder.ts',
  title: '手动排序后的新增会话',
  issue: '用户拖动排序后，刚新增的会话被排到列表底部。未在 order 出现的会话应排在前面，按 createdMs 返回的时间从新到旧，' +
    '相同时间保持传入顺序。已排序的会话沿用手动顺序。不能修改原数组或复制会话对象。',
  before: ['applySessionOrder'],
  after: ['applySessionOrder'],
  setup: '',
  tests: [
    "ordered(['old','new','top'], [9,2,3], ['top','old']) === 'new,top,old'",
    "ordered(['q','m','b','a'], [3,4,5,2], ['b','missing','a']) === 'm,q,b,a'",
    "ordered(['a','b','d','c'], [8,1,2,2], ['b','a']) === 'd,c,b,a'",
    "ordered(['a','b','c'], [2,7,1], []) === 'b,a,c'",
    "ordered(['a','b','c'], [3,1,4], ['b','c','a']) === 'b,c,a'",
    "ordered([], [], ['stale']) === ''",
  ].map(condition => `(() => {
    function ordered(paths, times, saved) {
      const sessions = paths.map((path, i) => ({ path, time: times[i] }))
      const original = sessions.slice()
      const result = applySessionOrder(sessions, saved, row => row.time)
      if (!sessions.every((item, i) => item === original[i]) || !result.every(item => original.includes(item))) return null
      return result.map(item => item.path).join(',')
    }
    return ${condition}
  })()`),
}

export const otherCases = [modelLabel, basename, resume, trust, boot, order]
