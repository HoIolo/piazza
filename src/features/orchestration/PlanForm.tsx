import { useRef, useState } from 'react'
import type { FormEvent } from 'react'
import { ArrowRight, ShieldCheck } from 'lucide-react'
import { createOrchestration } from '@/shared/api/orchestration'
import type { OrchestrationRun, OrchestrationTaskInput } from '@/shared/api/orchestration'
import { ModelPicker } from '@/shared/components/ModelPicker'
import { useAppStore } from '@/store/app.store'
import { useChatStore } from '@/store/chat'
import { isPlaceholderModel } from '@/store/chat/modelFallback'
import { PlanTasks } from './PlanTasks'
import type { TaskInput } from './PlanTasks'
import styles from './PlanForm.module.css'
import shell from './Actions.module.css'

interface PlanFormProps {
  workspace: string
  pending: boolean
  execute: (operation: () => Promise<OrchestrationRun>) => Promise<boolean>
  onClose?: () => void
}

function makeTasks(tasks: TaskInput[]): OrchestrationTaskInput[] {
  return tasks
    .filter((task) => !task.removed)
    .map(({ text }) => {
      const instruction = text.trim()
      return { title: [...instruction].slice(0, 48).join(''), instruction, access: 'readOnly' }
    })
}

export function PlanForm({ workspace, pending, execute, onClose }: PlanFormProps) {
  const [goal, setGoal] = useState('')
  const [inputs, setInputs] = useState<TaskInput[]>([{ id: 1, text: '' }])
  const sequence = useRef(1)
  const request = useRef<{ id: string; body: string } | null>(null)
  const model = useChatStore((s) => s.session?.model ?? s.lastModel)
  const openSettings = useAppStore((s) => s.openSettings)
  const tasks = makeTasks(inputs)
  const modelMissing = isPlaceholderModel(model)
  const canSave =
    !pending && goal.trim().length > 0 && tasks.every((task) => task.instruction) && !modelMissing

  function addTask() {
    const id = ++sequence.current
    setInputs((current) => [...current.filter((task) => !task.removed), { id, text: '' }])
  }

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    if (!model || !canSave) return
    const draft = {
      origin: { kind: 'workspace' as const, path: workspace },
      workspace,
      goal: goal.trim(),
      model: { provider: model.provider, id: model.id },
      tasks,
    }
    const body = JSON.stringify(draft)
    if (request.current?.body !== body) request.current = { id: crypto.randomUUID(), body }
    const payload = { ...draft, requestId: request.current.id }
    if (await execute(() => createOrchestration(payload))) {
      setGoal('')
      setInputs([{ id: ++sequence.current, text: '' }])
      request.current = null
    }
  }

  return (
    <form className={styles.form} onSubmit={(event) => void submit(event)}>
      <h2>新建计划</h2>
      <div className={styles.composer}>
        <textarea
          aria-label="计划目标"
          value={goal}
          onChange={(event) => setGoal(event.target.value)}
          placeholder="这次要完成什么？"
          rows={3}
          maxLength={240}
          required
          disabled={pending}
        />
        <div className={styles.composerFooter}>
          <span>
            <ShieldCheck size={14} aria-hidden="true" /> 只读
          </span>
          {modelMissing ? (
            <button className={shell.button} type="button" onClick={() => openSettings('models')}>
              设置模型
            </button>
          ) : (
            <ModelPicker />
          )}
        </div>
      </div>
      <PlanTasks
        tasks={inputs}
        disabled={pending}
        onChange={(id, text) =>
          setInputs((current) => current.map((task) => (task.id === id ? { ...task, text } : task)))
        }
        onRemove={(id) =>
          setInputs((current) =>
            current.map((task) => (task.id === id ? { ...task, removed: true } : task)),
          )
        }
        onAdd={addTask}
      />
      <div className={styles.actions}>
        {onClose && (
          <button type="button" className={shell.button} onClick={onClose}>
            返回计划
          </button>
        )}
        <button className={shell.primary} type="submit" disabled={!canSave}>
          保存计划
          <ArrowRight size={15} aria-hidden="true" />
        </button>
      </div>
    </form>
  )
}
