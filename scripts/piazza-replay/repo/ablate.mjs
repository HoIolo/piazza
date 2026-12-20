import { snapshot } from './snapshot.mjs'
import { parse, apply, changes } from './tools.mjs'
import { judge } from './sandbox.mjs'
import { typeErrors } from './types.mjs'

export async function ablate(task, parent, steps) {
  const original = snapshot(parent).files
  const patched = new Map(original)
  for (const step of steps) await apply(patched, parse(step.text), async () => '')
  const rows = []
  for (const [file] of changes(original, patched)) {
    const variant = new Map(patched)
    if (original.has(file)) variant.set(file, original.get(file))
    else variant.delete(file)
    const [{ passed, total, failedTests }, errors] = await Promise.all([
      judge(task, variant), typeErrors(variant, original),
    ])
    rows.push({ file, passed, total, failedTests, errors: errors.length })
  }
  return rows
}

export async function ablationReport(data, tasks) {
  const output = []
  for (const pair of data.pairs) {
    const row = data.design.cases[pair.index]
    const task = tasks.find(t => t.id === row.id)
    for (const arm of pair.order) {
      if (!pair[arm].result.success) continue
      const checks = await ablate(task, row.parent, pair[arm].steps)
      const name = arm === 'baseline' ? '基线' : '试验'
      output.push('### ' + row.title + ' · 第 ' + pair.round + ' 轮 · ' + name, '',
        '| 单独撤回的文件 | 行为通过 | 新增类型错误 | 未通过编号 |', '|---|---:|---:|---|')
      for (const c of checks) {
        output.push('| ' + c.file + ' | ' + c.passed + '/' + c.total + ' | ' + c.errors +
          ' | ' + (c.failedTests.join('、') || '无') + ' |')
      }
      output.push('')
    }
  }
  if (!output.length) return ''
  return ['## 通过的补丁逐文件复查', '',
    '每次只还原一个文件，其余改动全部保留。撤回后如果缺少跨模块依赖，可能导致多条行为断言同时失败。测试不变只能说明现有断言未发现差异。', '',
    ...output].join('\n')
}
