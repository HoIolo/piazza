import { useState } from 'react'
import { ArrowUpRight, ChevronRight, FolderOpen } from 'lucide-react'
import type { OrchestrationRun } from '@/shared/api/orchestration'
import { basename } from '@/shared/utils/path'
import { useAppStore } from '@/store/app.store'
import { AgentIdentity } from './AgentIdentity'
import { RunState } from './RunList'
import { TaskStatus } from './TaskRow'
import { useRuns } from './useRuns'
import { WorkerIdentity } from './WorkerIdentity'
import styles from './AgentProgress.module.css'

function reveal(runId: number) {
  const reduce = window.matchMedia('(prefers-reduced-motion: reduce)').matches
  document.getElementById(`agent-plan-${runId}`)?.scrollIntoView({
    behavior: reduce ? 'instant' : 'smooth',
    block: 'nearest',
  })
}

export function AgentProgress({
  chatId,
  id,
  open,
  runs,
}: {
  chatId: string
  id: string
  open: boolean
  runs: OrchestrationRun[]
}) {
  const toggleWorkbench = useAppStore((s) => s.toggleOrchestration)
  const workspace = useAppStore((s) => s.agentWorkspace)
  const [all, setAll] = useState(false)
  return (
    <aside className={styles.panel} id={id} data-open={open} inert={!open} aria-label="对话任务">
      <div className={styles.clip}>
        <div className={styles.header}>
          <h3>任务动态</h3>
          <div className={styles.scope} role="group" aria-label="任务范围">
            <button type="button" aria-pressed={!all} onClick={() => setAll(false)}>
              此对话
            </button>
            <button type="button" aria-pressed={all} onClick={() => setAll(true)}>
              全部任务
            </button>
          </div>
        </div>
        <AgentIdentity runs={runs} />
        {all ? <AllActivity chatId={chatId} /> : <ActivityList chatId={chatId} runs={runs} />}
        {workspace && (
          <footer className={styles.footer}>
            <span title={workspace}>
              <FolderOpen size={15} aria-hidden="true" />
              <span>{basename(workspace)}</span>
            </span>
            <button type="button" onClick={toggleWorkbench}>
              任务工作台 <ArrowUpRight size={14} aria-hidden="true" />
            </button>
          </footer>
        )}
      </div>
    </aside>
  )
}

function AllActivity({ chatId }: { chatId: string }) {
  const { runs, loading, error, reload } = useRuns('', 'all')
  if (loading)
    return (
      <p className={styles.message} role="status">
        正在加载任务…
      </p>
    )
  if (error)
    return (
      <button className={styles.message} type="button" onClick={reload}>
        任务读取失败，重试
      </button>
    )
  return <ActivityList chatId={chatId} runs={runs} showProjects />
}

function ActivityList({
  chatId,
  runs,
  showProjects = false,
}: {
  chatId: string
  runs: OrchestrationRun[]
  showProjects?: boolean
}) {
  const openWorkbenchAt = useAppStore((s) => s.openOrchestrationAt)
  return (
    <div className={styles.list}>
      {runs.length === 0 && <p>暂无任务。</p>}
      {runs.map((run) => {
        const current = run.origin.kind === 'conversation' && run.origin.sessionId === chatId
        return (
          <section className={styles.run} key={run.id}>
            <button
              type="button"
              onClick={() => {
                if (current) reveal(run.id)
                else openWorkbenchAt(run.workspace, run.id)
              }}
            >
              <strong>{run.goal}</strong>
              <span className={styles.runMeta}>
                {run.tasks.length > 1 && <RunState run={run} />}
                {showProjects && <span title={run.workspace}>{basename(run.workspace)}</span>}
                <ChevronRight size={14} aria-hidden="true" />
              </span>
            </button>
            <ul>
              {run.tasks.map((task) => (
                <li key={task.id}>
                  <WorkerIdentity task={task} compact />
                  <TaskStatus
                    status={task.status}
                    review={task.status === 'failed' && task.outcome?.kind === 'needsReview'}
                  />
                </li>
              ))}
            </ul>
          </section>
        )
      })}
    </div>
  )
}
