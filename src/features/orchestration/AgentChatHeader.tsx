import { PanelLeft, PanelRight } from 'lucide-react'
import { IconButton } from '@/design/primitives/IconButton'
import { useAppStore } from '@/store/app.store'
import { AgentMascot } from '@/shared/components/AgentMascot'
import styles from './AgentChat.module.css'

export function AgentChatHeader({
  title,
  progressId,
  progressOpen,
  onToggleProgress,
}: {
  title?: string
  progressId: string
  progressOpen: boolean
  onToggleProgress: () => void
}) {
  const sidebarOpen = useAppStore((s) => s.sidebarOpen)
  const toggleSidebar = useAppStore((s) => s.toggleSidebar)
  const subject = title?.replace(/\s+/g, ' ').trim()
  return (
    <header className={styles.topbar} data-tauri-drag-region="deep">
      {!sidebarOpen && (
        <IconButton ariaLabel="展开侧栏" onClick={toggleSidebar}>
          <PanelLeft size={16} aria-hidden="true" />
        </IconButton>
      )}
      <div className={styles.thread}>
        <AgentMascot variant="avatar" />
        <div>
          <p title={subject}>{subject || '新对话'}</p>
          <span>任务编排</span>
        </div>
      </div>
      <button
        type="button"
        className={styles.toggle}
        aria-label="任务动态"
        aria-controls={progressId}
        aria-expanded={progressOpen}
        onClick={onToggleProgress}
      >
        <PanelRight size={16} aria-hidden="true" />
        <span>任务动态</span>
      </button>
    </header>
  )
}
