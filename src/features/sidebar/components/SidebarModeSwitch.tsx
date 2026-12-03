import { AgentMascot } from '@/shared/components/AgentMascot'
import { useAppStore } from '@/store/app.store'
import styles from './SidebarModeSwitch.module.css'

export function SidebarModeSwitch({ backgroundActive }: { backgroundActive: boolean }) {
  const orchestration = useAppStore((s) => s.agentChatOpen)
  const switchMode = useAppStore((s) => s.switchChatMode)

  return (
    <div className={styles.switcher} role="group" aria-label="切换工作模式">
      <button type="button" aria-pressed={!orchestration} onClick={() => switchMode('development')}>
        开发会话
      </button>
      <button
        type="button"
        aria-pressed={orchestration}
        aria-description={backgroundActive ? '有后台任务正在执行' : undefined}
        onClick={() => switchMode('orchestration')}
      >
        <AgentMascot variant="small" />
        任务编排
        {backgroundActive && <span className={styles.dot} aria-hidden="true" />}
      </button>
    </div>
  )
}
