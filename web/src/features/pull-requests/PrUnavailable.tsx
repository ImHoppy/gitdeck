import type { ReactNode } from 'react'
import { Icon } from '../../ui/Icon/Icon'
import { IconButton } from '../../ui/IconButton/IconButton'
import styles from './PullRequests.module.css'
import type { PrAvailability } from './usePrStatus'

/** Why the PR view is empty, and what to do on the host. Gitdeck never asks for a login itself. */
export function PrUnavailable({ availability, lead, onBack }: { availability: PrAvailability; lead?: ReactNode; onBack?: () => void }) {
  const { status, repos, ready } = availability
  let text: ReactNode
  const forgejo = status?.forgejo ?? []
  const failed = forgejo.find((f) => f.kind === 'failed')
  if (!status) text = 'Asking gitd…'
  else if (!status.enabled) text = 'Pull requests are off. Turn them on in Settings → GitHub.'
  else if (ready && repos.length === 0) text = 'No repo of this workspace has a remote on GitHub or on a Forgejo host fj is logged in to.'
  else if (ready) text = undefined
  else if (failed?.kind === 'failed') text = <>{failed.host}: {failed.message}. Run <code>fj -H {failed.host} auth login</code> on the host.</>
  else if (status.gh?.kind === 'missing') text = <>The GitHub CLI isn't installed on the host. Install <code>gh</code>, then run <code>gh auth login</code> there. For a Forgejo host, run <code>fj -H &lt;host&gt; auth login</code>.</>
  else if (status.gh?.kind === 'loggedOut') text = <>gh is not logged in. Run <code>gh auth login</code> on the host.</>
  else if (status.gh?.kind === 'failed') text = status.gh.message
  return (
    <div className={styles.view}>
      {(lead || onBack) && (
        <div className={styles.toolbar}>
          {lead}
          {onBack && (
            <IconButton title="Back to the repositories" onClick={onBack}>
              <Icon name="folder" /> Repos
            </IconButton>
          )}
        </div>
      )}
      <div className={styles.unavailable}>
        <p>{text}</p>
        {status?.enabled && <IconButton title="Check gh and fj again" onClick={availability.recheck}>Check again</IconButton>}
      </div>
    </div>
  )
}
