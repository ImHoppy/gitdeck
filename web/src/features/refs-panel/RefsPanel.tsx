import { type MouseEvent, type ReactNode, useMemo, useState } from 'react'
import type { GitRef, Stash, Worktree } from '../../protocol/types'
import { samePath } from '../../lib/paths'
import { type RefNode, refTree } from './refTree'
import { longPress } from '../../lib/longPress'
import { Chevron } from '../../ui/Chevron/Chevron'
import styles from './RefsPanel.module.css'

export type RefTarget = { kind: 'ref'; ref: GitRef } | { kind: 'stash'; stash: Stash } | { kind: 'worktree'; worktree: Worktree }

type Props = {
  refs: GitRef[]
  defaultBranch: string | null
  stashes: Stash[]
  worktrees: Worktree[]
  /** Path of the open repo, to tell its own worktree from the others. */
  repoPath: string
  currentBranch: string | null
  aheadBehind: (ref: GitRef) => string
  onPick: (sha: string) => void
  onContext: (target: RefTarget, at: { x: number; y: number }) => void
}

export function RefsPanel({ refs, defaultBranch, stashes, worktrees, repoPath, currentBranch, aheadBehind, onPick, onContext }: Props) {
  const branches = useMemo(() => refTree(refs.filter((r) => r.kind === 'branch'), (r) => r.name === defaultBranch), [refs, defaultBranch])
  const remotes = useMemo(() => refTree(refs.filter((r) => r.kind === 'remote'), (r) => r.name.slice(r.name.indexOf('/') + 1) === defaultBranch), [refs, defaultBranch])
  const tags = useMemo(() => refTree(refs.filter((r) => r.kind === 'tag')), [refs])
  const elsewhere = useMemo(() => new Set(worktrees.filter((w) => w.branch && !samePath(w.path, repoPath)).map((w) => w.branch)), [worktrees, repoPath])

  const menu = (target: RefTarget) => (e: MouseEvent) => {
    e.preventDefault()
    onContext(target, { x: e.clientX, y: e.clientY })
  }

  const renderNodes = (nodes: RefNode[], depth: number): ReactNode =>
    nodes.map((n) =>
      n.kind === 'folder' ? (
        <Folder key={n.path} name={n.name} depth={depth} open={!!currentBranch?.startsWith(n.path)}>
          {renderNodes(n.children, depth + 1)}
        </Folder>
      ) : (
        <div
          key={`${n.ref.kind}:${n.ref.name}`}
          className={`${styles.row} ${n.ref.name === currentBranch && n.ref.kind === 'branch' ? styles.current : ''}`}
          style={{ paddingLeft: 8 + depth * 12 }}
          title={n.ref.name}
          onClick={() => onPick(n.ref.sha)}
          onContextMenu={menu({ kind: 'ref', ref: n.ref })}
          {...longPress((at) => onContext({ kind: 'ref', ref: n.ref }, at))}
        >
          {n.name}
          <span className={styles.meta}>
            {n.ref.kind === 'branch' && elsewhere.has(n.ref.name) && <span title="Checked out in another worktree">⧉ </span>}
            {aheadBehind(n.ref)}
          </span>
        </div>
      ),
    )

  return (
    <div className={styles.panel}>
      <Section title={`Branches (${refs.filter((r) => r.kind === 'branch').length})`}>{renderNodes(branches, 1)}</Section>
      <Section title="Remotes" closed>
        {renderNodes(remotes, 1)}
      </Section>
      <Section title={`Tags (${refs.filter((r) => r.kind === 'tag').length})`} closed>
        {renderNodes(tags, 1)}
      </Section>
      <Section title={`Stashes (${stashes.length})`}>
        {stashes.map((s) => (
          <div
            key={s.index}
            className={styles.row}
            style={{ paddingLeft: 20 }}
            title={s.message}
            onClick={() => onPick(s.sha)}
            onContextMenu={menu({ kind: 'stash', stash: s })}
            {...longPress((at) => onContext({ kind: 'stash', stash: s }, at))}
          >
            {s.message}
          </div>
        ))}
      </Section>
      {worktrees.length > 1 && (
        <Section title={`Worktrees (${worktrees.length})`}>
          {worktrees.map((w) => (
            <div
              key={w.path}
              className={`${styles.row} ${samePath(w.path, repoPath) ? styles.current : ''} ${w.prunable ? styles.folder : ''}`}
              style={{ paddingLeft: 20 }}
              title={`${w.path}${w.locked ? `\nlocked${w.lockReason ? `: ${w.lockReason}` : ''}` : ''}${w.prunable ? '\nfolder missing' : ''}`}
              onClick={() => onPick(w.head)}
              onContextMenu={menu({ kind: 'worktree', worktree: w })}
              {...longPress((at) => onContext({ kind: 'worktree', worktree: w }, at))}
            >
              {w.branch ?? `(${w.head.slice(0, 7)})`}
              <span className={styles.meta}>
                {w.locked ? 'locked · ' : ''}
                {w.path.replace(/[\\/]+$/, '').split(/[\\/]/).pop()}
              </span>
            </div>
          ))}
        </Section>
      )}
    </div>
  )
}

function Section({ title, closed, children }: { title: string; closed?: boolean; children: ReactNode }) {
  const [open, setOpen] = useState(!closed)
  return (
    <>
      <div className={styles.section} onClick={() => setOpen(!open)}>
        <Chevron open={open} /> {title}
      </div>
      {open && children}
    </>
  )
}

// collapsed unless it holds the checked-out branch
function Folder({ name, depth, open: initial, children }: { name: string; depth: number; open: boolean; children: ReactNode }) {
  const [open, setOpen] = useState(initial)
  return (
    <>
      <div className={`${styles.row} ${styles.folder}`} style={{ paddingLeft: depth * 12 - 4 }} onClick={() => setOpen(!open)}>
        <Chevron open={open} /> {name}/
      </div>
      {open && children}
    </>
  )
}
