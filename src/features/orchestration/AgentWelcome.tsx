import { ArrowUpRight, FolderTree, Hammer } from 'lucide-react'
import { AgentMascot } from '@/shared/components/AgentMascot'
import type { Choose } from './AgentExchange'
import styles from './AgentWelcome.module.css'

const starters = [
  {
    Icon: FolderTree,
    label: '读懂项目结构',
    prompt: '请梳理当前项目的目录、主要模块和运行入口，给我一份简短的导览。',
  },
  {
    Icon: Hammer,
    label: '修复项目问题',
    prompt: '请检查当前项目，修复能确认的问题，并运行相关测试。',
  },
]

export function AgentWelcome({ loading, onChoose }: { loading: boolean; onChoose: Choose }) {
  if (loading) {
    return (
      <div className={styles.welcome} role="status">
        <p>正在读取对话…</p>
      </div>
    )
  }

  return (
    <div className={styles.welcome}>
      <div className={styles.scene}>
        <AgentMascot />
      </div>
      <h1>想完成什么任务？</h1>
      <p>交给主助手检查项目、修改代码，或在后台运行测试。</p>
      <div className={styles.starters} aria-label="对话建议">
        {starters.map(({ Icon, label, prompt }) => (
          <button type="button" key={label} title="填入输入框" onClick={() => onChoose(prompt)}>
            <Icon size={16} aria-hidden="true" />
            {label}
            <ArrowUpRight size={14} aria-hidden="true" />
          </button>
        ))}
      </div>
    </div>
  )
}
