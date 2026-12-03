import { useId, useRef, useState } from 'react'
import { useMinWidth } from '@/shared/hooks/useMinWidth'
import { useAppStore } from '@/store/app.store'
import { AgentChatHeader } from './AgentChatHeader'
import { AgentComposer } from './AgentComposer'
import { AgentProgress } from './AgentProgress'
import { AgentTimeline } from './AgentTimeline'
import { useAgentDraftStore } from './agentDraft.store'
import { useAgentTurns } from './useAgentChatData'
import { useAgentSubmission } from './useAgentSubmission'
import { useRunActions } from './useRunActions'
import { useRuns } from './useRuns'
import styles from './AgentChat.module.css'
import actions from './Actions.module.css'

export function AgentChatView({ chatId }: { chatId: string }) {
  const workspace = useAppStore((s) => s.agentWorkspace)
  const sidebarOpen = useAppStore((s) => s.sidebarOpen)
  const [progress, setProgress] = useState<boolean | null>(null)
  const target = useAgentDraftStore((s) => s.drafts[chatId]?.target)
  const updateDraft = useAgentDraftStore((s) => s.update)
  const progressId = useId()
  const input = useRef<HTMLTextAreaElement>(null)
  const turns = useAgentTurns(chatId)
  const runs = useRuns(chatId, 'conversation')
  const mutations = useRunActions(runs.accept)
  const composer = useAgentSubmission(chatId, workspace, turns.reload)
  const bound = composer.confirmed || turns.data.length > 0
  const busy = isAwaitingTurn(turns)
  const loadingError = turns.error ?? runs.error
  const error = composer.error ?? mutations.error ?? loadingError
  const main = useRef<HTMLElement>(null)
  const wide = useMinWidth(main, 740)
  const progressOpen = progress ?? (wide && runs.runs.length > 0)

  function choose(text: string) {
    composer.setDraft([composer.draft, text].filter(Boolean).join('\n'))
    input.current?.focus()
  }

  function chooseTask(task: { id: number; title: string }) {
    updateDraft(chatId, { target: task })
    input.current?.focus()
  }

  function chooseWorkspace(cwd: string) {
    const app = useAppStore.getState()
    if (app.agentChatId !== chatId || !app.agentChatOpen || app.orchestrationOpen) return
    if (cwd !== workspace && bound) {
      app.selectAgentChat(crypto.randomUUID(), cwd)
      return
    }
    app.setAgentWorkspace(chatId, cwd)
    updateDraft(chatId, { workspace: cwd })
    input.current?.focus()
  }

  async function submit() {
    if (await composer.submit(target?.id)) {
      if (useAgentDraftStore.getState().drafts[chatId]?.target === target)
        updateDraft(chatId, { target: null })
    }
  }

  return (
    <main ref={main} className={styles.main} data-sidebar-open={sidebarOpen}>
      <AgentChatHeader
        title={turns.data[0]?.message}
        progressId={progressId}
        progressOpen={progressOpen}
        onToggleProgress={() => setProgress(!progressOpen)}
      />
      <div className={styles.body}>
        <div className={styles.column}>
          <AgentChatError
            error={error}
            loadingError={loadingError}
            reload={() => {
              void turns.reload()
              runs.reload()
            }}
          />
          <AgentTimeline
            chatId={chatId}
            turns={turns.data}
            runs={runs.runs}
            workspace={workspace}
            loading={turns.loading}
            onChoose={choose}
            onContinue={chooseTask}
            execute={mutations.execute}
            pending={mutations.pending}
          />
          <AgentComposer
            input={input}
            draft={composer.draft}
            setDraft={composer.setDraft}
            workspace={workspace}
            workspaceBound={bound}
            onChooseWorkspace={chooseWorkspace}
            blocked={busy || composer.sending}
            submit={() => void submit()}
            targetTitle={target?.title}
            clearTarget={() => updateDraft(chatId, { target: null })}
          />
        </div>
        <AgentProgress chatId={chatId} id={progressId} open={progressOpen} runs={runs.runs} />
      </div>
    </main>
  )
}

function isAwaitingTurn(turns: ReturnType<typeof useAgentTurns>) {
  return (
    turns.loading ||
    turns.data.at(-1)?.state === 'planning' ||
    (!!turns.error && !turns.data.length)
  )
}

function AgentChatError({
  error,
  loadingError,
  reload,
}: {
  error: string | null
  loadingError: string | null
  reload: () => void
}) {
  if (!error) return null
  return (
    <div className={actions.notice} role="alert">
      {error}
      {loadingError && (
        <button type="button" className={actions.button} onClick={reload}>
          重新加载
        </button>
      )}
    </div>
  )
}
