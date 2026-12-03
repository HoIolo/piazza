import { Play } from 'lucide-react'
import { approveOrchestration } from '@/shared/api/orchestration'
import type { OrchestrationRun } from '@/shared/api/orchestration'
import { useAppStore } from '@/store/app.store'
import { TaskRow } from './TaskRow'
import { RunState } from './RunList'
import styles from './Actions.module.css'
import taskStyles from './RunCard.module.css'

type Execute = (operation: () => Promise<OrchestrationRun>) => Promise<boolean>

export function RunCard({
  run,
  pending,
  workspace,
  execute,
}: {
  run: OrchestrationRun
  pending: boolean
  workspace: string
  execute: Execute
}) {
  const selectChat = useAppStore((s) => s.selectAgentChat)
  const canApprove = run.tasks.some((task) => task.status === 'draft')
  const completed = run.tasks.filter((task) => task.status === 'succeeded').length

  return (
    <article className={taskStyles.card}>
      <header className={taskStyles.cardHeader}>
        <div className={taskStyles.planTitle}>
          <h2>{run.goal}</h2>
          <div className={taskStyles.planMeta}>
            <RunState run={run} />
            <span title={run.model.id}>{run.model.id}</span>
          </div>
        </div>
        <div className={taskStyles.controls}>
          {run.origin.kind === 'conversation' && (
            <button
              type="button"
              className={styles.button}
              onClick={() => {
                if (run.origin.kind === 'conversation')
                  selectChat(run.origin.sessionId, run.workspace)
              }}
            >
              打开原对话
            </button>
          )}
          {canApprove && (
            <button
              className={styles.primary}
              type="button"
              disabled={pending}
              onClick={() => void execute(() => approveOrchestration(run.id))}
            >
              <Play size={15} aria-hidden="true" /> 批准并运行
            </button>
          )}
        </div>
      </header>
      <div className={taskStyles.progress}>
        <div className={taskStyles.progressCaption}>
          <span>执行进度</span>
          <span>
            {completed} / {run.tasks.length} 已完成
          </span>
        </div>
        <div className={taskStyles.segments} aria-hidden="true">
          {run.tasks.map(({ id, status }) => (
            <span key={id} data-status={status} />
          ))}
        </div>
      </div>
      <section aria-label="Worker 任务">
        <h3 className={taskStyles.groupTitle}>子任务</h3>
        <ul className={taskStyles.taskList}>
          {run.tasks.map((task) => (
            <TaskRow
              key={task.id}
              runId={run.id}
              task={task}
              pending={pending}
              workspace={workspace}
              execute={execute}
            />
          ))}
        </ul>
      </section>
    </article>
  )
}
