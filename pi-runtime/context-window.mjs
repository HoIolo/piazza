export const SYNC_CONTEXT_WINDOW_COMMAND = 'piazza-sync-context-window'

// Older Piazza builds also wrote the selected preset's 20% reserve globally.
// Bound that legacy value for smaller models, without editing user settings.
export function installContextPolicy(session, manager) {
  const reserve = manager.getCompactionReserveTokens.bind(manager)
  manager.getCompactionReserveTokens = model => {
    const value = reserve(model)
    if (!model?.contextWindow || ![40000, 100000, 200000].includes(value)) return value
    const settings = manager.getSettings()
    const key = model.provider + '/' + model.id
    if (settings.compaction?.modelOverrides?.[key]?.reserveTokens != null) return value
    const legacy = Object.values(settings.modelContextWindows ?? {}).includes(value * 5)
    return legacy ? Math.min(value, Math.round(model.contextWindow / 5)) : value
  }

  // Pi 1.12 checks "length" against the model maximum before its threshold
  // check, omitting the turn and retrying even for a smaller output cap.
  // Guard only a confirmed output stop with measured usage and room left.
  const check = session._checkCompaction
  if (typeof check !== 'function') return
  session._checkCompaction = async function (msg, ...args) {
    const model = this.model
    if (model && msg?.provider === model.provider && msg.model === model.id &&
        msg.stopReason === 'length' && msg.rawStopReason === 'incomplete.max_output_tokens' &&
        msg.usage?.output > 0 && msg.usage.totalTokens > msg.usage.output) {
      const threshold = model.contextWindow - manager.getCompactionReserveTokens(model)
      if (msg.usage.totalTokens < Math.min(threshold, model.contextWindow - 4096)) return false
    }
    // _prepareRun passes false before the prompt is persisted. Pi reports a
    // failed summary by event but otherwise proceeds with the oversized input.
    if (args[0] !== false || !this.subscribe) return check.call(this, msg, ...args)
    let error
    const unsubscribe = this.subscribe(event => {
      if (event.type === 'compaction_end' && event.errorMessage) error = event.errorMessage
    })
    try {
      const result = await check.call(this, msg, ...args)
      if (error) throw new Error(error)
      return result
    } finally {
      unsubscribe()
    }
  }
}

function readSavedContextWindow(settingsManager, model) {
  if (!model) return undefined
  const map = settingsManager.getSettings()?.modelContextWindows
  if (typeof map !== 'object' || map === null) return undefined
  const saved = map[`${model.provider}/${model.id}`]
  return typeof saved === 'number' && Number.isFinite(saved) && saved > 0 ? saved : undefined
}

/** Apply the per-model context window saved in settings.json to the live session model. */
export function applySavedContextWindow(session, settingsManager) {
  const model = session?.model
  const saved = readSavedContextWindow(settingsManager, model)
  if (!saved || model.contextWindow === saved) return
  session.agent.state.model = { ...model, contextWindow: saved }
}

/**
 * Keep the live Pi session's model contextWindow and compaction thresholds in sync with
 * Piazza's settings.json without restarting the worker process.
 */
export function createContextWindowExtension({ getSession, settingsManager }) {
  const sync = async () => {
    await settingsManager.reload()
    applySavedContextWindow(getSession(), settingsManager)
  }

  return function contextWindowExtension(pi) {
    pi.registerCommand(SYNC_CONTEXT_WINDOW_COMMAND, {
      description: 'Sync saved context window and compaction settings',
      handler: async () => {
        await sync()
      },
    })

    pi.on('model_select', () => {
      applySavedContextWindow(getSession(), settingsManager)
    })

    pi.on('input', async () => {
      try {
        await sync()
      } catch {
        // Disk reload errors should never block user prompt submission.
      }
      return { action: 'continue' }
    })
  }
}
