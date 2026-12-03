import { basename } from '@/shared/utils/path'
import { useAppStore } from '@/store/app.store'
import { AgentMascot } from '@/shared/components/AgentMascot'
import { useAgentDraftStore } from './agentDraft.store'
import { useAgentChats } from './useAgentChatData'
import styles from './AgentHistory.module.css'

export function AgentHistory() {
  const { data, error, loading, reload } = useAgentChats()
  const activeChat = useAppStore((s) =>
    s.agentChatOpen && !s.orchestrationOpen ? s.agentChatId : null,
  )
  const selectChat = useAppStore((s) => s.selectAgentChat)
  const drafts = useAgentDraftStore((s) => s.drafts)
  const saved = new Set(data.map((chat) => chat.id))
  const items = [
    ...Object.entries(drafts)
      .filter(([id, draft]) => draft.text?.trim() && !saved.has(id))
      .map(([id, draft]) => ({ id, title: '未发送草稿', workspace: draft.workspace ?? null })),
    ...data,
  ]
  return (
    <section className={styles.section} aria-label="编排会话">
      <h2>编排会话</h2>
      {error && (
        <button type="button" onClick={() => void reload()} title={error}>
          重载对话
        </button>
      )}
      {!loading && !error && !items.length && <p>暂无编排会话</p>}
      <ul>
        {items.map((chat) => (
          <li key={chat.id}>
            <button
              type="button"
              aria-current={chat.id === activeChat ? 'page' : undefined}
              title={chat.workspace ? `${chat.title} · ${basename(chat.workspace)}` : chat.title}
              onClick={() => selectChat(chat.id, chat.workspace)}
            >
              <AgentMascot variant="small" />
              <span>{chat.title}</span>
            </button>
          </li>
        ))}
      </ul>
    </section>
  )
}
