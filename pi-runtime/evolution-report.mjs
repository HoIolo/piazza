import { evaluatePairs, pairedStats, recallKey } from './evolution-eval.mjs'
import { containsSensitiveSecret } from './memory-store.mjs'

const WEEK = 7 * 86_400_000
const names = new Map(Object.entries({
  wrap: '循环下标', paging: '尾页偏移', overlap: '区间交集', bill: '计时收费',
  window: '跨日时段', bounce: '往返帧', center: '页码居中', budget: '容量分配',
  leap: '闰年', round: '数值舍入', version: '版本比较', hit: '列表点击',
  fit: '图片缩放', clamp: '范围限制', business: '工作日', angle: '旋转角度',
}))
const reasons = new Map(Object.entries({
  too_few_pairs: '题数不足', no_clear_gain: '无明确收益', duplicate_case: '重复题目',
  success_regression: '原先通过的题退化', correction_regression: '纠正增加',
  toolCalls_regression: '工具调用增加', durationMs_regression: '耗时增加', tokens_regression: 'token 增加',
  no_significant_gain: '通过率增益不显著', incomplete_suite: '未完成整套题',
  inconsistent_evidence: '证据不一致', unproven_candidate: '候选命中或增益不足',
  no_candidate_gain: '候选经验的独立增益不足',
}))

const numeric = value => Number.isFinite(value) && value >= 0
const total = (rows, key) => rows.reduce((sum, r) => sum + (numeric(r[key]) ? r[key] : NaN), 0)
const number = value => numeric(value) ? value : '—'
const pText = p => numeric(p) ? p.toPrecision(3) : '—'
const table = values => '| ' + values.join(' | ') + ' |'
const change = (a, b) => a + ' → ' + b
const publicName = /^[\p{L}\p{N}][\p{L}\p{N}_. -]{0,79}(\/[\p{L}\p{N}][\p{L}\p{N}_. -]{0,79})?$/u

function cache(rows, key = 'input') {
  const read = total(rows, 'cacheRead')
  const input = read + total(rows, 'cacheWrite') + total(rows, key)
  return input > 0 ? (100 * read / input).toFixed(1) + '%' : '—'
}

function week(rows, label) {
  const outcomes = ['verified', 'failed', 'aborted'].map(o => rows.filter(r => r.outcome === o).length)
  const unknown = rows.length - outcomes.reduce((sum, n) => sum + n, 0)
  const calls = total(rows, 'toolCalls') / rows.length
  return table([label, rows.length, ...outcomes, unknown, rows.filter(r => r.correction === true).length,
    numeric(calls) ? calls.toFixed(1) : '—', cache(rows, 'inputTokens')])
}

export function history(rows, now) {
  const since = time => rows.filter(r => numeric(r?.at) && r.at >= time - WEEK && r.at < time)
  return [
    '## 实际工作记录', '',
    '| 时段 | 轮数 | 验证通过 | 失败 | 中断 | 未知 | 疑似纠正 | 工具/轮 | 缓存命中率 |',
    '|---|---:|---:|---:|---:|---:|---:|---:|---:|',
    week(since(now + 1), '最近 7 天'), week(since(now + 1 - WEEK), '此前 7 天'), '',
    '验证通过仅指检测到验证命令成功，未知不计为通过。任务难度和数量会变化，这些数值只反映流程相关性。',
  ]
}

function gateDecision(result, recorded) {
  const pass = result.pass && recorded?.pass === true
  const blocked = [...new Set([...result.reasons, ...(recorded?.reasons ?? [])]
    .map(r => reasons.get(r) ?? '其他准入条件未满足'))]
  const decision = pass ? '通过' : '未通过' + (blocked.length ? '（' + blocked.join('、') + '）' : '')
  return { pass, decision }
}

function summarize(run) {
  const result = evaluatePairs(run.pairs)
  const { suiteHash, cases = [] } = run.evidence ?? {}
  const ids = run.pairs?.map(p => p?.caseId).sort()
  const sample = recallKey([run.model, run.settings, run.project, suiteHash, ids])
  const digest = typeof run.digest === 'string' && /^[0-9a-f]{64}$/.test(run.digest) ? run.digest.slice(0, 10) : '—'
  const hits = cases.filter(c => !c.skipped && c.trialEntries?.length).length
  const { pass, decision } = gateDecision(result, run.decision)
  return { ...result, sample, suiteHash, digest, hits, pass, decision, run }
}

