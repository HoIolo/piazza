import { useEffect, useState } from 'react'
import { onAgentLiveReply, readAgentLiveReplies } from '@/shared/api/superAgent'
import type { AgentLiveReply } from '@/shared/api/superAgent'

function merge(replies: Map<string, string>, frame: AgentLiveReply): Map<string, string> {
  const key =
    frame.kind === 'reply' ? replyKey(frame.turnId) : deliveryKey(frame.runId, frame.revision)
  if ((replies.get(key)?.length ?? 0) >= frame.text.length) return replies

  const next = new Map(replies)
  next.delete(key)
  next.set(key, frame.text)
  // Keep the most recent drafts until the persisted turn replaces them.
  const oldest = next.keys().next().value
  if (next.size > 16 && oldest !== undefined) next.delete(oldest)
  return next
}

export const replyKey = (id: number) => `reply:${id}`
export const deliveryKey = (id: number, revision: number) => `delivery:${id}:${revision}`

export function useAgentLiveReplies(chatId: string) {
  const [replies, setReplies] = useState(() => new Map<string, string>())
  useEffect(() => {
    let active = true
    const accept = (frame: AgentLiveReply) => {
      if (active && frame.chatId === chatId) setReplies((current) => merge(current, frame))
    }
    const listener = onAgentLiveReply(accept)
    void listener
      .then(() => (active ? readAgentLiveReplies(chatId) : []))
      .then((frames) => frames.forEach(accept))
      .catch(() => undefined)
    return () => {
      active = false
      void listener.then(
        (stop) => stop(),
        () => undefined,
      )
    }
  }, [chatId])
  return replies
}
