import { useEffect, useState } from 'react'
import { hasActiveOrchestrationTasks, onOrchestrationChanged } from '@/shared/api/orchestration'

export function useAgentActivity() {
  const [active, setActive] = useState(false)
  useEffect(() => {
    let request = 0
    let alive = true
    async function refresh() {
      if (!alive) return
      const version = ++request
      const result = await hasActiveOrchestrationTasks().catch(() => null)
      if (alive && version === request && result !== null) setActive(result)
    }

    const listener = onOrchestrationChanged(() => void refresh())
    void listener.then(refresh, refresh)
    return () => {
      alive = false
      void listener.then(
        (stop) => stop(),
        () => undefined,
      )
    }
  }, [])
  return active
}
