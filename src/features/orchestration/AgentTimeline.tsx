import { Fragment, useRef } from 'react'
import { ArrowDown } from 'lucide-react'
import type { AgentTurn } from '@/shared/api/superAgent'
import type { OrchestrationRun } from '@/shared/api/orchestration'
import { useStickToBottom } from '@/shared/hooks/useStickToBottom'
import { AgentExchange } from './AgentExchange'
import type { Choose, ContinueTask } from './AgentExchange'
import { AgentDeliveries } from './AgentDeliveries'
import { groupDeliveries } from './groupAgentDeliveries'
import { AgentWelcome } from './AgentWelcome'
import type { useRunActions } from './useRunActions'
import { deliveryKey, replyKey, useAgentLiveReplies } from './useAgentLiveReplies'
import styles from './AgentChat.module.css'

export function AgentTimeline({
  chatId,
  turns,
  runs,
  workspace,
  loading,
  onChoose,
  onContinue,
  execute,
  pending,
}: {
  chatId: string
  turns: AgentTurn[]
  runs: OrchestrationRun[]
  workspace: string | null
  loading: boolean
  onChoose: Choose
  onContinue: ContinueTask
  execute: ReturnType<typeof useRunActions>['execute']
  pending: boolean
}) {
  const scroller = useRef<HTMLDivElement>(null)
  const live = useAgentLiveReplies(chatId)
  const runsById = new Map(runs.map((run) => [run.id, run]))
  const deliveries = groupDeliveries(turns, runsById, live)
  const stick = useStickToBottom(scroller, turns.at(-1)?.state === 'planning')

  return (
    <div className={styles.timeline}>
      <div className={styles.scroll} ref={scroller}>
        <div className={styles.messages} data-empty={turns.length === 0}>
          {turns.length === 0 ? (
            <AgentWelcome loading={loading} onChoose={onChoose} />
          ) : (
            turns.map((turn) => {
              const run = runsById.get(turn.runId ?? -1)
              return (
                <Fragment key={turn.id}>
                  <AgentExchange
                    turn={turn}
                    run={run}
                    liveReply={live.get(replyKey(turn.id))}
                    liveDelivery={run && live.has(deliveryKey(run.id, run.revision))}
                    workspace={workspace}
                    onChoose={onChoose}
                    onContinue={onContinue}
                    pending={pending}
                    execute={execute}
                  />
                  <AgentDeliveries
                    items={deliveries.get(turn.id)}
                    workspace={workspace}
                    onChoose={onChoose}
                  />
                </Fragment>
              )
            })
          )}
        </div>
      </div>
      <button
        type="button"
        className={styles.jump}
        data-open={stick.awayFromBottom}
        inert={!stick.awayFromBottom}
        aria-label="回到最新回复"
        onClick={stick.jumpToBottom}
      >
        <ArrowDown size={16} aria-hidden="true" />
      </button>
    </div>
  )
}
