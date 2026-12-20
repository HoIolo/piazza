import { freshStats } from './evolution-fresh-stats.mjs'

const feedback = { original: '原版', harness: '反馈', experience: '反馈与经验' }
const balanced = { original: '原版', harness: '分配预算', experience: '分配预算与经验' }
const row = (...cells) => '| ' + cells.join(' | ') + ' |'
const ratio = (n, d) => d ? n + '/' + d : '—'
const seconds = ms => (ms / 1000).toFixed(1)
const step = n => n || '—'

function comparison(label, x) {
  return row(label, x.cases, x.n, ratio(x.before, x.n), ratio(x.after, x.n), x.gained, x.lost)
}

function overview({ mechanism, effect, control }, name) {
  const table = [
    '## 完整修复', '',
    '| 对照 | 独立题数 | 配对次数 | 前组通过 | 后组通过 | 仅后组通过 | 仅前组通过 |',
    '|---|---:|---:|---:|---:|---:|---:|',
    comparison('原版 → ' + name.harness + ' · 全部', mechanism),
  ]
  const change = name.harness + ' → ' + name.experience
  if (effect.n) table.push(comparison(change + ' · 命中', effect))
  if (control.n) table.push(comparison(change + ' · 未命中', control))
  return [
    ...table, '',
    '按同题同轮配对。第一行评估工具机制。仅在命中的 ' + effect.cases +
      ' 题上比较追加经验的效果。未命中时后两组初始提示相同，仅用于观察波动。', '',
    '每次修复须全部行为断言通过且无新增 TypeScript 错误。每题每组重复两次，按尝试次数统计。重复和同一题内的多条断言都不增加独立题数。', '',
  ]
}

function quality(groups, name) {
  return [
    '## 最终代码', '',
    '| 组别 | 完整通过 | 行为全过 | 新增类型错误 | 有改动 | 修改多个文件 | 原失败转通过 | 原通过转失败 |',
    '|---|---:|---:|---:|---:|---:|---:|---:|',
    ...groups.map(g => row(name[g.arm], ratio(g.passed, g.n), g.behavior, g.typed, g.changed, g.multi,
      ratio(g.fixed, g.broken), ratio(g.regressions, g.prior))), '',
    '以下分组汇总均含全部题。前五项按尝试计。最后两项按断言计，与修复前的父版本比较。没有改动沿用父版本分数。语法或加载错误可同时影响多条断言。', '',
  ]
}

function execution(groups, name) {
  return [
    '## 定位、修改和验证', '',
    '| 组别 | 读取多个相关文件 | 重复查询 | 提醒次数 | 写入批次 | 写入失败批次 | 前四回合写入 | 从未写入 | 首次写入回合中位数 |',
    '|---|---:|---:|---:|---:|---:|---:|---:|',
    ...groups.map(g => row(name[g.arm], g.located, g.repeats, g.hints, g.writes, g.refused,
      g.early, g.never, step(g.first))), '',
    '定位仅表示请求读取至少两个历史修复涉及的原文件。重复查询包括相同参数的搜索、查找与阅读，成功写入后清空去重记录。写入按工具接受的批次计，最终差异另计。中位数仅包含实际写入过的尝试。', '',
    '| 组别 | 有效检查批次 | 写入后检查过 | 首次写入后检查的中位回合 | 最后写入后检查过 |',
    '|---|---:|---:|---:|---:|',
    ...groups.map(g => row(name[g.arm], g.checks, ratio(g.checked, g.n - g.never),
      step(g.verified), ratio(g.finalCheck, g.n - g.never))), '',
    '验证统计模型主动请求并执行的类型检查，同批先写再查也计入。分母为写入过的尝试。中位数取有过写后检查的尝试，按任务开始时计回合。最终判分不算主动检查。', '',
  ]
}

