import { useState } from 'react'
import { IconButton } from '../ui/IconButton/IconButton'
import { Icon } from '../ui/Icon/Icon'
import styles from './AppBanner.module.css'

const DISMISSED = 'gitdeck.appBannerDismissed'

/** The Android app's WebView adds `gitdeck-app` to its user agent. */
function wanted(): boolean {
  const ua = navigator.userAgent
  if (!/Android/.test(ua) || ua.includes('gitdeck-app')) return false
  try {
    return localStorage.getItem(DISMISSED) === null
  } catch {
    return true
  }
}

export function AppBanner() {
  const [shown, setShown] = useState(wanted)
  if (!shown) return null
  const dismiss = () => {
    try {
      localStorage.setItem(DISMISSED, '1')
    } catch {
      // private mode: it comes back on the next visit
    }
    setShown(false)
  }
  return (
    <div className={styles.banner}>
      <Icon name="repo" />
      <span className={styles.text}>gitdeck has an Android app</span>
      <a className={styles.get} href="/gitdeck.apk" download onClick={dismiss}>Download</a>
      <IconButton title="Not now" onClick={dismiss}>
        <Icon name="close" size={12} />
      </IconButton>
    </div>
  )
}
