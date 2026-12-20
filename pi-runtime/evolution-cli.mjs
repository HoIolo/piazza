import { homedir } from 'node:os'
import { readdirSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { parseArgs } from 'node:util'
import { resolveMemoryRoot } from './memory-store.mjs'
import { memorySnapshot } from './memory-prompt.mjs'
import { summarizeCandidates } from './evolution-candidates.mjs'
import { modelKey } from './evolution-policy.mjs'
import { changeMode, runsFor, stateFile, loadRun } from './evolution-approval.mjs'
import { projectDir, readJSON, recentRows } from './evolution-storage.mjs'
import { verifyRun } from './evolution-verify.mjs'
import { report, timeline } from './evolution-replay-report.mjs'
import { repoReport } from './evolution-repo-report.mjs'
import { freshReport } from './evolution-fresh-report.mjs'
import { globalOptIn } from './evolution-optin.mjs'
import { recentWorkflows } from './evolution-workflow.mjs'
import { history, renderReport } from './evolution-report.mjs'
import { recentLessons } from './evolution-lessons.mjs'
import { recallKey } from './evolution-eval.mjs'

const string = { type: 'string' }
const { values, positionals: [action] } = parseArgs({
  allowPositionals: true, options: { cwd: string, provider: string, model: string, id: string },
})
const cwd = resolve(values.cwd || '.')
const agentDir = join(process.env.PIAZZA_DATA_DIR || join(homedir(), '.piazza'), 'agent')
const root = resolveMemoryRoot(agentDir)
const dir = projectDir(root, cwd)
const modelName = values.model
const provider = values.provider
const model = modelKey(provider, modelName)

function replays(subdir = 'replay') {
  const path = join(dir, subdir)
  let names
  try { names = readdirSync(path) } catch { return [] }
  const records = []
  for (const name of names.filter(n => /^[a-f0-9]{64}\.json$/.test(n))) {
    const run = readJSON(join(path, name))
    if (!sameModel(run, subdir)) continue
    const { id, ...record } = run
    if (id + '.json' !== name || recallKey(record) !== id) throw new Error('Evidence mismatch')
    records.push(run)
  }
  return records.sort((a, b) => a.at - b.at)
}

function sameModel(run, subdir) {
  if (subdir === 'replay') return run?.modelName === modelName && run.provider === provider
  return run?.design?.model === model
}

function showWorkflows() {
  const workflows = replays('workflow-replay')
  const research = workflows.findLast(x => !x.design.strategy)
  if (research) {
    console.log(freshReport(research))
    for (const strategy of ['focused', 'balanced']) {
      const extra = workflows.findLast(x => x.design.base === research.id && x.design.strategy === strategy)
      if (extra) console.log(freshReport(extra))
    }
  }
  return research
}

function showExperiments() {
  const research = showWorkflows()
  const latest = replays('repo-replay').at(-1)
  if (latest) {
    console.log(repoReport(latest))
    const reviews = replays(join('repo-replay', 'review'))
    const review = reviews.findLast(x => x.base === latest.id)
    if (review) console.log(repoReport(review))
  }
  const records = replays()
  const run = records.at(-1)
  if (run) console.log(report(run))
  if (!run && !latest && !research) console.log('尚无完成的历史修复对照。')
  if (records.length > 1) console.log(timeline(records))
}

async function verifyLegacy() {
  const run = loadRun(dir, values.id)
  if (!await verifyRun(run, memorySnapshot(root, cwd, ''), model)) throw new Error('Evidence mismatch')
  console.log(JSON.stringify({ id: run.id, consistent: true, pass: run.decision.pass, reasons: run.decision.reasons }))
}

function show() {
  const now = Date.now()
  const rows = recentRows(dir, now).filter(r => r.model === model)
  const candidates = summarizeCandidates(rows, now)
  const pref = process.env.PIAZZA_EVOLUTION_MODE
  const mode = globalOptIn(agentDir) && (pref || readJSON(stateFile(dir))?.mode) !== 'off' ? 'shadow' : 'off'
  if (action === 'legacy-report') {
    console.log(renderReport({ runs: runsFor(dir, model), rows, candidates, mode, modelName, now }))
    return
  }
  showExperiments()
  const hits = rows.filter(r => r.experience)
  const local = hits.filter(r => r.experienceOrigin === 'local').length
  const git = hits.filter(r => r.experienceOrigin === 'git').length
  const state = mode === 'off' ? '已关闭' : '影子模式'
  const strict = hits.filter(r => r.experienceKind === 'strict').length
  const review = hits.filter(r => r.experienceKind === 'review').length
  console.log(history(rows, now).join('\n'))
  console.log('\n' + state + ' · 本地修复经验 ' + recentLessons(rows, now).length +
    ' 条 · 预估命中 ' + hits.length + ' 轮（跨会话 ' + local + '，Git ' + git +
    '，来源未记录 ' + (hits.length - local - git) + '） · 流程候选 ' + candidates.length + ' 条')
  console.log('新规则预估匹配完整经验 ' + strict + ' 轮，排查线索 ' + review + ' 轮。')
  console.log('定位、修改与验证经验 ' + recentWorkflows(rows, now).length +
    ' 条，跨会话预估命中 ' + rows.filter(r => r.workflowHit).length + ' 轮。')
}

async function main() {
  if (['off', 'shadow', 'rollback'].includes(action)) {
    changeMode(dir, action === 'off' ? 'off' : 'shadow', action)
    const restored = globalOptIn(agentDir) ? '已切回影子模式' : '项目允许影子记录，全局开关或内置记忆尚未开启'
    console.log(action === 'off' ? '已关闭记录' : restored)
    return
  }
  if (['bench', 'enable'].includes(action)) {
    console.error('旧版对照停用。历史回放请使用 scripts/piazza-replay/index.mjs，当前仅支持影子模式。')
    process.exitCode = 1
    return
  }
  if (!modelName || !provider) throw new Error('USAGE')
  if (action === 'verify') return verifyLegacy()
  if (['report', 'legacy-report'].includes(action)) return show()
  throw new Error('USAGE')
}

main().catch(err => {
  console.error(err.message === 'USAGE' ? 'report | legacy-report | verify --id <hash> --provider <id> --model <id> | shadow | rollback | off'
    : '无法核对本地证据。请检查记忆快照、模型和记录是否一致。')
  process.exitCode = 1
})
