import { useCallback, useEffect, useState } from 'react'
import type { GithubRepoLink, PrStatus } from '../../protocol/github'
import { gitd } from '../../protocol/client'

export type PrAvailability = {
  status: PrStatus | null
  /** The setting on and a login (gh, or fj on a Forgejo host): the PR UI shows. */
  ready: boolean
  login: string | null
  /** The workspace repos that have a GitHub or Forgejo remote. */
  repos: GithubRepoLink[]
  recheck: () => void
}

const usable = (s: PrStatus) => s.enabled && (s.gh?.kind === 'ready' || !!s.forgejo?.some((f) => f.kind === 'ready'))

/**
 * Whether the PR view can work here. `key` changes (the setting toggled, another workspace)
 * ask again.
 */
export function usePrStatus(key: unknown): PrAvailability {
  const [status, setStatus] = useState<PrStatus | null>(null)
  const [repos, setRepos] = useState<GithubRepoLink[]>([])

  const load = useCallback((recheck: boolean) => {
    gitd.call<PrStatus>('pr.status', { recheck }).then(
      (s) => {
        setStatus(s)
        if (!usable(s)) return setRepos([])
        gitd.call<GithubRepoLink[]>('pr.repos', { recheck }).then(setRepos, () => setRepos([]))
      },
      () => setStatus(null),
    )
  }, [])

  useEffect(() => load(false), [load, key])

  const forgejo = status?.forgejo?.find((f) => f.kind === 'ready')
  const login = status?.gh?.kind === 'ready' ? status.gh.login : forgejo?.kind === 'ready' ? forgejo.login : null
  return { status, ready: !!status && usable(status), login, repos, recheck: () => load(true) }
}
