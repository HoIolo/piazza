import type { AgentTurn } from '@/shared/api/superAgent'
import type { OrchestrationRun } from '@/shared/api/orchestration'
import { AgentMascot } from '@/shared/components/AgentMascot'
import { AgentDelegations } from './AgentDelegations'
import { AgentResponse } from './AgentResponse'
import type { useRunActions } from './useRunActions'
import styles from './AgentChat.module.css'
import actions from './Actions.module.css'

export type Choose = (text: string) => void
export type ContinueTask = (task: { id: number; title: string }) => void
const settled = new Set(['succeeded', 'failed', 'interrupted', 'cancelled'])

export function AgentExchange({
  turn,
  liveReply,
  liveDelivery,
  run,
  workspace,
  onChoose,
  onContinue,
  pending,
  execute,
}: {
  turn: AgentTurn
  liveReply?: string
  liveDelivery?: boolean
  run: OrchestrationRun | undefined
  workspace: string | null
  onChoose: Choose
  onContinue: ContinueTask
  pending: boolean
  execute: ReturnType<typeof useRunActions>['execute']
}) {
  const writing = turn.state === 'planning'
  return (
    <article className={styles.turn} data-scroll-key={`turn-${turn.id}`}>
      <p className={styles.bubble}>{turn.message}</p>
      {(turn.reply || writing || turn.error || run) && (
        <div className={styles.assistant}>
          <AgentMascot variant="avatar" />
          <div className={styles.assistantBody}>
            <AgentReplyBody
              turn={turn}
              workspace={workspace}
              liveReply={liveReply}
              onChoose={onChoose}
            />
            <AgentReplyError turn={turn} onChoose={onChoose} />
            {run && (
              <AgentDelegations
                run={run}
                pending={pending}
                execute={execute}
                onContinue={onContinue}
              />
            )}
            {awaitingDelivery(turn, run, liveDelivery) && (
              <p className={styles.status} role="status">
                正在整理结果…
              </p>
            )}
          </div>
        </div>
      )}
    </article>
  )
}

function awaitingDelivery(
  turn: AgentTurn,
  run: OrchestrationRun | undefined,
  liveDelivery: boolean | undefined,
) {
  return !turn.delivery && !liveDelivery && run?.tasks.every((task) => settled.has(task.status))
}

function AgentReplyBody({
  turn,
  workspace,
  liveReply,
  onChoose,
}: {
  turn: AgentTurn
  workspace: string | null
  liveReply?: string
  onChoose: Choose
}) {
  const writing = turn.state === 'planning'
  return (
    <>
      <AgentResponse
        workspace={workspace}
        reply={writing && liveReply ? liveReply : turn.reply}
        streaming={writing}
        suggestions={turn.suggestions}
        onChoose={onChoose}
      />
      {writing && !liveReply && (
        <p className={styles.status} role="status">
          等待主助手回复…
        </p>
      )}
    </>
  )
}

function AgentReplyError({ turn, onChoose }: { turn: AgentTurn; onChoose: Choose }) {
  if (!turn.error) return null
  return (
    <div className={styles.failed} role="alert">
      <span>{turn.error}</span>
      <button type="button" className={actions.button} onClick={() => onChoose(turn.message)}>
        填回输入框
      </button>
    </div>
  )
}
