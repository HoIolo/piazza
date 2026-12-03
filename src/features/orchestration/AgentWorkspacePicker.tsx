import { useState } from 'react'
import type { CSSProperties } from 'react'
import { ChevronDown, FolderOpen, FolderPlus, LockKeyhole } from 'lucide-react'
import { addProject } from '@/shared/utils/addProject'
import { basename } from '@/shared/utils/path'
import { useProjectsStore } from '@/store/projects.store'
import { useWorkspaceMenu } from './useWorkspaceMenu'
import styles from './AgentWorkspacePicker.module.css'

function pickerLabel(bound: boolean, workspace: string | null) {
  if (bound) return '换目录新建对话'
  return workspace ? '更换工作目录' : '选择工作目录'
}

export function AgentWorkspacePicker({
  workspace,
  bound,
  disabled,
  onChoose,
}: {
  workspace: string | null
  bound: boolean
  disabled: boolean
  onChoose: (cwd: string) => void
}) {
  const [browsing, setBrowsing] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const locked = disabled || browsing
  const { root, trigger, open, room, id, setExpanded } = useWorkspaceMenu(locked)
  const select = (cwd: string) => {
    setExpanded(false)
    setError(null)
    onChoose(cwd)
  }

  async function browse() {
    setExpanded(false)
    setBrowsing(true)
    setError(null)
    try {
      await addProject(select, { defaultPath: workspace, multiple: false, onError: setError })
    } finally {
      setBrowsing(false)
    }
  }

  return (
    <div
      className={styles.workspace}
      ref={root}
      onBlur={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget)) setExpanded(false)
      }}
      onKeyDown={(event) => {
        if (event.key !== 'Escape' || !open) return
        event.preventDefault()
        setExpanded(false)
        trigger.current?.focus()
      }}
    >
      <div className={styles.row} data-empty={!workspace}>
        <span className={styles.icon}>
          {bound ? (
            <LockKeyhole size={15} aria-hidden="true" />
          ) : (
            <FolderOpen size={15} aria-hidden="true" />
          )}
        </span>
        <WorkspaceLabel workspace={workspace} bound={bound} />
        <button
          className={styles.trigger}
          ref={trigger}
          type="button"
          aria-expanded={open}
          aria-controls={id}
          disabled={locked}
          onClick={() => setExpanded(!open)}
        >
          {pickerLabel(bound, workspace)}
          <ChevronDown size={14} aria-hidden="true" />
        </button>
      </div>
      <div
        className={styles.menu}
        id={id}
        data-open={open}
        inert={!open}
        style={{ '--workspace-room': `${room ?? 0}px` } as CSSProperties}
        role="group"
        aria-label={bound ? '为新对话选择目录' : '工作目录列表'}
      >
        <p>{bound ? '原对话和后台任务留在当前目录' : '从已有项目中选择，或浏览本机目录'}</p>
        <WorkspaceOptions exclude={bound ? workspace : null} onChoose={select} />
        <button type="button" onClick={() => void browse()}>
          <FolderPlus size={15} aria-hidden="true" />
          浏览本机目录
        </button>
      </div>
      {error && (
        <p className={styles.error} role="alert">
          {error}
        </p>
      )}
    </div>
  )
}

function WorkspaceLabel({ workspace, bound }: { workspace: string | null; bound: boolean }) {
  const name = workspace ? basename(workspace) || workspace : '工作目录'
  return (
    <span className={styles.context}>
      <strong>{bound ? `已绑定 · ${name}` : name}</strong>
      <span title={workspace ?? undefined}>{workspace ?? '发送前必选'}</span>
    </span>
  )
}

function WorkspaceOptions({
  exclude,
  onChoose,
}: {
  exclude: string | null
  onChoose: (cwd: string) => void
}) {
  const projects = useProjectsStore((s) => s.projects)
  return projects
    .filter((project) => project.cwd !== exclude)
    .map((project) => (
      <button key={project.cwd} type="button" onClick={() => onChoose(project.cwd)}>
        <FolderOpen size={15} aria-hidden="true" />
        <span className={styles.context}>
          <strong>{project.name}</strong>
          <span title={project.cwd}>{project.cwd}</span>
        </span>
      </button>
    ))
}
