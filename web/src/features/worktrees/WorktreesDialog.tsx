import { samePath } from '../../lib/paths'
import { Button } from '../../ui/Button/Button'
import { IconButton } from '../../ui/IconButton/IconButton'
import { PanelDialog } from '../../ui/Panel/PanelDialog'
import { Spinner } from '../../ui/Spinner/Spinner'
import type { Commands } from '../repo-actions'
import type { WorktreeActions } from './useWorktrees'
import { addWorktree, lockWorktree, removeWorktree, type WorktreeOpen, worktreeLabel } from './worktreeMenu'

type Props = {
  /** Path of the repo open in this window. */
  current: string
  cmd: Commands
  worktrees: WorktreeActions
  branches: string[]
  open: WorktreeOpen
  onClose: () => void
}

/** `git worktree`: more checkouts of the same repository, each on its own branch. */
export function WorktreesDialog({ current, cmd, worktrees: wt, branches, open, onClose }: Props) {
  const { list, error } = wt
  return (
    <PanelDialog
      title="Worktrees"
      onClose={onClose}
      actions={
        <>
          {list?.some((w) => w.prunable) && (
            <Button title="Forget worktrees whose folder is gone (git worktree prune)" onClick={() => void wt.prune()}>
              Prune
            </Button>
          )}
          <Button title="Check out a branch in another folder" onClick={() => void addWorktree(cmd, wt, branches)}>
            + Add
          </Button>
        </>
      }
    >
      {error && <p className="empty">{error}</p>}
      {!list ? (
        <p className="empty">
          <Spinner />
        </p>
      ) : (
        list.map((w) => {
          const here = samePath(w.path, current)
          return (
            <div key={w.path} className="row">
              <span className="grow">
                <strong>{worktreeLabel(w)}</strong>
                <span className="muted" title={w.path}>
                  {w.path}
                  {w.main ? ' · main worktree' : ''}
                  {here ? ' · open here' : ''}
                  {w.locked ? ` · locked${w.lockReason ? ` (${w.lockReason})` : ''}` : ''}
                  {w.prunable ? ' · folder missing' : ''}
                </span>
              </span>
              {!w.prunable && (
                <>
                  <IconButton title="Open it in this window" disabled={here} onClick={() => open.here(w.path)}>
                    Open
                  </IconButton>
                  <IconButton title="Open it in a new window" onClick={() => open.window(w.path)}>
                    Window
                  </IconButton>
                </>
              )}
              {!w.main && (
                <>
                  <IconButton title={w.locked ? 'Allow pruning, moving and removing it again' : 'Keep it from being pruned, moved or removed'} onClick={() => void (w.locked ? wt.unlock(w) : lockWorktree(cmd, wt, w))}>
                    {w.locked ? 'Unlock' : 'Lock'}
                  </IconButton>
                  <IconButton title="Delete the worktree folder (the branch stays)" disabled={w.locked || here} onClick={() => void removeWorktree(cmd, wt, w)}>
                    Remove
                  </IconButton>
                </>
              )}
            </div>
          )
        })
      )}
    </PanelDialog>
  )
}
