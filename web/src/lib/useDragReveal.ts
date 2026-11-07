import { useEffect, useRef } from 'react'

type Options = {
  enabled: boolean
  /** Only start the drag this close to the left edge (px), so content keeps its own horizontal scroll. */
  edge: number
  /** Past the threshold, once the panel has finished sliding out of the way. */
  onCommit: () => void
}

const MIN_PX = 60
const THRESHOLD = 0.35
const DURATION = 180

function animate(el: HTMLElement, from: number, to: number, onDone?: () => void) {
  if (from === to) {
    onDone?.()
    return
  }
  const t0 = performance.now()
  const step = (now: number) => {
    const p = Math.min(1, (now - t0) / DURATION)
    const eased = 1 - (1 - p) ** 3
    const x = from + (to - from) * eased
    el.style.transform = x === 0 ? '' : `translateX(${x}px)`
    if (p < 1) requestAnimationFrame(step)
    else onDone?.()
  }
  requestAnimationFrame(step)
}

/**
 * A left-edge drag that moves the panel with the finger, like a native back gesture: dragged past
 * the threshold it slides the rest of the way and commits, short of it it springs back in place.
 * Attaches native listeners (not React's, which can't preventDefault a passive touchmove) directly
 * to the returned ref, which must sit on the panel that slides.
 */
export function useDragReveal<T extends HTMLElement>({ enabled, edge, onCommit }: Options) {
  const ref = useRef<T>(null)
  const onCommitRef = useRef(onCommit)
  onCommitRef.current = onCommit

  useEffect(() => {
    const el = ref.current
    if (!enabled || !el) return
    let start: { x: number; y: number; width: number } | null = null
    let dragging = false
    let dx = 0

    const onStart = (e: TouchEvent) => {
      if (e.touches.length !== 1) {
        start = null
        return
      }
      const t = e.touches[0]
      const left = el.getBoundingClientRect().left
      if (t.clientX - left > edge) {
        start = null
        return
      }
      start = { x: t.clientX, y: t.clientY, width: el.getBoundingClientRect().width }
      dragging = false
      dx = 0
    }
    const onMove = (e: TouchEvent) => {
      if (!start) return
      const t = e.touches[0]
      const moveX = t.clientX - start.x
      const moveY = t.clientY - start.y
      if (!dragging) {
        if (Math.abs(moveX) < 10 && Math.abs(moveY) < 10) return
        if (Math.abs(moveY) > Math.abs(moveX)) {
          start = null
          return
        }
        dragging = true
        el.style.transition = 'none'
      }
      e.preventDefault()
      dx = Math.max(0, Math.min(moveX, start.width))
      el.style.transform = dx === 0 ? '' : `translateX(${dx}px)`
    }
    const onEnd = () => {
      const s = start
      start = null
      if (!s || !dragging) {
        dragging = false
        return
      }
      dragging = false
      if (dx > MIN_PX && dx > s.width * THRESHOLD) {
        animate(el, dx, s.width, () => {
          el.style.transform = ''
          el.style.transition = ''
          onCommitRef.current()
        })
      } else {
        animate(el, dx, 0, () => {
          el.style.transition = ''
        })
      }
    }
    el.addEventListener('touchstart', onStart, { passive: true })
    el.addEventListener('touchmove', onMove, { passive: false })
    el.addEventListener('touchend', onEnd, { passive: true })
    el.addEventListener('touchcancel', onEnd, { passive: true })
    return () => {
      el.removeEventListener('touchstart', onStart)
      el.removeEventListener('touchmove', onMove)
      el.removeEventListener('touchend', onEnd)
      el.removeEventListener('touchcancel', onEnd)
    }
  }, [enabled, edge])

  return { ref }
}
