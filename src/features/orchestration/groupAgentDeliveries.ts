import type { AgentSuggestion, AgentTurn } from '@/shared/api/superAgent'
import type { OrchestrationRun } from '@/shared/api/orchestration'
import { deliveryKey } from './useAgentLiveReplies'

export interface Delivery {
  id: number
  run?: OrchestrationRun
  reply: string
  suggestions: AgentSuggestion[]
  streaming: boolean
}

function findDelivery(
  turn: AgentTurn,
  run: OrchestrationRun | undefined,
  live: ReadonlyMap<string, string>,
): Delivery | undefined {
  if (turn.delivery) return { id: turn.id, run, ...turn.delivery, streaming: false }
  const reply = run && live.get(deliveryKey(run.id, run.revision))
  return reply ? { id: turn.id, run, reply, suggestions: [], streaming: true } : undefined
}

export function groupDeliveries(
  turns: AgentTurn[],
  runs: Map<number, OrchestrationRun>,
  live: ReadonlyMap<string, string>,
) {
  const deliveries = new Map<number, Delivery[]>()
  const last = turns.at(-1)?.id
  for (const turn of turns) {
    const delivery = findDelivery(turn, runs.get(turn.runId ?? -1), live)
    if (!delivery) continue
    const after = (delivery.streaming ? last : turn.deliveryAfter) ?? turn.id
    deliveries.set(after, [...(deliveries.get(after) ?? []), delivery])
  }
  return deliveries
}
