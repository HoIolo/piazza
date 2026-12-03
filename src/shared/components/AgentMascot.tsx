import beaver from '@/shared/assets/piazza-beaver.png'
import owl from '@/shared/assets/piazza-owl.png'
import redPanda from '@/shared/assets/piazza-red-panda.png'
import styles from './AgentMascot.module.css'

const portraits = {
  coordinator: { src: redPanda, size: 512 },
  readOnly: { src: owl, size: 160 },
  workspaceCopy: { src: beaver, size: 160 },
}

export function AgentMascot({
  variant = 'portrait',
  role = 'coordinator',
}: {
  variant?: 'avatar' | 'small' | 'portrait' | 'welcome'
  role?: keyof typeof portraits
}) {
  const { src, size } = portraits[role]
  return (
    <span className={styles.mascot} data-variant={variant} data-role={role} aria-hidden="true">
      <img src={src} alt="" width={size} height={size} draggable={false} />
    </span>
  )
}
