import type { RefObject } from 'react'
import { ArrowUp, ShieldCheck, X } from 'lucide-react'
import { ModelPicker } from '@/shared/components/ModelPicker'
import { useAutoResize } from '@/shared/hooks/useAutoResize'
import { useImeGuard } from '@/shared/hooks/useImeGuard'
import { useAppStore } from '@/store/app.store'
import { useChatStore } from '@/store/chat'
import { isPlaceholderModel } from '@/store/chat/modelFallback'
import { AgentWorkspacePicker } from './AgentWorkspacePicker'
import styles from './AgentComposer.module.css'

function workspaceHint(bound: boolean, workspace: string | null) {
  if (bound) return '隔离执行'
  return workspace ? '首条消息发出后绑定目录' : '选好目录后即可发送'
}

export function AgentComposer({
  input,
  draft,
  setDraft,
  workspace,
  workspaceBound,
  onChooseWorkspace,
  blocked,
  submit,
  targetTitle,
  clearTarget,
}: {
  input: RefObject<HTMLTextAreaElement | null>
  draft: string
  setDraft: (value: string) => void
  workspace: string | null
  workspaceBound: boolean
  onChooseWorkspace: (cwd: string) => void
  blocked: boolean
  submit: () => void
  targetTitle?: string
  clearTarget: () => void
}) {
  const ime = useImeGuard()
  const openSettings = useAppStore((s) => s.openSettings)
  const model = useChatStore((s) => s.session?.model ?? s.lastModel)
  const modelMissing = isPlaceholderModel(model)
  const canSend = !blocked && !!workspace && !modelMissing && !!draft.trim()
  useAutoResize(input, draft, Math.floor(window.innerHeight * 0.25))

  return (
    <form
      className={styles.composer}
      onSubmit={(event) => {
        event.preventDefault()
        if (canSend) submit()
      }}
    >
      <AgentWorkspacePicker
        workspace={workspace}
        bound={workspaceBound}
        disabled={blocked && !workspaceBound}
        onChoose={onChooseWorkspace}
      />
      {targetTitle && (
        <div className={styles.target}>
          <span title={targetTitle}>继续 {targetTitle}</span>
          <button
            type="button"
            aria-label="取消指定任务"
            title="取消指定任务"
            onClick={clearTarget}
          >
            <X size={14} aria-hidden="true" />
          </button>
        </div>
      )}
      <textarea
        ref={input}
        aria-label="给主助手发消息"
        placeholder={targetTitle ? '给当前任务补充要求' : '描述你想交给助手的任务…'}
        value={draft}
        maxLength={4000}
        rows={2}
        onChange={(event) => setDraft(event.target.value)}
        onKeyDown={(event) => {
          if (event.key !== 'Enter' || event.shiftKey || ime.isComposing(event)) return
          event.preventDefault()
          if (canSend) submit()
        }}
        {...ime.bind}
      />
      <div className={styles.toolbar}>
        <span className={styles.context}>
          {workspaceBound ? <ShieldCheck size={14} aria-hidden="true" /> : null}
          {workspaceHint(workspaceBound, workspace)}
        </span>
        <div className={styles.tools}>
          {modelMissing ? (
            <button type="button" onClick={() => openSettings('models')}>
              设置模型
            </button>
          ) : (
            <ModelPicker />
          )}
          <button type="submit" className={styles.send} aria-label="发送" disabled={!canSend}>
            <ArrowUp size={18} aria-hidden="true" />
          </button>
        </div>
      </div>
    </form>
  )
}
