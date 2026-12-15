import { useCallback, useEffect, useMemo, useState } from 'react'
import { gitd } from '../../protocol/client'
import type { RepoSnapshot, Worktree } from '../../protocol/types'

export type WorktreeActions = ReturnType<typeof useWorktrees>

/** `git worktree list` of a repo, kept fresh with its state, and the commands that change it. */
export function useWorktrees(repoId: number) {
  const [list, setList] = useState<Worktree[] | null>(null)
  const [error, setError] = useState<string | null>(null)

  const reload = useCallback(() => {
    gitd.call<Worktree[]>('worktree.list', { id: repoId }).then(setList, (e: Error) => setError(e.message))
  }, [repoId])
  useEffect(reload, [reload])
  useEffect(() => gitd.on<RepoSnapshot>('repo-state', (r) => r.id === repoId && reload()), [repoId, reload])

  const call = useCallback(
    async (method: string, params: object = {}) => {
      setError(null)
      try {
        await gitd.call(method, { id: repoId, ...params })
        return true
      } catch (e) {
        setError((e as Error).message)
        return false
      } finally {
        reload()
      }
    },
    [repoId, reload],
  )

  return useMemo(
    () => ({
      list,
      error,
      clearError: () => setError(null),
      add: (path: string, branch: string, newBranch: boolean) => call('worktree.add', { path, branch, newBranch }),
      remove: (w: Worktree) => call('worktree.remove', { path: w.path, force: w.prunable }),
      lock: (w: Worktree, reason: string) => call('worktree.lock', { path: w.path, lock: true, reason }),
      unlock: (w: Worktree) => call('worktree.lock', { path: w.path, lock: false }),
      move: (w: Worktree, to: string) => call('worktree.move', { path: w.path, to }),
      prune: () => call('worktree.prune'),
    }),
    [list, error, call],
  )
}
