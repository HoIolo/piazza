import { createInterface } from 'node:readline'

const writeOut = process.stdout.write.bind(process.stdout)
process.stdout.write = process.stderr.write.bind(process.stderr)

function respond(payload) {
  return new Promise((resolve, reject) => {
    writeOut(JSON.stringify(payload) + '\n', (error) => {
      if (error) reject(error)
      else resolve()
    })
  })
}

async function readRequest() {
  const rl = createInterface({ input: process.stdin, crlfDelay: Infinity })
  return new Promise((resolve, reject) => {
    rl.once('line', (line) => {
      rl.close()
      try {
        resolve(JSON.parse(line))
      } catch (error) {
        reject(error)
      }
    })
    rl.once('close', () => reject(new Error('未收到事件源请求')))
  })
}

function githubHeaders(token) {
  const headers = {
    Accept: 'application/vnd.github+json',
    'User-Agent': 'Piazza-Super-Agent/0.2',
  }
  if (token && token.trim()) {
    headers.Authorization = `Bearer ${token.trim()}`
  }
  return headers
}

async function pollGithub({ repo, token, cursor }) {
  const cleanRepo = String(repo ?? '').trim()
  if (!/^[\w.-]+\/[\w.-]+$/.test(cleanRepo)) {
    throw new Error('GitHub 仓库格式必须为 owner/repo')
  }
  const since = cursor ? `&since=${encodeURIComponent(cursor)}` : ''
  const headers = githubHeaders(token)
  const signal = AbortSignal.timeout(20_000)

  const [issuesRes, commentsRes] = await Promise.all([
    fetch(`https://api.github.com/repos/${cleanRepo}/issues?state=open&sort=updated&direction=desc&per_page=10${since}`, {
      headers,
      signal,
    }),
    fetch(`https://api.github.com/repos/${cleanRepo}/issues/comments?sort=updated&direction=desc&per_page=15${since}`, {
      headers,
      signal,
    }),
  ])

  if (!issuesRes.ok) {
    throw new Error(`GitHub Issues API 返回 ${issuesRes.status}`)
  }
  const issues = await issuesRes.json()
  const comments = commentsRes.ok ? await commentsRes.json() : []
  const nowIso = new Date().toISOString()

  // First poll establishes cursor without storming old issues.
  if (!cursor) {
    return { cursor: nowIso, triggers: [] }
  }

  const triggers = []
  for (const issue of Array.isArray(issues) ? issues : []) {
    if (!issue?.number || !issue?.user?.login) continue
    if (issue.updated_at && issue.updated_at <= cursor) continue
    triggers.push({
      externalId: `issue:${issue.id}:${issue.updated_at}`,
      threadKey: `github:${cleanRepo}#${issue.number}`,
      author: issue.user.login,
      title: `#${issue.number} ${String(issue.title ?? '').slice(0, 80)}`,
      body: String(issue.body ?? issue.title ?? '').slice(0, 3200),
      editRequested: /\b(fix|implement|patch|pr)\b|修复|修改|实现/i.test(`${issue.title}\n${issue.body ?? ''}`),
    })
  }
  for (const comment of Array.isArray(comments) ? comments : []) {
    const numMatch = String(comment?.issue_url ?? '').match(/\/issues\/(\d+)$/)
    if (!numMatch || !comment?.user?.login) continue
    if (comment.updated_at && comment.updated_at <= cursor) continue
    const num = numMatch[1]
    triggers.push({
      externalId: `comment:${comment.id}`,
      threadKey: `github:${cleanRepo}#${num}`,
      author: comment.user.login,
      title: `#${num} 评论跟进`,
      body: String(comment.body ?? '').slice(0, 3200),
      editRequested: false,
    })
  }
  return { cursor: nowIso, triggers }
}

async function replyGithub({ repo, token, threadId, body }) {
  const cleanRepo = String(repo ?? '').trim()
  const numMatch = String(threadId ?? '').match(/#(\d+)$/)
  if (!cleanRepo || !numMatch || !token?.trim()) {
    return { skipped: true }
  }
  const res = await fetch(
    `https://api.github.com/repos/${cleanRepo}/issues/${numMatch[1]}/comments`,
    {
      method: 'POST',
      headers: { ...githubHeaders(token), 'Content-Type': 'application/json' },
      body: JSON.stringify({ body: String(body ?? '').slice(0, 4000) }),
      signal: AbortSignal.timeout(20_000),
    },
  )
  if (!res.ok) {
    throw new Error(`回帖 GitHub 失败 (${res.status})`)
  }
  return { ok: true }
}

try {
  const req = await readRequest()
  if (req.kind === 'pollGithub') {
    await respond(await pollGithub(req))
  } else if (req.kind === 'replyGithub') {
    await respond(await replyGithub(req))
  } else {
    await respond({ error: `未知事件源指令：${req.kind}` })
  }
  process.exit(0)
} catch (error) {
  await respond({ error: error instanceof Error ? error.message : String(error) })
  process.exit(0)
}
