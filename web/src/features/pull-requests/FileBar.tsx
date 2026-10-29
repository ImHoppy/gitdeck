import { useSwipe } from '../../lib/useSwipe'
import { Chevron } from '../../ui/Chevron/Chevron'
import { Icon } from '../../ui/Icon/Icon'
import { IconButton } from '../../ui/IconButton/IconButton'
import styles from './Conversation.module.css'

type Props = {
  path: string
  index: number
  count: number
  onBack: () => void
  onStep: (delta: number) => void
}

export function FileBar({ path, index, count, onBack, onStep }: Props) {
  const slash = path.lastIndexOf('/')
  const swipe = useSwipe({
    onLeft: () => index < count - 1 && onStep(1),
    onRight: () => index > 0 && onStep(-1),
  })
  return (
    <div className={styles.fileBar} {...swipe}>
      <IconButton title="All files" onClick={onBack}>
        <Icon name="back" /> Files
      </IconButton>
      <span className={styles.fileBarPath} title={path}>
        {slash >= 0 && <span className={styles.fileBarDir}>{path.slice(0, slash + 1)}</span>}
        {path.slice(slash + 1)}
      </span>
      <IconButton title="Previous file" disabled={index <= 0} onClick={() => onStep(-1)}>
        <span className={styles.up}><Chevron open /></span>
      </IconButton>
      <span className={styles.fileBarCount}>{index + 1}/{count}</span>
      <IconButton title="Next file" disabled={index >= count - 1} onClick={() => onStep(1)}>
        <Chevron open />
      </IconButton>
    </div>
  )
}
