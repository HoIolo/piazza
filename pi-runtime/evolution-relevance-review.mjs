import { applicabilityText } from './evolution-relevance.mjs'

// Cross-condition hints need a specific symptom bound to its object in the
// same clause, plus an observable mechanism in the original explanation.
// No standalone labels like "failure", "duplicate" or "slow" qualify.
const signatures = [
  ['echo', 'duplicate', /双气泡|(?:两个|多出|重复|两条).{0,4}气泡|气泡.{0,4}重复/, /回显|本地占位|乐观消息/],
  ['events', 'outOfOrder', /(?:回调|事件|通知).{0,5}(?:乱序|顺序颠倒|顺序错乱)/, /异步|回调|时序|先后/],
  ['message', 'split', /(?:引导|插话|追问).{0,18}(?:新一轮|两轮|两次独立|单独切成)/, /分组|切轮|归属|引导/],
  ['duration', 'zero', /(?:耗时|计时|用时|时长).{0,8}(?<![.\d])0\s*秒/, /开始时间|时间戳|结束时间/],
]
const blocked = /连发|连按|快速|连续|多次|批量|多个|并发|双击|空目录|工作目录|cwd|最早|首个|单条|仅一条/

function clause(text, pattern) {
  return text.split(/[，。；！？,;!?\n]/).map(x => x.trim()).find(x => pattern.test(x) && x.length <= 64)
}

export function reviewFor(query) {
  const request = applicabilityText(query)
  if (blocked.test(request)) return null
  const matching = signatures.filter(([, , re]) => clause(request, re))
  if (matching.length !== 1) return null
  const [subject, symptom, re, clue] = matching[0]
  return item => {
    if (blocked.test(item.problem) || /最早|首个|单条|仅一条|空目录|工作目录|cwd/.test(item.fix)) return null
    const problem = clause(item.problem, re)
    const cause = clause(item.cause, clue)
    if (!problem || !cause) return null
    const reasons = { subjects: [subject], symptoms: [symptom], conditions: [] }
    const text = '历史现象：' + problem + '\n当时的原因：' + cause + '\n当前触发条件可能不同，仅供排查。'
    return { reasons, text, kind: 'review', score: 7 }
  }
}
