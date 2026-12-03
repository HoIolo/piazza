import { useId, useRef, useState } from 'react'
import { approveOrchestrationLocalTest } from '@/shared/api/orchestration'
import { errorMessage } from '@/shared/utils/error'
import actions from './Actions.module.css'
import styles from './TaskReview.module.css'

export function LocalTestApproval({
  runId,
  taskId,
  attempt,
}: {
  runId: number
  taskId: number
  attempt: number
}) {
  const id = useId()
  const [open, setOpen] = useState(false)
  const [pending, setPending] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const locked = useRef(false)

  async function confirm() {
    if (locked.current) return
    locked.current = true
    setPending(true)
    setError(null)
    try {
      await approveOrchestrationLocalTest(runId, taskId, attempt)
      setOpen(false)
    } catch (error) {
      setError(errorMessage(error))
    } finally {
      locked.current = false
      setPending(false)
    }
  }

  return (
    <div className={styles.approval}>
      <button
        type="button"
        aria-controls={id}
        aria-expanded={open}
        className={actions.button}
        disabled={pending}
        onClick={() => setOpen((value) => !value)}
      >
        {open ? '取消确认' : '运行本机测试'}
      </button>
      <div className={styles.panel} data-open={open} inert={!open} id={id}>
        <div className={styles.clip}>
          <div className={styles.consent}>
            <p>
              在这版补丁的临时副本运行 <code>npm test</code>
              。测试脚本会使用当前系统账号的权限，并复用项目已安装的依赖。
            </p>
            <button
              className={actions.primary}
              type="button"
              disabled={pending}
              onClick={() => void confirm()}
            >
              批准并执行 npm test
            </button>
            {error && (
              <p role="alert" className={actions.error}>
                {error}
              </p>
            )}
          </div>
        </div>
      </div>
    </div>
  )
}
