// Stable across tool turns and resumes (KV-cache friendly, Codex-aligned summary format).
const summaryPolicy = [
  '最终回复格式约定：',
  '- 引用工作区文件时使用标准 Markdown 链接（如 `[文件名](相对路径#L行号)`），避免只写纯文本路径，方便点击直接定位。',
  '- 当本轮产出、保存或验证了需要用户直接查看的最终图片或截图时，在最终总结正文里直接用标准 Markdown 图片语法（`![简短说明](图片路径)`）内联展示；中间调试过程查看的图留在工具记录里即可，不要全部堆进总结。',
].join('\n')

export function summaryPolicyExtension(pi) {
  pi.on('before_agent_start', event => {
    if (event.messageType !== 'user' && event.message?.customType !== 'piazza-resume') return
    if (typeof event.systemPrompt !== 'string' || event.systemPrompt.includes(summaryPolicy)) return
    return { systemPrompt: `${event.systemPrompt}\n\n${summaryPolicy}` }
  })
}
