import { useCallback, useEffect, useState } from 'react'
import {
  listOrchestrations,
  onOrchestrationChanged,
  readOrchestration,
} from '@/shared/api/orchestration'
import type { OrchestrationOrigin, OrchestrationRun } from '@/shared/api/orchestration'
import { errorMessage } from '@/shared/utils/error'

function merge(runs: OrchestrationRun[], incoming: OrchestrationRun): OrchestrationRun[] {
  const current = runs.find((run) => run.id === incoming.id)
  if (current && current.revision >= incoming.revision) return runs
  return [...runs.filter((run) => run.id !== incoming.id), incoming].sort((a, b) => b.id - a.id)
}

function subscribe(
  origin: OrchestrationOrigin | undefined,
  accept: (run: OrchestrationRun) => void,
  fail: (error: unknown) => void,
  loaded: () => void,
) {
  let alive = true
  const known = new Set<number>()
  const refreshIds = () => listOrchestrations(origin)
  const read = async (id: number) => {
    const run = await readOrchestration(id)
    if (alive) accept(run)
  }

  async function update(id: number) {
    if (!known.has(id)) {
      const ids = await refreshIds()
      ids.forEach((id) => known.add(id))
    }
    if (alive && known.has(id)) await read(id)
  }

  async function load() {
    if (!alive) return
    const ids = await refreshIds()
    ids.forEach((id) => known.add(id))
    await Promise.all(ids.map(read))
    if (alive) loaded()
  }

  const onError = (error: unknown) => {
    if (alive) fail(error)
  }
  const listener = onOrchestrationChanged((id) => void update(id).catch(onError))
  void listener.catch(onError).then(load).catch(onError)
  return () => {
    alive = false
    void listener.then(
      (unlisten) => unlisten(),
      () => undefined,
    )
  }
}

type RunScope = OrchestrationOrigin['kind'] | 'all'

function scope(kind: RunScope, id: string): OrchestrationOrigin | undefined {
  if (kind === 'all') return undefined
  return kind === 'workspace' ? { kind, path: id } : { kind, sessionId: id }
}

export function useRuns(id: string, kind: RunScope = 'workspace') {
  const [runs, setRuns] = useState<OrchestrationRun[]>([])
  const [error, setError] = useState<string | null>(null)
  const [loading, setLoading] = useState(true)
  const [refreshCount, setRefreshCount] = useState(0)
  const accept = useCallback((run: OrchestrationRun) => setRuns((runs) => merge(runs, run)), [])

  useEffect(
    () =>
      subscribe(
        scope(kind, id),
        accept,
        (error) => {
          setError(errorMessage(error))
          setLoading(false)
        },
        () => setLoading(false),
      ),
    [id, kind, accept, refreshCount],
  )

  function reload() {
    setError(null)
    setLoading(true)
    setRefreshCount((count) => count + 1)
  }

  return { runs, error, loading, accept, reload }
}
