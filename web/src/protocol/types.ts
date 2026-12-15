export type Head =
  | { kind: 'branch'; name: string }
  | { kind: 'detached'; sha: string }
  | { kind: 'unborn'; name: string }

export type Tracking = { ahead: number | null; behind: number | null; gone: boolean }

export type StatusCounts = { staged: number; unstaged: number; untracked: number; conflicts: number }

export type Operation = 'rebase' | 'merge' | 'cherryPick' | 'revert'

export type RepoState = {
  head: Head
  headSha: string | null
  tracking: Tracking
  status: StatusCounts
  operation: Operation | null
  bisecting: boolean
}

export type RepoSnapshot = {
  id: number
  parent: number | null
  path: string
  pathInParent: string | null
  name: string
  recordedSha: string | null
  initialized: boolean
  excluded: boolean
  state: RepoState | null
  pointerDiffers: boolean
  error: string | null
  lastFetch: LastFetch | null
}

export type WorkspaceSnapshot = { name: string; repos: RepoSnapshot[]; nestedRoots: string[] }

export type SyncKind = 'fetch' | 'pull' | 'push' | 'sync'

export type RebaseAction = 'continue' | 'skip' | 'abort'

export type SyncOutcome =
  | { kind: 'done' }
  | { kind: 'upToDate' }
  | { kind: 'conflict' }
  | { kind: 'autostashConflict' }
  | { kind: 'rejected' }
  | { kind: 'authFailed' }
  | { kind: 'skipped'; reason: string }
  | { kind: 'failed'; message: string }

export type LastFetch = { at: number; outcome: SyncOutcome }

export type RepoResult = { id: number; outcome: SyncOutcome; submodulesMoved: string[] }

export type RefKind = 'branch' | 'remote' | 'tag'

export type GitRef = { sha: string; kind: RefKind; name: string; upstream: string | null }

export type HistoryInfo = { key: string; head: string | null; refs: GitRef[]; defaultBranch: string | null; count: number; hasNotes: boolean }

/** A line's lane in the row above (`start`), here (`center`) and below (`end`); null ends at this row's commit. */
export type GraphSegment = { start: number | null; center: number; end: number | null; color: number; fromNode: boolean; toNode: boolean }

export type GraphRow = { lane: number; color: number; segments: GraphSegment[] }

export type HistoryRow = {
  sha: string
  parents: string[]
  author: string
  email: string
  time: number
  subject: string
  bodyHint: string
  multiline: boolean
  notes: string
  graph: GraphRow
}

export type DiffTarget = { kind: 'worktree' } | { kind: 'index' } | { kind: 'commit'; sha: string; parent: string | null }

export type ChangeKind =
  | 'added'
  | 'modified'
  | 'deleted'
  | 'renamed'
  | 'copied'
  | 'typeChanged'
  | 'unmerged'
  | 'untracked'

export type ChangedFile = { path: string; oldPath: string | null; kind: ChangeKind }

export type BinarySizes = { old: number | null; new: number | null }
export type Patch = { text: string; diffId: string; binary: BinarySizes | null }

export type ResetMode = 'soft' | 'mixed' | 'hard'

export type RepoAction =
  | { kind: 'checkout'; branch: string }
  | { kind: 'checkoutRemote'; remoteBranch: string; local: string }
  | { kind: 'checkoutDetached'; sha: string }
  | { kind: 'createBranch'; name: string; at: string; checkout: boolean }
  | { kind: 'renameBranch'; from: string; to: string }
  | { kind: 'deleteBranch'; name: string; force: boolean }
  | { kind: 'deleteRemoteBranch'; remote: string; name: string }
  | { kind: 'merge'; rev: string; mode: 'default' | 'noFastForward' | 'squash' }
  | { kind: 'rebase'; onto: string }
  | { kind: 'cherryPick'; sha: string }
  | { kind: 'revert'; sha: string }
  | { kind: 'reset'; sha: string; mode: ResetMode }
  | { kind: 'createTag'; name: string; at: string; message: string | null }
  | { kind: 'deleteTag'; name: string }
  | { kind: 'stashPush'; message: string; untracked: boolean }
  | { kind: 'stashApply'; index: number }
  | { kind: 'stashPop'; index: number }
  | { kind: 'stashDrop'; index: number }
  | { kind: 'recordPointers'; paths: string[] }
  | { kind: 'publish'; remote: string; branch: string }
  | { kind: 'forcePush' }
  | { kind: 'pushLease'; remote: string; branch: string; expect: string }
  | { kind: 'pushTags'; remote: string }
  | { kind: 'pushTag'; remote: string; name: string }
  | { kind: 'deleteRemoteTag'; remote: string; name: string }
  | { kind: 'addRemote'; name: string; url: string }
  | { kind: 'removeRemote'; name: string }
  | { kind: 'renameRemote'; from: string; to: string }
  | { kind: 'setRemoteUrl'; name: string; url: string }
  | { kind: 'fetchRemote'; name: string }
  | { kind: 'pruneRemote'; name: string }

/** One checkout of the repository (`git worktree list`); the first is the main one. */
export type Worktree = { path: string; head: string; branch: string | null; main: boolean; locked: boolean; lockReason: string | null; prunable: boolean }

export type Stash = { index: number; sha: string; time: number; message: string }

export type CommandRecord = { program: 'git' | 'gh'; cwd: string; args: string[]; code: number; millis: number; at: number; output?: string }

export type JobUpdate = {
  id: number
  repoId: number
  title: string
  background: boolean
  from: number
  lines: string[]
  current: string
  done: SyncOutcome | null
}

export type CommitDetails = {
  sha: string
  author: string
  authorEmail: string
  authorTime: number
  committer: string
  committerEmail: string
  commitTime: number
  parents: string[]
  message: string
  notes: string
}

export type PatchOptions = { context: number; ignoreWhitespace: boolean }

export type TreeEntry = { name: string; kind: 'tree' | 'blob' | 'commit'; size: number | null }

export type FileContent = { binary: boolean; text: string }

export type BlameLine = { sha: string; author: string; time: number; summary: string; text: string }
