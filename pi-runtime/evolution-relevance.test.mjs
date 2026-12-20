import assert from 'node:assert/strict'
import { test } from 'node:test'
import { pickLesson, pickLessonV2 } from './evolution-lessons.mjs'

const lesson = {
  problem: '输入框焦点丢失', cause: '组件依赖会变化的列表索引', fix: '改为绑定稳定的组件标识',
  avoid: '刷新全部窗口无效', tags: ['输入框', '焦点', '组件', '依赖', '列表'], verification: 'cargo 测试通过',
}

const processLesson = {
  ...lesson, problem: '子进程在工作目录为空时启动失败', cause: '目录切换失败导致子进程启动失败',
  fix: '不传空目录', tags: ['子进程启动', '目录切换', '工作目录'],
}

test('coincidental words no longer turn unrelated problems into applicable lessons', () => {
  const sidebar = { ...lesson, problem: '首条消息后侧栏会话消失', cause: '会话列表在消息落盘前刷新' }
  const echo = { ...lesson, problem: '切换模型后首次发送出现双气泡', cause: '消息回显匹配失败' }
  const bank = [sidebar, echo, processLesson]
  const unrelated = '工作目录切换后路径展示不对'
  assert.equal(pickLessonV2(bank, unrelated).item, processLesson)
  assert.equal(pickLesson(bank, unrelated), null)
  assert.equal(pickLesson(bank, '工作目录未变，子进程启动后切换信任失败'), null)
  assert.equal(pickLesson(bank, '首条消息的会话在侧栏里耗时是 0 秒'), null)
  assert.equal(pickLesson(bank, '切换会话时 RPC 未就绪，首次发送失败'), null)
  assert.equal(pickLesson(bank, '不是首次发送出双气泡，而是进程切换卡住'), null)
  const model = { ...lesson, problem: '连接未就绪时模型列表不可用', cause: '模型列表未处理连接状态' }
  assert.equal(pickLesson([model], '连接未就绪时继续按钮不可用'), null)
})

test('match symptoms and preconditions and expose labels only', () => {
  const off = { ...lesson, problem: '流式自动滚动跟随失效', cause: '流式布局后滚动高度变化' }
  const back = { ...lesson, problem: '流式输出上滚后被拽回底部', cause: '滚动方向误判' }
  const bank = [off, back]
  assert.equal(pickLesson(bank, '流式回答变长后不再自动滚动').item, off)
  const query = '正在回复时我往上翻，却又自动弹回下面'
  const hit = pickLesson(bank, query)
  assert.equal(hit.item, back)
  assert.deepEqual(hit.reasons, { subjects: ['scroll'], symptoms: ['forced'], conditions: ['stream'] })
  assert.equal(pickLesson(bank, '设置面板的滚动条总是自动弹回下面'), null)
  const echo = { ...lesson, problem: '带图消息有双气泡', cause: '图片回显文本不一致', fix: '移除最早的占位' }
  assert.equal(pickLesson([echo], '发图片显示重复气泡').item, echo)
  const files = { ...lesson, problem: '读完图片出现重复状态行', cause: '图片信息重复渲染' }
  assert.equal(pickLesson([echo, files], '连续发图片显示重复气泡'), null)
  const order = { ...lesson, problem: '异步回调乱序', cause: '异步事件顺序不稳定' }
  assert.equal(pickLesson([order], '异步事件顺序不对').item, order)
})

test('unlisted domains require a specific tag in the request, problem and cause', () => {
  const item = { ...lesson, tags: ['编译缓存'], problem: '编译缓存未刷新', cause: '编译缓存键缺少版本' }
  assert.equal(pickLesson([item], '编译缓存未刷新').item, item)
  assert.equal(pickLesson([{ ...item, tags: ['缓存'] }], '编译缓存未刷新'), null)
})

test('other triggers may offer a specific diagnostic clue, never an incompatible fix', () => {
  const prior = { ...lesson, problem: '切换模型后首次发送双气泡', cause: '本地回显匹配不正确', fix: '修改模型切换流程' }
  const q = '发图片后显示两个气泡'
  const hint = pickLesson([prior], q)
  assert.equal(hint.kind, 'review')
  assert.match(hint.text, /切换模型.+双气泡\n当时的原因：本地回显/)
  assert.doesNotMatch(hint.text, /修改模型|验证|无效尝试/)
  assert.equal(pickLesson([prior], '连续' + q), null)
  assert.equal(pickLesson([prior], '发送后界面重复显示'), null)
  assert.equal(pickLesson([prior], '空目录中的' + q), null)
  assert.equal(pickLesson([{ ...prior, fix: '移除最早占位' }], q), null)
  const exact = { ...prior, problem: '带图发送重复气泡', cause: '图片使回显匹配不正确' }
  const hit = pickLesson([prior, exact], q)
  assert.equal(hit.kind, 'strict')
  assert.equal(hit.item, exact)
})
