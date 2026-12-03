import { useRef, useState } from 'react'
import type { OrchestrationRun } from '@/shared/api/orchestration'
import { errorMessage } from '@/shared/utils/error'

export function useRunActions(accept: (run: OrchestrationRun) => void) {
  const mutating = useRef(false)
  const [pending, setPending] = useState(false)
  const [error, setError] = useState<string | null>(null)

  async function execute(operation: () => Promise<OrchestrationRun>) {
    if (mutating.current) return false
    mutating.current = true
    setPending(true)
    setError(null)
    try {
      accept(await operation())
      return true
    } catch (error) {
      setError(errorMessage(error))
      return false
    } finally {
      mutating.current = false
      setPending(false)
    }
  }
  return { pending, error, execute }
}
