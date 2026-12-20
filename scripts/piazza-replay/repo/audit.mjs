import { join } from 'node:path'
import { writeFileSync } from 'node:fs'
import { readJSON } from '../../../pi-runtime/evolution-storage.mjs'
import { recallKey } from '../../../pi-runtime/evolution-eval.mjs'
import { repoReport } from '../../../pi-runtime/evolution-repo-report.mjs'
import { repoStats } from '../../../pi-runtime/evolution-repo-stats.mjs'
import { scope } from '../provider.mjs'
import { location, readRun } from './batch.mjs'
import { tasks } from './cases.mjs'
import { snapshot } from './snapshot.mjs'
import { apply, changes, parse } from './tools.mjs'
import { score } from './score.mjs'
import { ablationReport } from './ablate.mjs'
import { failures } from './failures.mjs'
import { diagnostics } from './diagnostics.mjs'

function load(ctx, id, review) {
  const run = readRun(ctx, id)
  if (!review) return run
  if (!/^[a-f0-9]{64}$/.test(review)) throw Error('Expected review ID')
  const data = readJSON(join(location(ctx), 'review', review + '.json'))
  if (data?.id !== review || data.base !== run.id) throw Error('Review mismatch')
  for (const [i, pair] of run.pairs.entries()) {
    for (const arm of pair.order) {
      const steps = pair[arm].steps
      const prefix = data.pairs[i][arm].steps.slice(0, steps.length)
      if (recallKey(steps) !== recallKey(prefix)) throw Error('Review did not continue original trajectory')
    }
  }
  return data
}

async function regrade(run) {
  repoStats(run)
  for (const pair of run.pairs) {
    const item = run.design.cases[pair.index]
    const task = tasks.find(t => t.id === item.id)
    if (!task || item.tests !== recallKey([task.setup, task.tests])) throw Error('Fixture mismatch')
    for (const arm of pair.order) {
      const { steps, result } = pair[arm]
      const original = snapshot(item.parent).files
      const files = new Map(original)
      for (const step of steps) await apply(files, parse(step.text), async () => '')
      const actual = await score(task, item, changes(original, files), steps)
      if (recallKey(result) !== recallKey(actual)) throw Error('Score drift')
    }
  }
  console.log('Offline grading verified', run.pairs.length * 2, 'attempts')
}

function redact(key, value) {
  if (key === 'text') return undefined
  if (key === 'actions') return value.map(x => x.op)
  if (key === 'paths' || key === 'reference' || key === 'located' || key === 'edited') return value.length
  if (key === 'errors') return value.map(x => x.code)
  return value
}

function attempt({ steps, result: r }) {
  const tags = []
  if (r.success) tags.push('通过')
  if (!r.paths.length) tags.push('无改动')
  if (r.errors.length) tags.push(r.errors.length + ' 个类型错误')
  if (r.regressions.length) tags.push('回退 ' + r.regressions.length + ' 项')
  return steps.length + ' 回合，' + r.paths.length + ' 个文件，' + r.passed + '/' + r.total +
    (tags.length ? '，' + tags.join('，') : '')
}

function detail(run) {
  const table = run.pairs.map(p => {
    const title = run.design.cases[p.index].title
    return '| ' + [title, p.round, attempt(p.baseline), attempt(p.trial)].join(' | ') + ' |'
  })
  return ['## 分轮记录', '', '| 历史问题 | 轮次 | 基线 | 试验 |', '|---|---:|---|---|', ...table, ''].join('\n')
}

function overview(runs) {
  const { all, matched, control } = repoStats(runs[0])
  const total = field => all.reduce((n, row) => n + row.item[field].passed, 0)
  const rows = runs.flatMap(run => {
    const group = repoStats(run).matched
    const stage = run.base ? '追加后累计' : '初评'
    return ['baseline', 'trial'].map(arm => {
      const a = group[arm]
      const passed = group.cases.filter(row => row[arm].success).length
      return '| ' + [stage, arm === 'trial' ? '带经验' : '原上下文', a.multi, a.typeFailed, a.behaviorPassed,
        a.passed + '/' + a.count, passed + '/' + group.cases.length].join(' | ') + ' |'
    })
  })
  return [
    '# Piazza 历史问题回放结果', '',
    '共 ' + all.length + ' 题，历史修复前通过 ' + total('pre') + ' 条行为断言，修复后通过全部 ' + total('post') +
      ' 条。下表只统计匹配到经验的 ' + matched.cases.length + ' 题。其余 ' + control.cases.length + ' 题两组提示相同，单列在下文。', '',
    '| 阶段 | 组别 | 修改多个文件 | 出现新增类型错误 | 行为全过 | 完整通过次数 | 三次至少过两次的题数 |',
    '|---|---|---:|---:|---:|---:|---:|', ...rows, '',
    '完整通过要求行为断言全过且没有新增类型错误。追加阶段沿用初评的文件和对话，结果不能与初评相加。重复尝试同一题不能扩大独立问题的数量。', '',
  ].join('\n')
}

async function exportEvidence(folder, runs) {
  const doc = runs.map(run => [repoReport(run), diagnostics(run), detail(run), failures(repoStats(run).all)].join('\n'))
  for (const [i, run] of runs.entries()) doc[i] += '\n' + await ablationReport(run, tasks)
  const notes = [
    '## 实验过程', '',
    '第一阶段使用固定的 10 回合上限。因多次未完成编辑，第二阶段统一允许在原轨迹上再用 5 回合。模型看不到任一阶段的判分结果。只按实际最终文件判分，无改动保留父版本分数。', '',
    '程序只自动提供工具接口和问题，匹配在发起请求前由本机独立计算。两组都对公共记忆中的主目录路径做了相同替换。没有给出目标路径或候选函数。历史经验可能包含过去使用过的术语。', '',
    '学习来源按每题的父提交过滤，排除这 6 道题的目标提交。选题与学习材料都来自 Piazza 项目，属于开发阶段的探索性对照。启动时的文本协议试跑没有完成修复。修复 SDK 历史消息格式后复用已保存的工具步骤。', '',
    '本报告统计已归档的步骤。先前中断批次与学习调用不在内。每轮新启动的模型请求无会话间共享消息，提供商可能复用前缀缓存。不能把命中率、token 或用时变化归因于单一因素。', '',
    '## 用户问题', '', ...tasks.map(t => '- **' + t.title + '**　' + t.issue), '',
  ]
  writeFileSync(join(folder, 'piazza-repo-bugs.md'), [overview(runs), ...doc, notes.join('\n')].join('\n'))
  writeFileSync(join(folder, 'piazza-repo-audit.json'), JSON.stringify(runs, redact, 2))
}

const [provider, model, id, review, folder] = process.argv.slice(2)
const ctx = scope(provider, model)
const runs = [load(ctx, id)]
if (review) runs.push(load(ctx, id, review))
for (const run of runs) await regrade(run)
if (folder) await exportEvidence(folder, runs)
