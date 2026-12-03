import { Bot, Plus, X } from 'lucide-react'
import { IconButton } from '@/design/primitives/IconButton'
import shell from './Actions.module.css'
import styles from './PlanForm.module.css'

export interface TaskInput {
  id: number
  text: string
  removed?: boolean
}

export function PlanTasks({
  tasks,
  disabled,
  onChange,
  onRemove,
  onAdd,
}: {
  tasks: TaskInput[]
  disabled: boolean
  onChange: (id: number, text: string) => void
  onRemove: (id: number) => void
  onAdd: () => void
}) {
  const active = tasks.filter((task) => !task.removed)
  return (
    <section className={styles.jobs} aria-label="子任务">
      <div className={styles.jobsHeader}>
        <h3>子任务</h3>
        <button
          type="button"
          className={shell.button}
          onClick={onAdd}
          disabled={disabled || active.length >= 8}
        >
          <Plus size={15} aria-hidden="true" />
          添加子任务
        </button>
      </div>
      {tasks.map((task) => (
        <div
          key={task.id}
          className={styles.taskSlot}
          data-open={!task.removed}
          inert={task.removed}
        >
          <div className={styles.clip}>
            <div className={styles.inputRow}>
              <Bot size={17} aria-hidden="true" />
              <textarea
                rows={1}
                maxLength={4000}
                aria-label={`子任务 ${active.indexOf(task) + 1}`}
                placeholder="交给一个 Worker 独立完成的事"
                value={task.text}
                onChange={(event) => onChange(task.id, event.target.value)}
                disabled={disabled}
                required={!task.removed}
              />
              {active.length > 1 && (
                <IconButton
                  ariaLabel={`移除子任务 ${active.indexOf(task) + 1}`}
                  size="sm"
                  disabled={disabled}
                  onClick={() => onRemove(task.id)}
                >
                  <X size={14} />
                </IconButton>
              )}
            </div>
          </div>
        </div>
      ))}
    </section>
  )
}
