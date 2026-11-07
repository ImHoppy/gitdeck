import { useMemo, useState } from 'react'
import { parseDiff } from '../../lib/diffLines'
import { useNarrow } from '../../lib/useNarrow'
import { navBack, useNavState } from '../../lib/navState'
import { useDragReveal } from '../../lib/useDragReveal'
import { usePaneSize } from '../../lib/usePaneSize'
import { useWordDiff } from '../../lib/wordDiffSetting'
import type { DraftThread, PrDetail, ReviewThread } from '../../protocol/github'
import type { ChangedFile, DiffTarget } from '../../protocol/types'
import { DiffViewer } from '../../ui/DiffViewer/DiffViewer'
import type { MarkdownLinks } from '../../ui/Markdown/links'
import { Resizer } from '../../ui/Resizer/Resizer'
import { Spinner } from '../../ui/Spinner/Spinner'
import { FileList, ImagePreview, isImage, useDiffFiles, usePatch } from '../diff'
import styles from './Conversation.module.css'
import { FileBar } from './FileBar'
import { LineComments } from './LineComments'
import type { PendingReview } from './usePendingReview'
import { threadsAt } from './timelineEntries'
import type { ConversationActions } from './TimelineEntry'

export type LinePick = { path: string; side: 'LEFT' | 'RIGHT'; line: number }

type Props = {
  repoId: number
  detail: PrDetail
  /** `merge base...head`, as fetched with plain git. */
  target: DiffTarget
  threads: ReviewThread[]
  review: PendingReview
  links: MarkdownLinks
  actions: ConversationActions & { commentNow: (t: DraftThread) => Promise<boolean> }
  initialPath: string | null
}

/** Where a diff line sits for GitHub: deleted lines on the old side, the rest on the new side. */
function place(l: ReturnType<typeof parseDiff>[number]): { side: 'LEFT' | 'RIGHT'; line: number } | null {
  if (l.kind === 'del' && l.oldNo !== null) return { side: 'LEFT', line: l.oldNo }
  if ((l.kind === 'add' || l.kind === 'ctx') && l.newNo !== null) return { side: 'RIGHT', line: l.newNo }
  return null
}

export function FilesTab({ repoId, detail, target, threads, review, links, actions, initialPath }: Props) {
  const { files, error } = useDiffFiles(repoId, target)
  const [picked, setPicked] = useState<string | null>(initialPath)
  const file: ChangedFile | null = files?.find((f) => f.path === picked) ?? files?.[0] ?? null
  const picture = !!file && isImage(file.path)
  const patch = usePatch(repoId, target, picture ? null : file, detail.headRefOid)
  const lines = useMemo(() => (patch?.patch ? parseDiff(patch.patch.text) : []), [patch])
  const onFile = useMemo(() => (file ? threadsAt(threads, file.path) : new Map<string, ReviewThread[]>()), [threads, file])
  const pendingHere = review.pending.filter((p) => p.path === file?.path)
  const [line, setLine] = useState<LinePick | null>(null)
  const listWidth = usePaneSize('prFiles', 260, 140, 700)
  const commentsHeight = usePaneSize('prLineComments', 220, 80, 900)
  const wordDiff = useWordDiff()
  const narrow = useNarrow()
  // a history entry, so Android's Back gesture returns from a file to the list
  const fileKey = `prFile:${detail.number}`
  const [showDiff, pushShowDiff, replaceShowDiff] = useNavState(fileKey, initialPath !== null)
  // opened straight on a file there is no entry to go back to
  const toList = () => (history.state?.[fileKey] ? navBack() : replaceShowDiff(false))
  const dragReveal = useDragReveal<HTMLDivElement>({ enabled: narrow && showDiff, edge: 32, onCommit: toList })

  if (error) return <div className={styles.empty}>{error}</div>
  if (!files) return <div className={styles.empty}><Spinner /></div>
  const lineThreads = line ? (onFile.get(`${line.side}:${line.line}`) ?? []) : []
  return (
    <div className={`${styles.files} ${narrow ? styles.filesNarrow : ''} ${narrow && showDiff ? styles.diffOpen : ''}`}>
      <div className={styles.fileList} style={narrow ? undefined : { width: listWidth.size }}>
        <FileList
          files={files}
          selected={file?.path ?? null}
          mode="tree"
          onSelect={(f) => {
            setPicked(f.path)
            setLine(null)
            if (narrow && !showDiff) pushShowDiff(true)
          }}
        />
      </div>
      {!narrow && <Resizer axis="x" onDrag={listWidth.drag} onDone={listWidth.save} />}
      <div className={styles.diffSide} ref={dragReveal.ref}>
        {narrow && file && (
          <FileBar
            path={file.path}
            index={files.indexOf(file)}
            count={files.length}
            onBack={toList}
            onStep={(d) => {
              setPicked(files[files.indexOf(file) + d].path)
              setLine(null)
            }}
          />
        )}
        <div className={styles.diffBody}>
          {picture && file && <ImagePreview repoId={repoId} file={file} target={target} />}
          {patch?.error && <div className={styles.empty}>{patch.error}</div>}
          {!picture && patch?.patch && file && (
            <DiffViewer
              patch={patch.patch.text}
              path={file.path}
              wordDiff={wordDiff}
              gutter={(i) => {
                const at = place(lines[i])
                if (!at) return null
                const here = onFile.get(`${at.side}:${at.line}`) ?? []
                const mine = pendingHere.some((p) => p.side === at.side && p.line === at.line)
                const pick = () => setLine({ path: file.path, ...at })
                if (here.length || mine) {
                  const open = here.some((t) => !t.resolved)
                  return (
                    <button className={`${styles.bubble} ${open ? '' : styles.bubbleDone} ${mine ? styles.bubbleMine : ''}`} title="Show the comments on this line" onMouseDown={(e) => e.stopPropagation()} onClick={pick}>
                      {here.reduce((n, t) => n + t.comments.length, 0) || '✎'}
                    </button>
                  )
                }
                return <button className={styles.addLine} title="Comment on this line" onMouseDown={(e) => e.stopPropagation()} onClick={pick}>+</button>
              }}
            />
          )}
        </div>
        {line && (
          <>
            <Resizer axis="y" onDrag={(d) => commentsHeight.drag(-d)} onDone={commentsHeight.save} />
            <div className={styles.lineComments} style={{ height: commentsHeight.size }}>
              <LineComments line={line} threads={lineThreads} review={review} links={links} actions={actions} onClose={() => setLine(null)} />
            </div>
          </>
        )}
      </div>
    </div>
  )
}
