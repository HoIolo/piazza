import { useEffect, useId, useLayoutEffect, useRef, useState } from 'react'

export function useWorkspaceMenu(disabled: boolean) {
  const root = useRef<HTMLDivElement>(null)
  const trigger = useRef<HTMLButtonElement>(null)
  const [expanded, setExpanded] = useState(false)
  const [room, setRoom] = useState<number>()
  const id = useId()
  const open = expanded && !disabled

  useLayoutEffect(() => {
    const anchor = root.current
    if (!open || !anchor) return
    const resize = () => setRoom(Math.floor(anchor.getBoundingClientRect().top))
    const composer = anchor.closest('form')
    const observer = new ResizeObserver(resize)
    if (composer) observer.observe(composer)
    resize()
    window.addEventListener('resize', resize)
    return () => {
      observer.disconnect()
      window.removeEventListener('resize', resize)
    }
  }, [open])

  useEffect(() => {
    if (!open) return
    const dismiss = (event: PointerEvent) => {
      if (event.target instanceof Node && !root.current?.contains(event.target)) setExpanded(false)
    }
    document.addEventListener('pointerdown', dismiss)
    return () => document.removeEventListener('pointerdown', dismiss)
  }, [open])

  return { root, trigger, open, room, id, setExpanded }
}
