import { CornerDownLeft } from 'lucide-react'
import type { AgentSuggestion } from '@/shared/api/superAgent'
import type { OrchestrationRun } from '@/shared/api/orchestration'
import { AgentMascot } from '@/shared/components/AgentMascot'
import { Markdown } from '@/shared/components/Markdown'
import { TaskReview } from './TaskReview'
import styles from './AgentChat.module.css'

export function AgentDeliveryLabel({ title, streaming }: { title?: string; streaming: boolean }) {
  return (
    <header className={styles.deliveryHeader}>
      <AgentMascot variant="small" />
      <div>
        <span>{streaming ? '正在汇总任务' : '任务交付'}</span>
        {title && <p>{title}</p>}
      </div>
    </header>
  )
}

export function AgentDeliveryReview({ run }: { run?: OrchestrationRun }) {
  if (!run) return null
  return run.tasks.map(({ id, attempt, outcome }) => {
    if (outcome?.kind !== 'succeeded' && outcome?.kind !== 'needsReview') return null
    const changes = outcome.report.changes
    if (!changes) return null
    return (
      <TaskReview
        key={`${id}:${attempt}`}
        runId={run.id}
        taskId={id}
        attempt={attempt}
        changes={changes}
      />
    )
  })
}

export function AgentResponse({
  workspace,
  reply,
  suggestions,
  onChoose,
  streaming = false,
}: {
  workspace: string | null
  reply: string | null
  suggestions: AgentSuggestion[]
  onChoose: (text: string) => void
  streaming?: boolean
}) {
  if (!reply) return null
  return (
    <>
      <Markdown cwd={workspace} showImages={false} caret={streaming}>
        {reply}
      </Markdown>
      {suggestions.length > 0 && (
        <div className={styles.suggestions} aria-label="可继续追问">
          {suggestions.map(({ label, prompt }, index) => (
            <button key={index} type="button" title="填入输入框" onClick={() => onChoose(prompt)}>
              {label}
              <CornerDownLeft size={14} aria-hidden="true" />
            </button>
          ))}
        </div>
      )}
    </>
  )
}
