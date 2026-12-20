import { join } from 'node:path'
import { writeFileSync } from 'node:fs'
import { scope } from '../provider.mjs'
import { freshTasks } from './fresh-plan.mjs'
import { ablate } from './ablate.mjs'
import { recallKey } from '../../../pi-runtime/evolution-eval.mjs'
import { freshStats } from '../../../pi-runtime/evolution-fresh-stats.mjs'
import { freshReport } from '../../../pi-runtime/evolution-fresh-report.mjs'
import { readJSON } from '../../../pi-runtime/evolution-storage.mjs'
import { workflowText } from '../../../pi-runtime/evolution-workflow.mjs'

const ctx = scope('magpie', 'DeepSeek Flash')
const labels = { original: '原版', harness: '反馈', experience: '反馈与经验' }
const row = (...cells) => '| ' + cells.join(' | ') + ' |'

function read(id) {
  if (!/^[a-f0-9]{64}$/.test(id)) throw Error('Expected evidence ID')
  const run = readJSON(join(ctx.dir, 'workflow-replay', id + '.json'))
  if (run?.id !== id || run.design.model !== ctx.model) throw Error('Missing evidence')
  freshStats(run)
  for (const [i, t] of run.design.cases.entries()) {
    const task = freshTasks[i]
    if (task.id !== t.id || t.tests !== recallKey([task.setup, task.tests])) throw Error('Fixture mismatch')
  }
  return run
}

function matching(a, b) {
  const baseline = r => recallKey(r.jobs.filter(j => j.arm === 'original'))
  if (b.design.base !== a.id || baseline(a) !== baseline(b)) throw Error('Different original')
  if (recallKey(a.design.cases) !== recallKey(b.design.cases)) throw Error('Different cases')
}

function sanitized(key, value) {
  if (key === 'text') return undefined
  if (key === 'errors') return value.map(e => e.code)
  if (key === 'actions') return value.map(a => a.op)
  if (['paths', 'located', 'edited', 'reference'].includes(key)) return value.length
  return value
}

function questions(run) {
  return ['## 题面与实际匹配的历史经验', '',
    ...run.design.cases.flatMap((t, i) => [
      '### ' + (i + 1) + '. ' + t.title, '', t.issue, '',
      t.source ? t.source.slice(0, 7) + '　' + workflowText(t.workflow, true) : '未命中', '',
    ]),
  ].join('\n')
}

function detail(run) {
  const table = run.design.cases.flatMap((t, i) => t.labels.map((label, n) => {
    const failures = arm => run.jobs.filter(j => j.index === i && j.arm === arm && j.result.failedTests.includes(n + 1)).length
    return row(i + 1, n + 1, label, t.pre.failedTests.includes(n + 1) ? '未通过' : '通过',
      ...run.design.arms.map(failures))
  }))
  return ['## 各断言失败次数', '', '每组两次独立尝试，0 表示两次都满足该项行为。', '',
    '| 题 | 项 | 检查行为 | 父版本 | 原版 | 反馈 | 反馈与经验 |',
    '|---|---|---|---|---:|---:|---:|', ...table, ''].join('\n')
}

async function inspect(run) {
  const doc = []
  for (const j of run.jobs.filter(j => j.result.success)) {
    const t = run.design.cases[j.index]
    const result = await ablate(freshTasks[j.index], t.parent, j.steps)
    doc.push('## 通过的补丁逐文件复查', '',
      t.title + ' · 第 ' + j.round + ' 轮 · ' + labels[j.arm], '',
      '每行只撤销一个文件，其余改动保留。跨文件接口缺失时，多个断言可能一同失败。通过仅表示当前断言未发现差异。', '',
      '| 撤销文件 | 行为通过 | 新增类型错误数 | 未通过项 |', '|---|---:|---:|---|')
    for (const r of result) {
      doc.push(row(r.file, r.passed + '/' + r.total, r.errors, r.failedTests.join('、') || '无'))
    }
    doc.push('')
  }
  return doc.join('\n')
}

const [initial, focused, folder] = process.argv.slice(2)
const runs = [read(initial), read(focused)]
matching(...runs)
const docs = []
for (const run of runs.toReversed()) docs.push(freshReport(run), await inspect(run), detail(run))
docs.push(questions(runs[0]))
writeFileSync(join(folder, 'piazza-workflow-bugs.md'), docs.join('\n'))
writeFileSync(join(folder, 'piazza-workflow-audit.json'), JSON.stringify(runs, sanitized, 2))
console.log('Exported', runs.map(r => r.id.slice(0, 8)))
