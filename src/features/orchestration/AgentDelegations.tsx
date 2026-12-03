import { useId, useState } from 'react'
import { ChevronRight, Workflow } from 'lucide-react'
import type { OrchestrationRun } from '@/shared/api/orchestration'
import { useAppStore } from '@/store/app.store'
import type { useRunActions } from './useRunActions'
import { RunState } from './RunList'
import { TaskRow } from './TaskRow'
import styles from './AgentDelegations.module.css'

export function AgentDelegations({
  run,
  pending,
  execute,
  onContinue,
}: {
  run: OrchestrationRun
  pending: boolean
  execute: ReturnType<typeof useRunActions>['execute']
  onContinue: (task: { id: number; title: string }) => void
}) {
  const [open, setOpen] = useState(false)
  const detailsId = useId()
  const openWorkbenchAt = useAppStore((s) => s.openOrchestrationAt)
  const legacyDraft = run.tasks.some((task) => task.status === 'draft')
  return (
    <section className={styles.group} id={`agent-plan-${run.id}`}>
      <button
        type="button"
        className={styles.toggle}
        aria-expanded={open}
        aria-controls={detailsId}
        onClick={() => setOpen((current) => !current)}
      >
        <Workflow size={15} aria-hidden="true" />
        <span className={styles.title}>委派了 {run.tasks.length} 项任务</span>
        <RunState run={run} />
        <ChevronRight size={14} className={styles.chevron} aria-hidden="true" />
      </button>
      <div className={styles.details} id={detailsId} data-open={open} inert={!open}>
        <div className={styles.clip}>
          <ul>
            {run.tasks.map((task) => (
              <TaskRow
                key={task.id}
                runId={run.id}
                task={task}
                pending={pending}
                workspace={run.workspace}
                execute={execute}
                onContinue={onContinue}
              />
            ))}
          </ul>
          {legacyDraft && (
            <button
              type="button"
              className={styles.legacy}
              onClick={() => openWorkbenchAt(run.workspace, run.id)}
            >
              在任务工作台打开计划
            </button>
          )}
        </div>
      </div>
    </section>
  )
}
