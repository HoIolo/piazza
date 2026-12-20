// Only these labels and tags can appear in a generated memory. No prompt fragments,
// filenames, shell arguments, model replies, tool output, session or model IDs.
const domains = new Map([
  ['typography', ['字体渲染', '字体 字重 字形 字号 排版 font fonts typography DirectWrite', /字体|字形|字重|字号|笔画发虚|\b(?:directwrite|typography|fonts?|typeface)\b/i]],
  ['desktop', ['桌面操作', '桌面操作 鼠标 自动化 computer-use cua', /桌面操作|桌面自动化|操作电脑|控制鼠标|\b(?:computer[-_ ]?use|cua|run_steps|run_script)\b/i]],
  ['sqlite', ['SQLite', 'sqlite sqlite3 分页游标', /\bsqlite3?\b|分页游标/i]],
  ['rust', ['Rust', 'Rust cargo rustc clippy', /\b(?:rust|rustc|rustfmt|cargo|clippy)\b|\.rs\b/i]],
  ['typescript', ['TypeScript', 'TypeScript ts tsx tsc', /\b(?:typescript|tsc|tsx?)\b/i]],
  ['python', ['Python', 'python python3 pytest', /\b(?:python3?|pytest|pip)\b|\.py\b/i]],
  ['go', ['Go', 'go golang', /\bgolang\b|\bgo (?:mod|build|test|语言)|\.go\b|Go语言/i]],
  ['dotnet', ['.NET', 'dotnet .NET C#', /\bdotnet\b|\.net\b|\.cs\b|\bc#/i]],
  ['javascript', ['JavaScript', 'JavaScript node nodejs js mjs', /\b(?:javascript|nodejs|node\.js|[cm]?jsx?)\b/i]],
  ['git', ['Git', 'git git提交 分支 合并冲突', /\bgit\b|合并冲突|提交分支/i]],
  ['ui', ['界面交互', '界面 侧栏 侧边 拖动 拖拽 动效 UI', /界面|侧栏|侧边栏|拖动排序|拖拽排序|动效|\bui\b/i]],
])

export function classifyTask(prompt) {
  if (typeof prompt !== 'string') return 'general'
  const text = prompt.slice(0, 2048).normalize('NFKC')
  for (const [key, [, , pattern]] of domains) if (pattern.test(text)) return key
  return 'general'
}

const DAY = 86_400_000
const actions = new Map([
  ...['npm', 'pnpm', 'yarn', 'bun', 'cargo'].map(name => [name, ['test', 'build', 'typecheck', 'lint']]),
  ['node', ['test']], ['python', ['test']], ['python3', ['test']], ['pytest', ['test']],
  ['dotnet', ['test', 'build']], ['go', ['test', 'build']],
])
const labels = { test: '测试', build: '构建', typecheck: '类型检查', lint: '静态检查' }

function validCheck(e) {
  return ['bash', 'powershell'].includes(e?.tool) && ['passed', 'failed'].includes(e.status)
    && actions.get(e.runner)?.includes(e.kind)
}

function key(e) {
  return e.runner + '-' + e.kind
}

// Even if the outcome says "verified", a different passing command does not
// supersede a failed check. Pi also checks exact command equality in memory.
function resolved(checks) {
  const open = new Set()
  for (const e of checks) {
    if (e.status === 'failed') open.add(key(e))
    else open.delete(key(e))
  }
  return open.size === 0
}

function step(e) {
  return e.runner + ' ' + labels[e.kind]
}

function describe(domain, checks) {
  const [label, tags] = domains.get(domain)
  const last = checks.at(-1)
  const prior = checks.slice(0, -1)
  const retry = prior.some(e => e.status === 'failed' && key(e) === key(last))
  const first = prior.findLast(e => e.status === 'passed' && key(e) !== key(last))
  const pattern = retry ? 'recheck' : first ? 'after-' + key(first) : 'single'
  const sequence = first && !retry ? '先做' + step(first) + '，再做' + step(last) : '执行' + step(last)
  return {
    id: 'evo-' + domain + '-' + key(last) + '-' + pattern,
    scope: 'project', domain, category: retry ? 'gotcha' : 'workflow',
    title: label + (retry ? '复查' : '验证') + ' · ' + step(last),
    content: retry
      ? '曾在检查失败后重跑同项并通过。以复查结果为准。'
      : '本项目曾' + sequence + '并通过。仍需独立确认任务目标。',
    tags: tags.split(' '),
  }
}

function validRow(row, now) {
  if (!row || typeof row.id !== 'string' || !row.id) return false
  const { at, session, mode } = row
  return Number.isSafeInteger(at) && at >= 0 && at <= now && now - at <= 30 * DAY &&
    ['shadow', 'active'].includes(mode) && typeof session === 'string' && !!session
}

function validEvidence(evidence) {
  return Array.isArray(evidence) && evidence.length > 0 && evidence.length <= 16 &&
    !evidence.includes(undefined) && evidence.every(validCheck)
}

function unassisted(mode, hits) {
  return mode === 'shadow' || (Array.isArray(hits) && !hits.length)
}

function collect(rows, now) {
  const seen = new Set(), recent = new Map(), groups = new Map(), failures = new Map()
  function reject(domain, e, at) {
    const id = domain + '-' + key(e)
    const failure = failures.get(id) ?? { count: 0, last: 0 }
    failure.count++
    failure.last = Math.max(at, failure.last)
    failures.set(id, failure)
  }
  function observe({ at, session, domain, evidence, mode, hits, outcome, parallelChecks }) {
    if (!domains.has(domain) || !validEvidence(evidence)) return
    if (outcome === 'failed') {
      const failed = evidence.findLast(e => e.status === 'failed')
      if (failed) reject(domain, failed, at)
      return
    }
    if (outcome !== 'verified' || !resolved(evidence)) return
    const check = evidence.at(-1)
    const observation = { at, session, domain, check }
    recent.set(session, observation)
    // A recommendation cannot manufacture support just by being shown.
    if (!unassisted(mode, hits)) return
    const candidate = describe(domain, parallelChecks ? [check] : evidence)
    const group = groups.get(candidate.id) ?? { candidate, samples: [], family: domain + '-' + key(check) }
    group.samples.push(observation)
    groups.set(candidate.id, group)
  }
  for (const row of rows) {
    if (!validRow(row, now) || seen.has(row.id)) continue
    seen.add(row.id)
    const { at, session } = row
    // A correction describes the preceding task in this session, not its own result.
    const previous = recent.get(session)
    if (row.correction === true && previous && at - previous.at <= DAY) {
      previous.corrected = true
      reject(previous.domain, previous.check, at)
    }
    recent.delete(session)
    observe(row)
  }
  return { groups, failures }
}

function qualifies(good, sessions, failures, failure) {
  return good.length >= 3 && sessions >= 2 && failures * 4 <= good.length &&
    (!failure || failure.last < good.at(-2).at)
}

function summarize(group, failure, now) {
  const good = group.samples.filter(row => !row.corrected)
  const support = good.length
  const sessions = new Set(good.map(row => row.session)).size
  const latest = good.at(-1)?.at ?? group.samples.at(-1).at
  const failures = failure?.count ?? 0
  let status = 'pending'
  if (!support || now - latest > 14 * DAY || (failures >= 2 && failures * 2 >= support)) {
    status = 'archived'
  } else if (qualifies(good, sessions, failures, failure)) {
    status = 'eligible'
  }
  return { ...group.candidate, updatedAt: new Date(latest).toISOString(), status, support, failures, sessions }
}

/** Input is one project's rows, oldest first. Eligibility permits offline testing only. */
export function summarizeCandidates(rows, now = Date.now()) {
  if (!Array.isArray(rows) || !Number.isSafeInteger(now) || now < 0 || now > 8.64e15) return []
  const { groups, failures } = collect(rows, now)
  const priority = { eligible: 0, pending: 1, archived: 2 }
  return Array.from(groups.values(), group => summarize(group, failures.get(group.family), now))
    .sort((a, b) => priority[a.status] - priority[b.status] || b.support - a.support ||
      b.updatedAt.localeCompare(a.updatedAt) || a.id.localeCompare(b.id))
    .slice(0, 24)
}
