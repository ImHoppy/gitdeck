import { pickFolder } from '../../lib/pickFolder'
import type { Worktree } from '../../protocol/types'
import type { MenuItem } from '../../ui/Menu/Menu'
import type { Commands } from '../repo-actions'
import type { WorktreeActions } from './useWorktrees'

export type WorktreeOpen = {
  /** In this window, as the open repo. */
  here: (path: string) => void
  window: (path: string) => void
  reveal: (path: string) => void
}

export const worktreeLabel = (w: Worktree) => w.branch ?? `detached ${w.head.slice(0, 7)}`

/** Asks for a branch (an unknown name creates it from HEAD) and a folder, then adds the worktree. */
export async function addWorktree(cmd: Commands, wt: WorktreeActions, branches: string[], branch?: string) {
  const name =
    branch ?? (await cmd.prompt('New worktree', `Branch to check out there (existing: ${branches.slice(0, 5).join(', ')}${branches.length > 5 ? '…' : ''}; a new name creates it)`))
  if (!name) return
  const main = wt.list?.find((w) => w.main)?.path
  const suggested = main ? `${main.replace(/[\\/]+$/, '')}-${name.replace(/[^\w.-]+/g, '-')}` : ''
  const path = await cmd.prompt('New worktree', `Folder for ${name} (created)`, suggested, (current) => pickFolder(current, 'Folder for the worktree'))
  if (path) await wt.add(path, name, !branches.includes(name))
}

export async function lockWorktree(cmd: Commands, wt: WorktreeActions, w: Worktree) {
  const reason = await cmd.prompt('Lock worktree', 'Reason (optional, e.g. "on a USB drive")', '', true)
  if (reason !== null) await wt.lock(w, reason)
}

export async function removeWorktree(cmd: Commands, wt: WorktreeActions, w: Worktree) {
  const body = w.prunable ? `${w.path} no longer exists; git forgets it.` : `${w.path} is deleted; its branch stays in the repository.`
  if (await cmd.confirm('Remove worktree?', body, 'Remove')) await wt.remove(w)
}

export function worktreeMenu(w: Worktree, current: boolean, cmd: Commands, wt: WorktreeActions, open: WorktreeOpen): MenuItem[] {
  const missing = w.prunable
  const items: MenuItem[] = [
    { key: 'wt-open', label: 'Open', icon: 'repo', disabled: current || missing, onSelect: () => open.here(w.path) },
    { key: 'wt-window', label: 'Open in a new window', icon: 'popout', disabled: missing, onSelect: () => open.window(w.path) },
    { key: 'wt-reveal', label: 'Show in file explorer', icon: 'folder', disabled: missing, onSelect: () => open.reveal(w.path) },
  ]
  if (w.main) return items
  return [
    ...items,
    'separator',
    w.locked
      ? { key: 'wt-unlock', label: 'Unlock', icon: 'pin', onSelect: () => void wt.unlock(w) }
      : { key: 'wt-lock', label: 'Lock (keep it from being pruned or removed)…', icon: 'pin', onSelect: () => void lockWorktree(cmd, wt, w) },
    {
      key: 'wt-move',
      label: 'Move…',
      icon: 'folder',
      disabled: w.locked || missing || current,
      onSelect: async () => {
        const to = await cmd.prompt('Move worktree', 'New folder', w.path, (cur) => pickFolder(cur, 'New folder for the worktree'))
        if (to && to !== w.path) await wt.move(w, to)
      },
    },
    {
      key: 'wt-remove',
      label: missing ? 'Forget (its folder is gone)' : 'Remove…',
      icon: 'trash',
      danger: true,
      disabled: w.locked || current,
      onSelect: () => void removeWorktree(cmd, wt, w),
    },
  ]
}

/** Branch menu additions: open the worktree that has it checked out, or check it out in a new one. */
export function branchWorktreeMenu(branch: string, isCurrent: boolean, cmd: Commands, wt: WorktreeActions, branches: string[], open: WorktreeOpen): MenuItem[] {
  if (isCurrent || !wt.list) return []
  const holder = wt.list.find((w) => w.branch === branch)
  if (holder) return ['separator', { key: 'wt-of', label: `Open its worktree (${holder.path})`, icon: 'repo', onSelect: () => open.here(holder.path) }]
  return ['separator', { key: 'wt-new', label: 'Check out in a new worktree…', icon: 'folder', onSelect: () => void addWorktree(cmd, wt, branches, branch) }]
}
