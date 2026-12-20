import { useState } from 'react'
import { useReducedMotion } from '@/shared/hooks/useReducedMotion'
import styles from './EmptyState.module.css'

type Action = 'idle' | 'wave' | 'hop'

export function WelcomeMascot() {
  const reduced = useReducedMotion()
  if (reduced) {
    return <span className={styles.mascot} data-action="idle" role="img" aria-label="小熊猫栗栗" />
  }
  return <AnimatedPanda />
}

function AnimatedPanda() {
  const [action, setAction] = useState<Action>('idle')
  return (
    <button
      type="button"
      aria-label="和小熊猫栗栗打招呼"
      className={styles.mascot}
      data-action={action}
      onMouseEnter={() => setAction((current) => (current === 'idle' ? 'wave' : current))}
      onClick={() => setAction('hop')}
      onAnimationEnd={() => setAction('idle')}
    />
  )
}
