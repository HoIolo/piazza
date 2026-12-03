import { useState } from 'react'
import { FolderOpen, ListTodo } from 'lucide-react'
import type { OrchestrationRun } from '@/shared/api/orchestration'
import { addProject } from '@/shared/utils/addProject'
import { useAppStore } from '@/store/app.store'
import { PlanForm } from './PlanForm'
import { RunCard } from './RunCard'
import { RunList } from './RunList'
import { WorkspaceChrome, WorkspaceHeader, WorkspaceTools } from './WorkspaceHeader'
import { useRuns } from './useRuns'
import { useRunActions } from './useRunActions'
import styles from './Orchestration.module.css'
import actions from './Actions.module.css'
import gridStyles from './WorkspaceGrid.module.css'

function WorkspacePlans({ workspace, initialRun }: { workspace: string; initialRun?: number }) {
  const { runs, error, loading, accept, reload } = useRuns(workspace)
  const { pending, error: actionError, execute } = useRunActions(accept)
  const [showForm, setShowForm] = useState<boolean | null>(null)
  const [selectedId, setSelectedId] = useState(initialRun)
  const formOpen = showForm ?? (!loading && runs.length === 0)
  const active = runs.find((run) => run.id === selectedId) ?? runs[0]

  async function save(operation: () => Promise<OrchestrationRun>): Promise<boolean> {
    const saved = await execute(async () => {
      const created = await operation()
      setSelectedId(created.id)
      return created
    })
    if (saved) setShowForm(false)
    return saved
  }

  return (
    <section className={styles.surface} aria-label="任务计划">
      <WorkspaceHeader workspace={workspace}>
        <WorkspaceTools
          formOpen={formOpen}
          loading={loading}
          onNew={() => setShowForm(true)}
          reload={reload}
        />
      </WorkspaceHeader>
      {actionError && (
        <p role="alert" className={actions.notice}>
          {actionError}
        </p>
      )}
      {error && (
        <p role="alert" className={actions.notice}>
          {error}
        </p>
      )}
      <div className={gridStyles.workspaceGrid}>
        <RunList
          runs={runs}
          activeId={formOpen ? undefined : active?.id}
          onSelect={(id) => {
            setSelectedId(id)
            setShowForm(false)
          }}
        />
        <div className={gridStyles.details}>
          <div className={gridStyles.view} data-open={!formOpen} inert={formOpen}>
            {active ? (
              <RunCard
                key={active.id}
                run={active}
                pending={pending}
                workspace={workspace}
                execute={execute}
              />
            ) : (
              <EmptyRuns loading={loading} />
            )}
          </div>
          <div className={gridStyles.view} data-open={formOpen} inert={!formOpen}>
            <PlanForm
              workspace={workspace}
              pending={pending}
              execute={save}
              onClose={active ? () => setShowForm(false) : undefined}
            />
          </div>
        </div>
      </div>
    </section>
  )
}

function EmptyRuns({ loading }: { loading: boolean }) {
  return (
    <div className={styles.empty} role={loading ? 'status' : undefined}>
      <span className={styles.mark} aria-hidden="true">
        <ListTodo size={22} />
      </span>
      <p>{loading ? '正在读取计划…' : '暂无计划'}</p>
    </div>
  )
}

export function OrchestrationView() {
  const target = useAppStore((s) => s.orchestrationTarget)
  const activeWorkspace = useAppStore((s) => (s.agentChatOpen ? s.agentWorkspace : s.currentCwd))
  const workspace = target?.workspace ?? activeWorkspace
  const sidebarOpen = useAppStore((s) => s.sidebarOpen)
  return (
    <main className={styles.workspace} data-sidebar-open={sidebarOpen}>
      <WorkspaceChrome />
      {workspace ? (
        <WorkspacePlans
          key={`${workspace}:${target?.runId ?? ''}`}
          workspace={workspace}
          initialRun={target?.runId}
        />
      ) : (
        <section className={styles.surface} aria-label="任务计划">
          <WorkspaceHeader />
          <div className={styles.empty}>
            <span className={styles.mark} aria-hidden="true">
              <FolderOpen size={22} />
            </span>
            <h2>选择工作目录</h2>
            <p>计划和运行记录会保存在所选项目下。</p>
            <button type="button" className={actions.primary} onClick={() => void addProject()}>
              选择项目
            </button>
          </div>
        </section>
      )}
    </main>
  )
}
