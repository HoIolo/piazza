import { ChatView } from '@/features/chat'
import { AgentChatView } from '@/features/orchestration/AgentChatView'
import { TerminalPanel } from '@/features/terminal'
import { useAppStore } from '@/store/app.store'
import styles from './App.module.css'

export function MainChatStage({
  agentOpen,
  workbenchOpen,
}: {
  agentOpen: boolean
  workbenchOpen: boolean
}) {
  const chatId = useAppStore((s) => s.agentChatId)
  const standardHidden = workbenchOpen || agentOpen
  return (
    <>
      <div className={styles.chatStage} inert={standardHidden} aria-hidden={standardHidden}>
        <ChatView />
        <TerminalPanel />
      </div>
      {chatId && (
        <div
          className={styles.agentStage}
          data-open={agentOpen}
          inert={!agentOpen}
          aria-hidden={!agentOpen}
        >
          <AgentChatView key={chatId} chatId={chatId} />
        </div>
      )}
    </>
  )
}
