import { pairedStats, recallKey } from './evolution-eval.mjs'
import { containsSensitiveSecret } from './memory-store.mjs'

const table = (...cells) => '| ' + cells.join(' | ') + ' |'
const short = hash => /^[a-f0-9]{7,64}$/.test(hash) ? hash.slice(0, 10) : '—'
const percent = (n, total) => total ? (n * 100 / total).toFixed(1) + '%' : '—'
const ratio = (n, total) => n + '/' + total + ' (' + percent(n, total) + ')'
const sum = (rows, key) => rows.reduce((n, row) => n + Number(row[key]), 0)
const label = text => /^[\p{L}\p{N}/ ._-]{1,96}$/u.test(text) && !containsSensitiveSecret(text) ? text : '—'
const seconds = ms => (ms / 1000).toFixed(2) + ' 秒'

function validArm(arm, total) {
  const counters = ['input', 'output', 'cacheRead', 'cacheWrite', 'tokens', 'passed']
  return arm && counters.every(k => Number.isSafeInteger(arm[k]) && arm[k] >= 0) &&
    Number.isFinite(arm.durationMs) && arm.durationMs >= 0 && arm.passed <= total &&
    arm.success === (arm.passed === total) && Boolean(arm.contextHash)
}

function validAttempts({ attempts, lessons, total }, rounds) {
  if (attempts.length !== rounds || new Set(attempts.map(a => a.round)).size !== rounds) return false
  if (!attempts.every(a => validArm(a.baseline, total) && validArm(a.trial, total))) return false
  const { baseline, trial } = attempts[0]
  if ((baseline.contextHash !== trial.contextHash) !== Boolean(lessons.length)) return false
  return attempts.every(a => a.baseline.contextHash === baseline.contextHash && a.trial.contextHash === trial.contextHash)
}

function verify(run) {
  const sources = new Set(run.learned.map(x => x.commit))
  const seen = new Set()
  if (run.rounds !== 3) throw new Error('需要每题三轮配对记录')
  for (const bug of run.cases) {
    const commit = short(bug.commit).slice(0, 7)
    if (commit === '—' || seen.has(commit)) throw new Error('修复提交缺失或重复')
    if ([...sources].some(s => s.startsWith(commit)) || !bug.lessons.every(s => sources.has(s))) {
      throw new Error('经验来源与待测题重叠或来源不明')
    }
    if (!(bug.brokenPassed < bug.total && bug.fixedPassed === bug.total)) throw new Error('历史修复未能复现')
    if (!validAttempts(bug, run.rounds)) throw new Error('配对、上下文或判分记录不一致')
    seen.add(commit)
  }
}

function summarize(bug) {
  const arm = key => {
    const rows = bug.attempts.map(attempt => attempt[key])
    const wins = sum(rows, 'success')
    return { wins, success: wins > rows.length / 2, tokens: sum(rows, 'tokens'),
      durationMs: sum(rows, 'durationMs'), toolCalls: 0, corrections: 0 }
  }
  return { caseId: bug.commit, baseline: arm('baseline'), trial: arm('trial'), bug }
}

function detail({ baseline, trial, bug }) {
  const result = baseline.success === trial.success ? '持平' : trial.success ? '新增' : '回退'
  const history = bug.brokenPassed + ' → ' + bug.fixedPassed + ' / ' + bug.total
  const source = bug.lessons.map(short).join('、') || '无'
  return table(label(bug.title), short(bug.commit), history, source, baseline.wins + '/3', trial.wins + '/3', result)
}

function section(group, matched) {
  const heading = matched ? '## 命中经验的 Bug' : '## 未命中经验的同提示复测'
  if (!group.length) return [heading, '', matched ? '没有可检验的经验。' : '本轮没有同提示参照。', '']
  const { count, baselineSuccesses, trialSuccesses, gained, lost, pValue } = pairedStats(group)
  const trials = group.flatMap(g => g.bug.attempts)
  const flips = trials.filter(a => a.baseline.success !== a.trial.success).length
  const result = '按题通过 ' + baselineSuccesses + '/' + count + ' → ' + trialSuccesses + '/' + count +
    '，新增 ' + gained + '，回退 ' + lost + '，持平 ' + (count - gained - lost) + '。'
  return [
    heading, '',
    result + (matched ? '双侧 McNemar 精确检验 p = ' + Number(pValue.toPrecision(4)) + '。' :
      '两组提示相同，' + flips + '/' + trials.length + ' 对请求的通过结果不同，仅用于观察重复请求波动。'), '',
    '| 历史问题 | 修复提交 | 历史测试通过数（修复前 → 后） | 经验源提交 | 基线通过轮数 | 试验通过轮数 | 多数判定 |',
    '|---|---|---:|---|---:|---:|---|', ...group.map(detail), '',
  ]
}

