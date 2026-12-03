import { useId, useState } from 'react'
import { readOrchestrationPatch } from '@/shared/api/orchestration'
import type { OrchestrationChanges } from '@/shared/api/orchestration'
import { errorMessage } from '@/shared/utils/error'
import { LocalTestApproval } from './LocalTestApproval'
import styles from './TaskReview.module.css'
import actions from './Actions.module.css'

const labels = { passed: '通过', failed: '失败', unavailable: '未执行' } as const

export function TaskReview({
  runId,
  taskId,
  attempt,
  changes,
}: {
  runId: number
  taskId: number
  attempt: number
  changes: OrchestrationChanges
}) {
  const region = useId()
  const [open, setOpen] = useState(false)
  const [patch, setPatch] = useState<string | null>(null)
  const [loading, setLoading] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const canApprove = changes.checks.some(
    (check) => check.label === '项目测试 · npm test' && check.status !== 'passed',
  )

  async function toggle() {
    if (loading) return
    if (patch !== null) {
      setOpen(!open)
      return
    }
    setLoading(true)
    setError(null)
    try {
      setPatch(await readOrchestrationPatch(runId, taskId, attempt))
      setOpen(true)
    } catch (error) {
      setError(errorMessage(error))
    } finally {
      setLoading(false)
    }
  }

  return (
    <section className={styles.review} aria-label="工单验收">
      <ul className={styles.checks}>
        {changes.checks.map((check) => (
          <li key={check.label} title={check.detail}>
            <span>{check.execution === 'local' ? '本机测试 · npm test' : check.label}</span>
            <span data-status={check.status}>{labels[check.status]}</span>
            {check.status !== 'passed' && check.detail && <p>{check.detail}</p>}
          </li>
        ))}
      </ul>
      {canApprove && <LocalTestApproval runId={runId} taskId={taskId} attempt={attempt} />}
      {changes.files.length > 0 && (
        <button
          type="button"
          className={actions.button}
          aria-controls={region}
          aria-expanded={open}
          disabled={loading}
          onClick={() => void toggle()}
        >
          {open ? '收起补丁' : '查看补丁'}
        </button>
      )}
      {error && (
        <p role="alert" className={actions.error}>
          {error}
        </p>
      )}
      <div className={styles.panel} data-open={open} inert={!open} id={region}>
        <div className={styles.clip}>
          <pre tabIndex={0} aria-label="Git 补丁">
            {patch}
          </pre>
        </div>
      </div>
    </section>
  )
}
