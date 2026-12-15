/** What a reference card shows on hover. */
export type RefPreview = {
  title: string
  state: 'open' | 'closed'
  author: string
  isPull: boolean
  merged: boolean
  draft: boolean
}

import { fileUrl, forgeHost, hostedRef } from '../../lib/forge'

/** How markdown links reach the app: the renderer itself never fetches or navigates. */
export type MarkdownLinks = {
  /** The repo's slug the text belongs to: `#12` and relative links resolve against it. */
  repo: string | null
  /** The branch or commit relative file links point at. */
  head?: string
  /** The URL the page loads a picture from (gitd's proxy), or null to show the alt text. */
  image: (url: string) => string | null
  onRef?: (repo: string | null, number: number) => void
  onCommit?: (repo: string | null, sha: string) => void
  preview?: (repo: string | null, number: number) => Promise<RefPreview | null>
}

const SAFE = /^(https?:|mailto:)/i

/** An absolute URL for `url` written in `repo`'s text, or null when it may not be followed. */
export function resolveHref(url: string, links: Pick<MarkdownLinks, 'repo' | 'head'>, raw = false): string | null {
  const u = url.trim()
  if (u.startsWith('#')) return u
  if (SAFE.test(u)) return u
  if (/^[a-z][a-z\d+.-]*:/i.test(u) || u.startsWith('//')) return null
  if (u.startsWith('./') && raw) return u
  if (!links.repo) return null
  // Forgejo writes its attachments as paths on the host
  const host = forgeHost(links.repo)
  if (host && u.startsWith('/')) return `https://${host}${u}`
  return fileUrl(links.repo, links.head ?? 'HEAD', u.replace(/^\.?\//, ''), raw)
}

/** A link to a PR or issue on the text's host opens in the PR view like a `#12` reference. */
export const prRef = (url: string, repo: string | null) => hostedRef(url, repo)

/** `https://github.com/user-attachments/assets/<id>` alone on a line: a picture or a video. */
export const isAttachment = (url: string) => /^https:\/\/github\.com\/user-attachments\/assets\/[\w-]+$/.test(url)
