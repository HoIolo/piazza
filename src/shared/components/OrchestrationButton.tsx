import { Workflow } from 'lucide-react'
import { useAppStore } from '@/store/app.store'

export function OrchestrationButton({
  className,
  labelClassName,
  iconClassName,
}: {
  className: string
  labelClassName?: string
  iconClassName?: string
}) {
  const expanded = useAppStore((s) => s.orchestrationOpen)
  const toggle = useAppStore((s) => s.toggleOrchestration)

  return (
    <button type="button" className={className} aria-expanded={expanded} onClick={toggle}>
      <Workflow size={16} className={iconClassName} aria-hidden="true" />
      <span className={labelClassName}>任务工作台</span>
    </button>
  )
}
