import { Card } from '@/design/primitives/Card'
import { Row } from '@/design/primitives/Row'
import { Toggle } from '@/design/primitives/Toggle'
import type { SectionProps } from './AppearanceSection'

const TITLE = '积累编码经验（RSI）'
const DESCRIPTION = '需启用内置记忆。影子模式仅在本机记录定位、修改和验证经验，不会将经验注入日常对话。'
const PAUSED = '内置记忆已关闭，RSI 暂停记录。请先在「记忆」中启用内置记忆。'

export function UtilitiesSection({ settings }: SectionProps) {
  const { loading, saving, read, update } = settings
  const enabled = settings.settings.rsiEnabled === true
  const memory = read<boolean>('memory.enabled', true) !== false
  return (
    <Card title="编码辅助">
      <Row
        title={TITLE}
        description={memory ? DESCRIPTION : PAUSED}
        control={
          <Toggle
            ariaLabel={TITLE}
            checked={enabled}
            disabled={loading || saving || (!memory && !enabled)}
            onChange={(next) => update('rsiEnabled', next)}
          />
        }
      />
    </Card>
  )
}
