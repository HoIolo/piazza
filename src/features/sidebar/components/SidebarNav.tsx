import { ComposeIcon, PackageIcon } from '@/design/icons'
import { OrchestrationButton } from '@/shared/components/OrchestrationButton'
import { shortcut } from '@/shared/utils/platform'
import { useAppStore } from '@/store/app.store'
import styles from './SidebarNav.module.css'

export interface SidebarNavProps {
  orchestration: boolean
  onOpenPackages: () => void
}

/**
 * 侧栏固定导航区。
 *
 * 常用入口保持在项目树上方。
 */
export function SidebarNav({ orchestration, onOpenPackages }: SidebarNavProps) {
  const newConversation = useAppStore((s) => s.startNewConversation)
  return (
    <nav className={styles.nav} aria-label="Piazza">
      <button type="button" className={styles.item} onClick={newConversation} title="新对话">
        <ComposeIcon size={16} className={styles.icon} />
        <span className={styles.label}>新对话</span>
        <kbd className={styles.hint} aria-hidden="true">
          {shortcut('N')}
        </kbd>
      </button>
      <div className={styles.development} data-open={!orchestration} inert={orchestration}>
        <div className={styles.actions}>
          <OrchestrationButton
            className={styles.item}
            labelClassName={styles.label}
            iconClassName={styles.icon}
          />
          <button type="button" className={styles.item} onClick={onOpenPackages} title="扩展包">
            <PackageIcon size={16} className={styles.icon} />
            <span className={styles.label}>扩展包</span>
          </button>
        </div>
      </div>
    </nav>
  )
}
