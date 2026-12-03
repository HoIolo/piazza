import { ArrowLeft, FolderOpen, Plus, RefreshCw, Workflow } from 'lucide-react'
import type { ReactNode } from 'react'
import { PanelLeftIcon } from '@/design/icons'
import { IconButton } from '@/design/primitives/IconButton'
import { basename } from '@/shared/utils/path'
import { useAppStore } from '@/store/app.store'
import styles from './Orchestration.module.css'
import actions from './Actions.module.css'

export function WorkspaceChrome() {
  const close = useAppStore((s) => s.closeOrchestration)
  const sidebarOpen = useAppStore((s) => s.sidebarOpen)
  const toggleSidebar = useAppStore((s) => s.toggleSidebar)

  return (
    <div className={styles.chrome} data-sidebar-open={sidebarOpen} data-tauri-drag-region="deep">
      {!sidebarOpen && (
        <IconButton ariaLabel="展开侧栏" onClick={toggleSidebar}>
          <PanelLeftIcon />
        </IconButton>
      )}
      <button className={actions.button} type="button" onClick={close}>
        <ArrowLeft size={15} aria-hidden="true" />
        关闭任务工作台
      </button>
    </div>
  )
}

export function WorkspaceTools({
  formOpen,
  loading,
  onNew,
  reload,
}: {
  formOpen: boolean
  loading: boolean
  onNew: () => void
  reload: () => void
}) {
  return (
    <>
      <IconButton ariaLabel="刷新计划" disabled={loading} onClick={reload}>
        <RefreshCw size={16} />
      </IconButton>
      {!formOpen && (
        <button className={actions.primary} type="button" onClick={onNew}>
          <Plus size={16} aria-hidden="true" />
          新建计划
        </button>
      )}
    </>
  )
}

export function WorkspaceHeader({
  workspace,
  children,
}: {
  workspace?: string
  children?: ReactNode
}) {
  return (
    <header className={styles.header}>
      <div className={styles.identity}>
        <span className={styles.mark} aria-hidden="true">
          <Workflow size={22} />
        </span>
        <div className={styles.heading}>
          <h1>任务工作台</h1>
          {workspace && (
            <p className={styles.project} title={workspace}>
              <FolderOpen size={14} aria-hidden="true" />
              <span>{basename(workspace) || workspace}</span>
            </p>
          )}
        </div>
      </div>
      {children && <div className={styles.actions}>{children}</div>}
    </header>
  )
}
