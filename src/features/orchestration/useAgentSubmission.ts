import { useRef, useState } from 'react'
import { sendAgentMessage } from '@/shared/api/superAgent'
import { errorMessage } from '@/shared/utils/error'
import { useChatStore } from '@/store/chat'
import { isPlaceholderModel } from '@/store/chat/modelFallback'
import { useAgentDraftStore } from './agentDraft.store'

function selectedModel() {
  const { session, lastModel } = useChatStore.getState()
  const model = session?.model ?? lastModel
  if (!model || isPlaceholderModel(model)) return null
  return { provider: model.provider, id: model.id }
}

function clearSentDraft(chatId: string, sentDraft: string) {
  const { drafts, update } = useAgentDraftStore.getState()
  if (drafts[chatId]?.text === sentDraft) update(chatId, { text: '' })
}

export function useAgentSubmission(
  chatId: string,
  workspace: string | null,
  reload: () => Promise<void>,
) {
  const draft = useAgentDraftStore((s) => s.drafts[chatId]?.text ?? '')
  const updateDraft = useAgentDraftStore((s) => s.update)
  const [confirmed, setConfirmed] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [sending, setSending] = useState(false)
  const submitting = useRef(false)
  const previous = useRef<{ text: string; target?: number; id: string }>(null)
  const setDraft = (text: string) => updateDraft(chatId, { text, workspace })

  async function submit(targetTaskId?: number) {
    const text = draft.trim()
    const model = selectedModel()
    if (!workspace || !text || !model || submitting.current) return false

    if (previous.current?.text !== text || previous.current.target !== targetTaskId) {
      previous.current = { text, target: targetTaskId, id: crypto.randomUUID() }
    }
    const requestId = previous.current.id
    submitting.current = true
    setSending(true)
    setError(null)
    try {
      await sendAgentMessage({ chatId, requestId, workspace, text, model, targetTaskId })
      setConfirmed(true)
      previous.current = null
      clearSentDraft(chatId, draft)
      await reload()
      return true
    } catch (error) {
      setError(errorMessage(error))
      await reload()
      return false
    } finally {
      submitting.current = false
      setSending(false)
    }
  }

  return { draft, setDraft, submit, error, sending, confirmed }
}
