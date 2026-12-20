const updates = [
  '长任务有实质进展、遇到阻塞或需要换方案时，在继续操作前用一两句中文告诉用户已确认的结果和下一步。',
  '合并相关工具操作的汇报，避免逐条播报、重复状态、揣测或泄露内部推理和敏感信息。',
  '简单任务直接作答，最终答复独立总结结果。优先遵循用户的语言、静默或输出格式要求。',
].join('\n')

function progressInstructions(model) {
  if (['openai-responses', 'openai-codex-responses'].includes(model?.api)) {
    return `${updates}\n阶段汇报使用 commentary，任务完成后使用 final_answer。不要在正文中打印阶段标签。`
  }
  if (/deepseek/i.test(`${model?.provider} ${model?.id}`)) {
    return `${updates}\n阶段汇报写在与下一次工具调用同一条助手消息的可见正文中。不要只写进思考区，也不要为了汇报中断工具执行。`
  }
  return updates
}

export function resumeExtension(pi) {
  pi.on('before_agent_start', (event, ctx) => {
    if (event.messageType !== 'user' && event.message?.customType !== 'piazza-resume') return
    return { systemPrompt: `${event.systemPrompt}\n\n${progressInstructions(ctx.model)}` }
  })

  pi.registerCommand('piazza-resume-session', {
    handler: async (_args, ctx) => {
      if (!ctx.isIdle()) return
      pi.sendMessage({
        customType: 'piazza-resume',
        content: 'Resume the interrupted task from the existing conversation and tool results. Continue the remaining work without repeating completed work.',
        display: false,
      }, { triggerTurn: true })
    },
  })
}
