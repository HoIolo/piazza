import { AgentDeliveryLabel, AgentDeliveryReview, AgentResponse } from './AgentResponse'
import type { Choose } from './AgentExchange'
import type { Delivery } from './groupAgentDeliveries'
import styles from './AgentChat.module.css'

export function AgentDeliveries({
  items = [],
  workspace,
  onChoose,
}: {
  items?: Delivery[]
  workspace: string | null
  onChoose: Choose
}) {
  return items.map(({ id, run, reply, suggestions, streaming }) => (
    <article
      className={styles.delivery}
      key={id}
      data-scroll-key={`delivery-${id}`}
      aria-label="任务结果"
    >
      <AgentDeliveryLabel title={run?.goal} streaming={streaming} />
      <AgentResponse
        workspace={workspace}
        reply={reply}
        suggestions={suggestions}
        onChoose={onChoose}
        streaming={streaming}
      />
      {!streaming && <AgentDeliveryReview run={run} />}
    </article>
  ))
}