function timeline(item, latest) {
  const { run, sample, suiteHash, digest, stats: s, hits } = item
  const time = new Date(run.at).toISOString().slice(0, 19).replace('T', ' ')
  const comparable = suiteHash && sample === latest.sample && s.pValue !== null && s.count > 0
  return table([time, digest, comparable ? '同题' : '不可比', s.count,
    change(s.baselineSuccesses, s.trialSuccesses), s.gained, s.lost, s.netGain, pText(s.pValue), hits])
}

function trace(item, index) {
  const name = names.get(item.caseId) ?? '题目 ' + (index + 1)
  if (item.skipped) return table([name, '—', '—', '上下文相同，跳过', '—'])
  const score = arm => number(arm?.passed) + '/' + number(item.testCount)
  const { baseline, trial } = item
  const result = baseline?.success ? (trial?.success ? '均通过' : '退化') : (trial?.success ? '新增' : '均未通过')
  return table([name, score(baseline), score(trial), result, number(item.trialEntries?.length)])
}

function resources({ run, baseline: a, trial: b, count }) {
  const rate = arm => {
    const rows = (run.usage ?? []).filter(r => r.arm === arm)
    return rows.length === count ? cache(rows) : '—'
  }
  const seconds = ms => (ms / 1000).toFixed(2) + ' 秒'
  return '总耗时 ' + change(seconds(a.durationMs), seconds(b.durationMs)) +
    '，总 token ' + change(a.tokens, b.tokens) + '，工具调用 ' + change(a.toolCalls, b.toolCalls) +
    '，缓存命中率 ' + change(rate('baseline'), rate('trial')) + '。'
}

function candidateEffect(controls) {
  if (!controls?.length) return '尚无移除候选经验的对照样本，无法证明候选经验本身的贡献。'
  const s = pairedStats(controls)
  if (s.pValue === null) return '候选经验对照记录不完整或重复，无法判断独立贡献。'
  const verdict = s.significantGain && !s.lost ? '本轮有显著正向差异。' : '尚无充分证据说明候选经验有独立增益。'
  return '同一召回策略下，移除 → 保留候选经验（' + s.count + ' 题），通过 ' +
    change(s.baselineSuccesses, s.trialSuccesses) + '，新增 ' + s.gained + '，退化 ' + s.lost +
    '，p = ' + pText(s.pValue) + '。' + verdict
}

function comparisons(runs) {
  if (!runs.length) return ['尚无成对实测，无法判断编码能力是否提升。', '', candidateEffect()]
  const items = runs.map(summarize)
  const latest = items.at(-1)
  const { stats: s, run, pass, decision } = latest
  const improved = s.significantGain && pass && s.lost === 0 && latest.suiteHash
  const verdict = improved ? '本轮修复题通过率有统计显著提升。' : '尚无充分证据说明编码能力提升。'
  return [
    '**' + verdict + '** 最近一轮准入' + decision + '。', '',
    '## 历次实测', '',
    '| UTC 时间 | 策略摘要 | 与最新轮相比 | 题数 | 基线 → 试验通过 | 新增 | 退化 | 净增 | p 值 | 召回命中题数 |',
    '|---|---|---|---:|---:|---:|---:|---:|---:|---:|',
    ...items.map(item => timeline(item, latest)), '',
    '仅模型与参数、项目、题库和实测题目相同的轮次可比。双侧 McNemar 精确检验逐轮计算，重复测题不合并，未校正多次比较。',
    '仅评估受限 JS 表达式修复，不能推断真实仓库表现或模型本身变强。', '',
    '## 最近一轮', '',
    s.count ? '基线 → 试验，' + resources(latest) : '没有实测题目。', '',
    candidateEffect(run.controls), '',
    '| 题目 | 基线通过测试 | 试验通过测试 | 结果 | 召回条数 |',
    '|---|---:|---:|---|---:|',
    ...(run.evidence?.cases ?? []).map(trace),
  ]
}

// Only print aggregate counters, known task titles and public model identifiers.
export function renderReport({ runs = [], rows = [], candidates = [], mode, modelName, now = Date.now() }) {
  const model = typeof modelName === 'string' && publicName.test(modelName) && !containsSensitiveSecret(modelName)
    ? modelName : '所选模型'
  const state = mode === 'active' ? '已启用' : mode === 'shadow' ? '影子模式' : '已关闭'
  const eligible = candidates.filter(c => c.status === 'eligible').length
  return [
    '# 编码能力对照报告', '',
    model + ' · ' + state + ' · 可评估候选 ' + eligible + '/' + candidates.length + ' 条', '',
    ...comparisons(runs), '', ...history(rows, now), '',
    '缓存命中率按读取的缓存 token 占全部输入 token 的比例计算。缺少数据时记为 —。', '',
  ].join('\n')
}