function usage(group, title, arm, name) {
  const rows = group.flatMap(item => item.bug.attempts.map(a => a[arm]))
  const time = sum(rows, 'durationMs')
  const cached = sum(rows, 'cacheRead')
  const input = sum(rows, 'input') + cached + sum(rows, 'cacheWrite')
  return table(title, name, ratio(sum(rows, 'success'), rows.length), input, cached, percent(cached, input),
    sum(rows, 'output'), sum(rows, 'tokens'), seconds(time), seconds(time / rows.length))
}

function resources(all, matched, noise) {
  const groups = [['全部', all], ['命中', matched], ['同提示', noise]]
  return [
    '## 单次请求与开销', '',
    '| 范围 | 版本 | 单次修复通过率 | 输入 | 缓存读取 | 命中率 | 输出 | 总 token | 总耗时 | 平均耗时 |',
    '|---|---|---:|---:|---:|---:|---:|---:|---:|---:|',
    ...groups.filter(([, group]) => group.length).flatMap(([title, group]) => [
      usage(group, title, 'baseline', '基线'), usage(group, title, 'trial', '试验'),
    ]), '',
    '输入包含缓存读写，命中率按缓存读取量占总输入的比例计算。耗时为模型请求计时，受网络和缓存预热影响，不能推断日常响应速度。', '',
  ]
}

function verdict(matched) {
  if (!matched.length) return '没有命中经验，无法判断经验的影响。'
  const { significantGain, netGain, pValue, baselineSuccesses } = pairedStats(matched)
  if (significantGain) return '在本轮命中经验的修复题中，通过率显著提高。'
  if (netGain < 0 && pValue <= 0.05) return '在本轮命中经验的修复题中，通过率显著下降。'
  const room = matched.length - baselineSuccesses
  let limit = ''
  if (room === 0) limit = '基线按题全通过，这组题无法再测出新增修复，也不能据此认定两种方法等效。'
  else if (room < 6) limit = '基线未通过的题少于 6 道，即使全部补齐且没有回退，双侧 p 值也会大于 0.05。'
  return '本轮没有足够证据表明经验提高了修复通过率。' + limit
}

export function report(run) {
  verify(run)
  const all = run.cases.map(summarize)
  const matched = all.filter(x => x.bug.lessons.length)
  const used = new Set(matched.flatMap(x => x.bug.lessons)).size
  const noise = all.filter(x => !x.bug.lessons.length)
  const time = new Date(run.at).toISOString().slice(0, 19).replace('T', ' ')
  return [
    '# Piazza 历史 Bug 修复对照', '',
    [label(run.provider), label(run.modelName), time + ' UTC', all.length + ' 个历史提交', all.length * 6 + ' 次请求'].join(' · '), '',
    '**' + verdict(matched) + '**', '',
    '两组保留同一份原有上下文和修复前的函数。从更早的提交得到 ' + run.learned.length +
      ' 条经验，试验组只在命中时追加。' + matched.length + '/' + all.length + ' 题命中，共使用 ' + used +
      ' 条不同来源的经验。未命中题单列，不进入主检验。', '',
    '每次修复必须通过该题全部测试。每题每组各跑 3 轮，至少 2 轮通过才算修复。三轮不能当作三个独立样本，每个提交只计一次。', '',
    ...section(matched, true), ...section(noise, false), ...resources(all, matched, noise),
    '## 证据范围', '',
    '历史测试通过数用于核对同一组行为断言能复现原缺陷且接受历史修复。测试只覆盖抽出的函数和模拟依赖，未运行完整仓库。' +
      '同项目的问题可能相关，一次回放也不能证明编码能力随时间持续增强。', '',
    '记录 ' + short(run.id) + ' · 系统上下文 ' + short(run.systemHash) + ' · 题集 ' + short(run.suiteHash), '',
  ].join('\n')
}

// Same bugs do not become independent samples when replayed on another day.
function cohort(run) {
  const ids = run.cases.filter(c => c.lessons.length).map(c => c.commit).sort()
  return recallKey([run.modelName, run.provider, run.version, run.settings, run.systemHash, run.suiteHash, ids])
}

export function timeline(records) {
  if (records.length < 2) return ''
  const latest = cohort(records.at(-1))
  const lines = records.map(run => {
    verify(run)
    const stats = pairedStats(run.cases.filter(c => c.lessons.length).map(summarize))
    return table(new Date(run.at).toISOString().slice(0, 16).replace('T', ' '), short(run.id),
      cohort(run) === latest ? '同条件' : '条件有变', stats.count, stats.baselineSuccesses,
      stats.trialSuccesses, stats.gained, stats.lost, stats.pValue.toFixed(3))
  })
  return [
    '## 历次配对回放', '',
    '| UTC 时间 | 记录 | 与最近一次比较 | 命中题数 | 基线 | 加经验 | 新增 | 回退 | p 值 |',
    '|---|---|---|---:|---:|---:|---:|---:|---:|---:|', ...lines, '',
    '仅在模型标识、设置、原提示、题库和命中题目均相同时标注同条件。同题复测不合并样本，未校正多次比较。', '',
  ].join('\n')
}
