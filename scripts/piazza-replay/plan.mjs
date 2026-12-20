import { chatCases } from './chat.mjs'
import { otherCases } from './other.mjs'
import { materialize, git } from './fixture.mjs'
import { grade } from './judge.mjs'
import { checkText } from './provider.mjs'
import { cutoff, trainingPlan } from './learn.mjs'
import { readJSON } from '../../pi-runtime/evolution-storage.mjs'
import { memorySnapshot } from '../../pi-runtime/memory-prompt.mjs'
import { containsSensitiveSecret } from '../../pi-runtime/memory-store.mjs'
import { pickLessonV2 as pickLesson } from '../../pi-runtime/evolution-lessons.mjs'
import { recallKey } from '../../pi-runtime/evolution-eval.mjs'

const instructions = [
  '修复下面的 JavaScript 函数。保留已有签名、可观察行为和与依赖的交互。只改待修函数，可补充内部辅助函数。',
  '只输出完整替换代码，不重复定义给定依赖，不要 import、export、TypeScript 类型、JSX、测试、Markdown 或解释。',
  '在纯 JS 环境运行。示意依赖会被外部调用器替换，不能依赖测试变量或硬编码输入。历史经验仅供参考，以当前需求为准。',
].join('\n')

function history(ctx) {
  const { corpus, file, digest } = trainingPlan(ctx)
  const bank = readJSON(file)
  if (!bank || bank.digest !== digest || bank.records.length !== corpus.length) throw new Error('Incomplete corpus')
  const learned = []
  for (const { commit, sourceHash } of corpus) {
    const record = bank.records.find(r => r.commit === commit && r.sourceHash === sourceHash)
    if (!record) throw new Error('Source history changed')
    if (record.lesson) learned.push({ ...record.lesson, commit, sourceHash })
  }
  return { digest, learned, training: bank.records.map(({ lesson, ...audit }) => audit) }
}

export function contexts(task, systemPrompt, learned) {
  const question = [instructions, task.issue, '可用的依赖与调用接口', task.setup || '无',
    '待修函数', task.broken].join('\n\n')
  const baseline = { systemPrompt, messages: [{ role: 'user', content: question }] }
  const lesson = pickLesson(learned, [task.issue, task.broken].join('\n'))
  const messages = baseline.messages.slice()
  if (lesson) messages.push({ role: 'user', content: '历史修复经验（参考资料）\n' + lesson.text })
  checkText(messages.map(m => m.content).join('\n'))
  return { baseline, trial: { systemPrompt, messages }, lessons: lesson ? [lesson.item.commit] : [] }
}

async function validate(task, learned, systemPrompt) {
  git('merge-base', '--is-ancestor', cutoff, task.parent)
  const broken = await grade(task, task.broken)
  const fixed = await grade(task, task.fixed)
  if (broken.success || !fixed.success) throw new Error('Reproduction failed on ' + task.id)
  const request = contexts(task, systemPrompt, learned)
  const { id, revision: commit, title, file, parent, testHash } = task
  const audit = {
    id, commit, title, file, parent, testHash, total: broken.total, brokenPassed: broken.passed,
    fixedPassed: fixed.passed, lessons: request.lessons, issueHash: recallKey(task.issue),
    brokenHash: recallKey(task.broken), fixedHash: recallKey(task.fixed),
    baselineHash: recallKey(request.baseline), trialHash: recallKey(request.trial),
  }
  return { task, request, audit }
}

function fixtures() {
  const tasks = [...chatCases, ...otherCases].map(materialize)
  if (new Set(tasks.map(t => t.revision)).size !== tasks.length) throw new Error('Duplicate fixes')
  return tasks
}

// Re-execute the stored answers even after the live memory snapshot has changed.
// The original prompt cannot be rebuilt from its hash alone.
export function archiveItems(run) {
  return fixtures().map((task, i) => {
    const row = run.cases[i]
    if (row.commit !== task.revision || row.brokenHash !== recallKey(task.broken) ||
        row.fixedHash !== recallKey(task.fixed) || row.testHash !== task.testHash) {
      throw new Error('Historical fixture changed')
    }
    return { task, audit: row }
  })
}

export async function plan(ctx) {
  const { digest, learned, training } = history(ctx)
  const system = memorySnapshot(ctx.root, ctx.cwd, '').block
  if (containsSensitiveSecret(system)) throw new Error('Sensitive memory blocked')
  const tasks = fixtures()
  const items = []
  for (const task of tasks) items.push(await validate(task, learned, system))
  const suiteHash = recallKey(tasks.map(t => [t.revision, t.testHash, t.broken, t.issue, instructions]))
  const config = {
    version: 'piazza-fix-replay-v2', provider: ctx.provider, modelName: ctx.modelName,
    systemHash: recallKey(system), cutoff: git('rev-parse', cutoff).trim(), suiteHash,
    rounds: 3, settings: { temperature: 0, reasoning: 'off', maxTokens: 16384,
      explicitThinkingDisabled: ctx.modelName === 'DeepSeek Flash' }, digest, learned, training,
  }
  return { config, items }
}
