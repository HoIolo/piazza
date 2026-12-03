import type { OrchestrationRun } from '@/shared/api/orchestration'
import { AgentMascot } from '@/shared/components/AgentMascot'
import styles from './WorkerIdentity.module.css'

const workerLabels = {
  readOnly: '只读助手',
  workspaceCopy: '隔离编辑助手',
}

export function WorkerIdentity({
  task,
  compact = false,
}: {
  task: OrchestrationRun['tasks'][number]
  compact?: boolean
}) {
  const { access, title, instruction } = task.input
  return (
    <div className={styles.identity} data-compact={compact}>
      <AgentMascot variant={compact ? 'small' : 'avatar'} role={access} />
      <div className={styles.label}>
        <span className={styles.title} title={instruction}>
          {title}
        </span>
        <span className={styles.role}>
          {workerLabels[access]} · #{task.id}
        </span>
      </div>
    </div>
  )
}
