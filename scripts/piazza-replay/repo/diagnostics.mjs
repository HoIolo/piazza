import { repoStats } from '../../../pi-runtime/evolution-repo-stats.mjs'

const row = (...fields) => '| ' + fields.join(' | ') + ' |'
const format = (n, d) => n + '/' + d

function firstEdit({ steps }) {
  const index = steps.findIndex(s => s.actions.some(a => a.op === 'edit' || a.op === 'create'))
  return index < 0 ? Infinity : index + 1
}

function timing(label, cases, side, group) {
  const rounds = cases.flatMap(c => c.pairs.map(p => firstEdit(p[side])))
  const by = n => rounds.filter(x => x <= n).length
  const edited = rounds.filter(Number.isFinite).length
  return row(label, group, by(4), by(7) - by(4), by(10) - by(7), edited - by(10), rounds.length - edited)
}

function waits(label, cases, side, group) {
  const times = cases.flatMap(c => c.pairs.map(p =>
    p[side].steps.reduce((total, step) => total + step.duration, 0)
  )).sort((a, b) => a - b)
  const mid = Math.floor(times.length / 2)
  const median = times.length % 2 ? times[mid] : (times[mid - 1] + times[mid]) / 2
  const seconds = ms => (ms / 1000).toFixed(1)
  return row(label, group, times.length, seconds(median), seconds(times.at(-1)))
}

function arm(cases, side) {
  let fixed = 0, broken = 0, regressed = 0, good = 0, modified = 0, empty = 0, compiled = 0
  for (const { item, pairs } of cases) {
    for (const pair of pairs) {
      const result = pair[side].result
      const prior = item.pre.failedTests
      broken += prior.length
      good += item.pre.passed
      fixed += prior.filter(n => !result.failedTests.includes(n)).length
      regressed += result.regressions.length
      if (result.paths.length) modified++
      else empty++
      if (result.paths.length && !result.errors.length) compiled++
    }
  }
  return [modified, empty, compiled, format(fixed, broken), format(regressed, good)]
}

export function diagnostics(run) {
  const { matched, control } = repoStats(run)
  const output = []
  const timeline = []
  const latency = []
  for (const [label, group] of [['命中', matched], ['同提示', control]]) {
    if (!group.cases.length) continue
    output.push(row(label, '基线', ...arm(group.cases, 'baseline')))
    output.push(row(label, '试验', ...arm(group.cases, 'trial')))
    timeline.push(timing(label, group.cases, 'baseline', '基线'), timing(label, group.cases, 'trial', '试验'))
    latency.push(waits(label, group.cases, 'baseline', '基线'), waits(label, group.cases, 'trial', '试验'))
  }
  return [
    '## 每次修复的模型等待时间', '',
    '| 范围 | 组别 | 尝试次数 | 中位秒数 | 最长秒数 |',
    '|---|---|---:|---:|---:|', ...latency, '',
    '按一次修复内已归档的模型请求耗时求和，包含同一步内的重试。多次修复并发进行。这里不计未归档的中断，也不代表日常会话延迟。', '',
    '## 首次尝试修改的回合', '',
    '| 范围 | 组别 | 第 1–4 回合 | 第 5–7 回合 | 第 8–10 回合 | 追加阶段 | 未尝试 |',
    '|---|---|---:|---:|---:|---:|---:|', ...timeline, '',
    '按首次请求编辑或创建文件的时间归类，每次尝试只计一次。即使该请求因行号冲突等原因未能写入，也计为发起过修改。初评没有追加回合。', '',
    '## 已有行为与缺陷的变化', '',
    '| 范围 | 组别 | 产生改动的尝试 | 零改动 | 有改动且类型通过 | 原来失败的断言转为通过 | 原来通过的断言转为失败 |',
    '|---|---|---:|---:|---:|---:|---:|', ...output, '',
    '后两列按各次修复在同一道题的父提交上对照。无修改不会算作新修复。语法错误或加载失败可能导致同一文件涉及的多项行为一起失败。断言变化不参与主检验。', '',
  ].join('\n')
}
