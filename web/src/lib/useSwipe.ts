import { useRef } from 'react'
import type { TouchEvent } from 'react'

type Options = {
  onRight?: () => void
  onLeft?: () => void
  /** Only start a swipe this close to the left edge (px), so the content keeps its own horizontal scroll. */
  edge?: number
}

const MIN = 60

export function useSwipe({ onRight, onLeft, edge }: Options) {
  const start = useRef<{ x: number; y: number } | null>(null)
  return {
    onTouchStartCapture(e: TouchEvent) {
      const t = e.touches[0]
      const left = e.currentTarget.getBoundingClientRect().left
      start.current = e.touches.length === 1 && (edge === undefined || t.clientX - left <= edge) ? { x: t.clientX, y: t.clientY } : null
    },
    onTouchEndCapture(e: TouchEvent) {
      const s = start.current
      start.current = null
      if (!s) return
      const t = e.changedTouches[0]
      const dx = t.clientX - s.x
      if (Math.abs(dx) < MIN || Math.abs(t.clientY - s.y) > Math.abs(dx) / 2) return
      if (dx > 0) onRight?.()
      else onLeft?.()
    },
  }
}
