import {
  CheckCircle2,
  Circle,
  Hourglass,
  LoaderCircle,
  MessageSquarePlus,
  RotateCcw,
  X,
} from 'lucide-react'
import { cancelOrchestrationTask, retryOrchestrationTask } from '@/shared/api/orchestration'
import type { OrchestrationRun, OrchestrationTaskStatus } from '@/shared/api/orchestration'
import { IconButton } from '@/design/primitives/IconButton'
import { TaskResult } from './TaskResult'
import { WorkerIdentity } from './WorkerIdentity'
import taskStyles from './TaskRow.module.css'

type Task = OrchestrationRun['tasks'][number]
type Execute = (operation: () => Promise<OrchestrationRun>) => Promise<boolean>

const STATUSES = {
  draft: { label: '待审批', icon: Circle },
  queued: { label: '排队中', icon: Hourglass },
  running: { label: '运行中', icon: LoaderCircle },
  cancelling: { label: '取消中', icon: LoaderCircle },
  succeeded: { label: '已完成', icon: CheckCircle2 },
  failed: { label: '失败', icon: Circle },
  cancelled: { label: '已取消', icon: Circle },
  interrupted: { label: '已中断', icon: Circle },
} satisfies Record<OrchestrationTaskStatus, { label: string; icon: typeof Circle }>

export function TaskStatus({
  status,
  review = false,
}: {
  status: OrchestrationTaskStatus
  review?: boolean
}) {
  const { label, icon: Icon } = STATUSES[status]
  return (
    <span className={taskStyles.status} data-status={status} data-review={review}>
      <Icon size={14} aria-hidden="true" />
      {review ? '待核验' : label}
    </span>
  )
}

export function TaskRow({
  runId,
  task,
  pending,
  workspace,
  execute,
  onContinue,
}: {
  runId: number
  task: Task
  pending: boolean
  workspace: string
  execute: Execute
  onContinue?: (task: { id: number; title: string }) => void
}) {
  const cancel = ['draft', 'queued', 'running'].includes(task.status)
  const retry = task.status === 'failed' || task.status === 'interrupted'

  return (
    <li className={taskStyles.task}>
      <div className={taskStyles.taskHeader}>
        <WorkerIdentity task={task} />
        <div className={taskStyles.taskActions}>
          <TaskStatus
            status={task.status}
            review={task.status === 'failed' && task.outcome?.kind === 'needsReview'}
          />
          {onContinue && task.status !== 'draft' && task.status !== 'cancelling' && (
            <IconButton
              size="sm"
              ariaLabel={`继续 ${task.input.title}`}
              onClick={() => onContinue({ id: task.id, title: task.input.title })}
            >
              <MessageSquarePlus size={14} />
            </IconButton>
          )}
          {cancel && (
            <IconButton
              size="sm"
              ariaLabel={`取消 ${task.input.title}`}
              disabled={pending}
              onClick={() => void execute(() => cancelOrchestrationTask(runId, task.id))}
            >
              <X size={14} />
            </IconButton>
          )}
          {retry && (
            <IconButton
              size="sm"
              ariaLabel={`重试 ${task.input.title}`}
              disabled={pending}
              onClick={() =>
                void execute(() => retryOrchestrationTask(runId, task.id, task.attempt))
              }
            >
              <RotateCcw size={14} />
            </IconButton>
          )}
        </div>
      </div>
      <TaskResult key={task.attempt} runId={runId} task={task} workspace={workspace} />
    </li>
  )
}
