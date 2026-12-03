import { useId, useState } from 'react'
import type { OrchestrationRun } from '@/shared/api/orchestration'
import { useAppStore } from '@/store/app.store'
import { TaskReview } from './TaskReview'
import styles from './Actions.module.css'
import taskStyles from './TaskRow.module.css'

type Task = OrchestrationRun['tasks'][number]

function completedResult({ status, outcome }: Task) {
  if (
    (status === 'succeeded' && outcome?.kind === 'succeeded') ||
    (status === 'failed' && outcome?.kind === 'needsReview')
  ) {
    return { ...outcome.report, isError: outcome.kind === 'needsReview' }
  }
  if (status === 'failed' && outcome?.kind === 'failed') {
    return { text: outcome.error, sessionPath: null, changes: undefined, isError: true }
  }
  return null
}

export function TaskResult({
  runId,
  task,
  workspace,
}: {
  runId: number
  task: Task
  workspace: string
}) {
  const selectSession = useAppStore((s) => s.selectSession)
  const [open, setOpen] = useState(false)
  const id = useId()
  const result = completedResult(task)
  if (!result) return null
  const { text, sessionPath, changes, isError } = result

  return (
    <>
      <button
        className={`${styles.button} ${taskStyles.resultAction}`}
        type="button"
        aria-controls={id}
        aria-expanded={open}
        onClick={() => setOpen((value) => !value)}
      >
        {open ? '收起' : isError && !changes ? '查看原因' : '查看结果'}
      </button>
      <div className={taskStyles.result} id={id} data-open={open} inert={!open}>
        <div className={taskStyles.clip}>
          <p className={isError ? styles.error : undefined}>{text}</p>
          {changes && (
            <TaskReview runId={runId} taskId={task.id} attempt={task.attempt} changes={changes} />
          )}
          {sessionPath && task.input.access === 'readOnly' && (
            <button
              className={styles.button}
              type="button"
              onClick={() => selectSession(workspace, sessionPath)}
            >
              打开子会话
            </button>
          )}
        </div>
      </div>
    </>
  )
}
