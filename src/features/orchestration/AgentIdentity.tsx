import type { OrchestrationRun } from '@/shared/api/orchestration'
import { AgentMascot } from '@/shared/components/AgentMascot'
import styles from './AgentIdentity.module.css'

export function AgentIdentity({ runs }: { runs: OrchestrationRun[] }) {
  const tasks = runs.flatMap((run) => run.tasks)
  const working = tasks.filter(
    ({ status }) => status === 'queued' || status === 'running' || status === 'cancelling',
  ).length
  const finished = tasks.length > 0 && tasks.every(({ status }) => status === 'succeeded')
  const attention = tasks.some(({ status }) => status === 'failed' || status === 'interrupted')
  const idle = attention ? '有任务需核验' : finished ? '任务已完成' : '就绪'
  return (
    <header className={styles.identity}>
      <div className={styles.profile}>
        <AgentMascot variant="small" />
        <h2>主助手</h2>
      </div>
      <p data-working={working > 0} data-attention={!working && attention} role="status">
        <span aria-hidden="true" />
        {working > 0 ? `${working} 项后台任务` : idle}
      </p>
    </header>
  )
}