function resources(groups, name) {
  return [
    '## 模型开销', '',
    '| 组别 | 回合 | 操作 | 输入 | 输出 | 总 token | 缓存读取占输入 | 等待中位秒数 | 重试 |',
    '|---|---:|---:|---:|---:|---:|---:|---:|---:|',
    ...groups.map(g => row(name[g.arm], g.steps, g.operations, g.input, g.output, g.input + g.output,
      g.input ? (100 * g.cache / g.input).toFixed(2) + '%' : '—', seconds(g.wait), g.retries)), '',
    '输入包含缓存读写。用量来自已归档的模型返回值。每次修复累计模型请求等待时间后取组内中位数，含回合内重试，不含本地检查和未归档的中断。不同工具轨迹与提供商缓存会影响开销。', '',
  ]
}

function byTask(tasks, name) {
  const count = jobs => ratio(jobs.filter(j => j.success).length, jobs.length)
  return [
    '## 逐题记录', '',
    row('编号', '历史问题', '修复提交', '经验来源', '历史断言通过数', '原版', name.harness, name.experience),
    '|---|---|---|---|---:|---:|---:|---:|',
    ...tasks.map((t, i) => row(i + 1, t.title, t.commit.slice(0, 7), t.source?.slice(0, 7) ?? '—',
      t.pre + ' → ' + t.total, count(t.original), count(t.harness), count(t.experience))), '',
  ]
}

function attempts(task, index, name) {
  return [0, 1].flatMap(i => [task.original[i], task.harness[i], task.experience[i]].map(r =>
    row(index + 1, r.round, name[r.arm], r.steps, r.repeats, step(r.first), step(r.verified), r.files,
      ratio(r.passed, r.total), r.errors, r.success ? '通过' : '未通过')))
}

function introduction(strategy) {
  if (strategy === 'balanced') return [
    '# Piazza 批量工具返回结果对照', '',
    '三组交错重跑，未复用之前的答案或耗时，也未追加收束提醒。原版按顺序截断。另两组在相同 16,000 字符上限下为每项操作分配空间，按完整行截取并标明续读位置。', '',
  ]
  const extra = strategy === 'focused'
  return [
    extra ? '# 第二版工具反馈复测' : '# Piazza 编码流程与历史经验对照', '',
    extra ? '探索性复测沿用初评原版组的 8 次记录，另跑 16 次。根据已读范围分阶段提示，未增加回合或放宽判分标准。不能把两阶段相加。' :
      '初评在明确给定修复任务的前提下测试，不评估自动识别用户意图的准确率。', '',
  ]
}

export function freshReport(run) {
  const data = freshStats(run)
  const { tasks, groups } = data
  const name = run.design.strategy === 'balanced' ? balanced : feedback
  return [
    ...introduction(run.design.strategy),
    'DeepSeek Flash · 影子评估 · ' + tasks.length + ' 个历史问题 · 两轮 · ' + run.jobs.length + ' 次修复尝试', '',
    '三组从同一题的修复前源码开始，共用故障描述、脱敏记忆、工具、模型和每次最多 10 回合的预算。不提供答案或隐藏测试。' +
      (name === feedback ? '反馈组按工具执行情况提示减少重复查找、尽早修改和验证。' : '') +
      '经验组在问题末尾追加匹配到的历史经验。', '',
    ...overview(data, name), ...quality(groups, name), ...execution(groups, name), ...resources(groups, name), ...byTask(tasks, name),
    '## 逐次记录', '',
    '| 题 | 轮 | 组别 | 总回合 | 重复查询 | 首次写入回合 | 修改后首次检查回合 | 改动文件 | 行为通过 | 新增类型错误数 | 结果 |',
    '|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---|',
    ...tasks.flatMap((task, index) => attempts(task, index, name)), '',
    '## 适用范围', '',
    '本轮经验根据更早的 Git 提交推断定位和改动范围，验证来自本地复查。没有重建历史开发者的真实搜索过程，也未评测日常积累的个人经验。', '',
    '测试将一批操作视为一个回合，线上按实际工具结果逐项处理。未检验日常对话中自动识别修改意图的准确率。', '',
    '范围为历史前端源代码和模拟的浏览器、React 与 RPC 环境，未覆盖完整桌面端或 Rust 后端。样本有限，结果无法证明持续变强，也不能直接推算日常响应速度或缓存命中率。', '',
    '证据摘要 ' + run.id, '',
  ].join('\n')
}
