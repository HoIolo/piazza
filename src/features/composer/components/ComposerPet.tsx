import { memo, useEffect, useRef, useState } from 'react'
import { useReducedMotion } from '@/shared/hooks/useReducedMotion'
import { useChatStore } from '@/store/chat'
import styles from './ComposerPet.module.css'

type Action = 'rest' | 'type' | 'idle' | 'watch' | 'sleep' | 'love' | 'joy'
type Props = { home: boolean; panel: boolean; slash: boolean }

function busy() {
  const state = useChatStore.getState()
  return state.isStreaming || state.isCompacting
}

function canReact(action: Action) {
  return action === 'rest' || action === 'idle' || action === 'sleep'
}

function restMs() {
  return parseFloat(
    getComputedStyle(document.documentElement).getPropertyValue('--dur-mascot-rest'),
  )
}

export const ComposerPet = memo(function ComposerPet({ home, panel, slash }: Props) {
  const blocked = useChatStore(
    (s) => s.sessionLoading || !!s.pendingDialog || s.queue.followUp.length > 0,
  )
  const session = useChatStore((s) => s.viewKey)
  const reduced = useReducedMotion()
  const visible = !home && !blocked && !panel && !slash
  return (
    <div className={styles.perch} data-visible={visible} aria-hidden={!visible}>
      {visible && !reduced ? (
        <PlayfulPet key={session} />
      ) : (
        <span role="img" aria-label="小熊猫栗栗" className={styles.sprite} data-action="rest" />
      )}
    </div>
  )
})

function PlayfulPet() {
  const [action, setAction] = useState<Action>(() => (busy() ? 'watch' : 'rest'))
  const quiet = useRef(0)
  const hovered = useRef(false)

  useEffect(() => {
    if (action !== 'rest') return
    const timer = window.setTimeout(() => {
      quiet.current = (quiet.current + 1) % 6
      if (busy()) setAction(quiet.current % 2 ? 'idle' : 'watch')
      else setAction(quiet.current === 0 && !hovered.current ? 'sleep' : 'idle')
    }, restMs())
    return () => window.clearTimeout(timer)
  }, [action])

  useEffect(() => {
    let nextType = 0
    const cooldown = restMs() / 2
    return useChatStore.subscribe((s, prev) => {
      if (s.viewKey !== prev.viewKey) return
      const working = s.isStreaming || s.isCompacting
      if (working !== (prev.isStreaming || prev.isCompacting)) {
        quiet.current = 0
        const done = s.paused || s.error ? 'rest' : 'joy'
        setAction((a) => (a === 'love' ? a : working ? 'watch' : done))
      } else if (s.draft && s.draft !== prev.draft && performance.now() >= nextType) {
        quiet.current = 0
        nextType = performance.now() + cooldown
        setAction((a) => (canReact(a) ? 'type' : a))
      }
    })
  }, [])

  return (
    <button
      type="button"
      className={styles.pet}
      aria-label="摸摸栗栗"
      onMouseDown={(event) => event.preventDefault()}
      onMouseEnter={() => {
        hovered.current = true
        quiet.current = 0
        setAction((a) => (canReact(a) ? 'watch' : a))
      }}
      onMouseLeave={() => {
        hovered.current = false
      }}
      onClick={() => setAction('love')}
    >
      <span
        key={action}
        className={styles.sprite}
        data-action={action}
        onAnimationEnd={() => setAction('rest')}
      />
    </button>
  )
}
