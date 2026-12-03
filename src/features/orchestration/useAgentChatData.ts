import { useCallback, useEffect, useRef, useState } from 'react'
import { listAgentChats, onAgentChatChanged, readAgentTurns } from '@/shared/api/superAgent'
import { errorMessage } from '@/shared/utils/error'

function useChatData<T>(read: () => Promise<T[]>, chatId?: string) {
  const [data, setData] = useState<T[]>([])
  const [error, setError] = useState<string | null>(null)
  const [loading, setLoading] = useState(true)
  const sequence = useRef({ latest: 0 })
  const reload = useCallback(async () => {
    const clock = sequence.current
    const request = ++clock.latest
    try {
      const result = await read()
      if (request !== clock.latest) return
      setData(result)
      setError(null)
    } catch (error) {
      if (request === clock.latest) setError(errorMessage(error))
    } finally {
      if (request === clock.latest) setLoading(false)
    }
  }, [read])

  useEffect(() => {
    const clock = sequence.current
    let active = true
    const subscribed = onAgentChatChanged((id) => {
      if (active && (!chatId || id === chatId)) void reload()
    })
    void subscribed.then(
      () => {
        if (active) void reload()
      },
      (error: unknown) => {
        if (!active) return
        setError(errorMessage(error))
        void reload()
      },
    )
    return () => {
      active = false
      clock.latest++
      void subscribed.then(
        (stop) => stop(),
        () => undefined,
      )
    }
  }, [chatId, reload])

  return { data, loading, error, reload }
}

export const useAgentChats = () => useChatData(listAgentChats)

export function useAgentTurns(chatId: string) {
  const read = useCallback(() => readAgentTurns(chatId), [chatId])
  return useChatData(read, chatId)
}
