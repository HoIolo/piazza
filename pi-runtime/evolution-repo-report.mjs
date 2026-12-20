import { repoStats } from './evolution-repo-stats.mjs'
import { containsSensitiveSecret } from './memory-store.mjs'

const cell = text => /^[\p{L}\p{N} ·_-]{1,90}$/u.test(text) && !containsSensitiveSecret(text) ? text : '—'
const key = s => /^[a-f0-9]{40,64}$/.test(s) ? s.slice(0, 7) : '—'
const row = (...cells) => '| ' + cells.join(' | ') + ' |'
const ratio = (n, d) => n + '/' + d
const kind = item => item.kind === 'review' ? '线索' : item.source ? '完整' : '同提示'
const seconds = n => (n / 1000).toFixed(1)
const label = arm => arm === 'baseline' ? '基线' : '试验'

function detail({ item, baseline: a, trial: b }) {
  const counts = metric => a[metric] + ' → ' + b[metric]
  return row(cell(item.title), key(item.commit), item.pre.passed + ' → ' + item.post.passed, key(item.prior),
    kind(item) + ' ' + key(item.source), ratio(a.passed, a.count), ratio(b.passed, b.count),
    counts('multi'), counts('checks') + ' / ' + a.of)
}

function resources(group, side, title) {
  const x = group[side]
  const cache = x.input ? (100 * x.cache / x.input).toFixed(1) + '%' : '—'
  return row(title, label(side), ratio(x.passed, x.count), x.toolCalls, x.commands, x.input, x.output, x.tokens,
    cache, seconds(x.durationMs / x.count), x.retries)
}

function diagnostics(group, side, title) {
  const x = group[side]
  return row(title, label(side), x.count, x.located, x.multi, x.behaviorPassed, x.typeFailed, x.regressions, x.unfinished)
}

function table(matched, control, line) {
  const rows = []
  for (const side of ['baseline', 'trial']) {
    if (matched.cases.length) rows.push(line(matched, side, '命中'))
    if (control.cases.length) rows.push(line(control, side, '同提示'))
  }
  return rows
}

function verdict({ stats: s, baseline, trial }) {
  if (!s.count) return '无经验命中，只有同提示复测。'
  const gap = s.count < 6 ? '样本少于 6 题，即使全胜也无法达到双侧 0.05 显著性。' : ''
  return '按题通过 ' + ratio(s.baselineSuccesses, s.count) + ' → ' + ratio(s.trialSuccesses, s.count) +
    '，新增 ' + s.gained + '，回退 ' + s.lost + '。双侧 McNemar 精确检验 p = ' + s.pValue.toPrecision(3) +
    '。按次通过 ' + ratio(baseline.passed, baseline.count) + ' → ' + ratio(trial.passed, trial.count) + '。' + gap
}

export function repoReport(run) {
  const { matched, control, all } = repoStats(run)
  const oldHits = all.filter(x => x.item.prior).length
  const stamp = new Date(run.at).toISOString().slice(0, 19).replace('T', ' ')
  return [
    run.base ? '# 统一追加收尾回合后的复测' : '# Piazza 多文件修复对照', '',
    'DeepSeek Flash · ' + stamp + ' UTC · ' + all.length + ' 个历史 Bug · ' + run.pairs.length * 2 + ' 次尝试', '',
    '**' + verdict(matched) + '**', '',
    '只给故障描述，不给修复位置。两组共用同一份脱敏记忆、父提交前端源码、工具和预算。模型自行查找、读取、编辑、新建文件并可做类型检查。' +
      (run.base ? '看到部分初评结果后，给全部原轨迹统一追加最多 5 回合并自动反馈类型错误，不提供隐藏测试。以下为包含原回合的累计数据，不能作为独立实验。' :
        '每次最多 10 回合，结束后才运行隐藏用例。'), '',
    '对相同题面与历史资料，旧规则选中 ' + oldHits + ' 题，新规则选中 ' + matched.cases.length +
      ' 题。旧规则只作本地检索对照，没有用它调用模型。完整经验包含历史处理方法，线索只说明过去的现象和原因。', '',
    '命中题每组 3 次，每次须行为断言全过且无新增 TypeScript 错误才计成功。每组至少 2 次成功才算该题通过。不要求提交的文件名与当年补丁一致。三次重复只计一个独立问题。', '',
    '同提示题每组各 1 次，有 ' + control.flips + ' 对修复结果不同，不进入主检验。', '',
    '## 逐题结果', '',
    '| 故障 | 修复 | 历史断言通过 | 旧匹配 | 新匹配 | 基线成功 | 对照成功 | 改动多文件次数 | 断言通过数 |',
    '|---|---|---:|---|---|---:|---:|---:|---:|', ...all.map(detail), '',
    '箭头表示基线到对照组。历史断言列是同一套测试在历史修复前后的结果。单题多条断言彼此相关，不能作为多道独立题。', '',
    '## 定位与修改', '',
    '| 范围 | 组别 | 尝试 | 尝试读多个目标文件 | 修改多文件 | 行为全过 | 新增类型错误 | 破坏旧行为 | 用尽回合未提交 |',
    '|---|---|---:|---:|---:|---:|---:|---:|---:|', ...table(matched, control, diagnostics), '',
    '每列单位为尝试次数，可以重叠。定位按请求读取至少两份历史补丁涉及的原文件估算，内容可能被截断，无法证明理解了根因。改动多文件按实际内容有变化的文件数至少为二统计。旧行为回退指父版本已通过的断言变为失败。回合耗尽时按当时实际文件判分。', '',
    '## 资源开销', '',
    '| 范围 | 组别 | 成功 | 模型回合 | 工具操作 | 输入 | 输出 | 总 token | 缓存读取占输入 | 每次模型等待秒数 | 重试 |',
    '|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|', ...table(matched, control, resources), '',
    '输入含缓存读写。模型等待统计归档回合的请求耗时，不含本地检查、独立提炼、未归档的中断或试跑。工具操作是一批内的各项动作。两组初始差异仅为经验，后续模型自行选择的工具及结果会改变上下文。', '',
    '## 范围和限制', '',
    '仅覆盖修复前 src 下的前端代码。类型检查使用本地依赖声明，行为检查在 QuickJS 中模拟浏览器、React 和 RPC，未启动桌面端或 Rust 后端。一次历史回放无法证明日常编码能力持续提高。', '',
    '本轮仅用于影子评估，日常提示不追加经验。记录 ' + run.id, '',
  ].join('\n')
}
