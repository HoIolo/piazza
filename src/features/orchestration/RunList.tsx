import {
  Check,
  ChevronRight,
  Circle,
  CircleAlert,
  Clock3,
  ListTodo,
  LoaderCircle,
} from 'lucide-react'
import type { OrchestrationRun } from '@/shared/api/orchestration'
import styles from './RunList.module.css'

const STATES = {
  draft: { label: '待审批', icon: Circle },
  failed: { label: '需要处理', icon: CircleAlert },
  review: { label: '待核验', icon: CircleAlert },
  running: { label: '运行中', icon: LoaderCircle },
  queued: { label: '排队中', icon: Clock3 },
  cancelled: { label: '已取消', icon: Circle },
  done: { label: '已完成', icon: Check },
} as const

function getRunState({ tasks }: OrchestrationRun): keyof typeof STATES {
  if (tasks.some((task) => task.status === 'draft')) return 'draft'
  if (tasks.some((task) => task.status === 'running' || task.status === 'cancelling'))
    return 'running'
  if (tasks.some((task) => task.status === 'queued')) return 'queued'
  if (tasks.some((task) => task.status === 'failed' && task.outcome?.kind === 'needsReview'))
    return 'review'
  if (tasks.some((task) => task.status === 'failed' || task.status === 'interrupted'))
    return 'failed'
  if (tasks.every((task) => task.status === 'cancelled')) return 'cancelled'
  return 'done'
}

export function RunState({ run }: { run: OrchestrationRun }) {
  const state = getRunState(run)
  const { label, icon: Icon } = STATES[state]
  return (
    <span className={styles.status} data-state={state}>
      <Icon size={14} aria-hidden="true" />
      {label}
    </span>
  )
}

export function RunList({
  runs,
  activeId,
  onSelect,
}: {
  runs: OrchestrationRun[]
  activeId?: number
  onSelect: (id: number) => void
}) {
  return (
    <aside className={styles.rail} aria-label="计划列表">
      <div className={styles.railHeader}>
        <ListTodo size={16} aria-hidden="true" />
        <h2>计划</h2>
        <span className={styles.total}>{runs.length}</span>
      </div>
      <ul className={styles.list}>
        {runs.map((run) => (
          <li key={run.id}>
            <button
              className={styles.item}
              type="button"
              aria-pressed={run.id === activeId}
              onClick={() => onSelect(run.id)}
            >
              <span className={styles.info}>
                <span className={styles.title} title={run.goal}>
                  {run.goal}
                </span>
                <span className={styles.meta}>
                  <RunState run={run} />
                  <span>{run.tasks.length} 项任务</span>
                </span>
              </span>
              <ChevronRight size={15} className={styles.chevron} aria-hidden="true" />
            </button>
          </li>
        ))}
      </ul>
    </aside>
  )
}
