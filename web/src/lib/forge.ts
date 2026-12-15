/**
 * A hosted repo's slug as gitd names it: `owner/name` on GitHub, `host/owner/name` on a Forgejo
 * host. Web pages, references and avatars follow the host.
 */
export function forgeHost(slug: string | null | undefined): string | null {
  const parts = slug?.split('/') ?? []
  return parts.length === 3 ? parts[0] : null
}

export const onGithub = (slug: string | null | undefined) => !forgeHost(slug)

/** A PR's web page tells its host apart the same way. */
export const urlOnGithub = (url: string) => url.startsWith('https://github.com/')

export const repoUrl = (slug: string) => (forgeHost(slug) ? `https://${slug}` : `https://github.com/${slug}`)

export const commitUrl = (slug: string, sha: string) => `${repoUrl(slug)}/commit/${sha}`

/** Both hosts redirect an issue URL to the PR when the number is a PR. */
export const issueUrl = (slug: string, number: number) => `${repoUrl(slug)}/issues/${number}`

/** Forgejo reads a branch, tag or commit after `src/` and `raw/` alike. */
export function fileUrl(slug: string, ref: string, path: string, raw: boolean): string {
  if (forgeHost(slug)) return `${repoUrl(slug)}/${raw ? 'raw' : 'src'}/${ref}/${path}`
  return `${repoUrl(slug)}/${raw ? 'raw' : 'blob'}/${ref}/${path}`
}

/** `owner/name` written in a text on a Forgejo host means a repo of that same host. */
export function qualify(slug: string, context: string | null): string {
  const host = forgeHost(context)
  return host && !forgeHost(slug) ? `${host}/${slug}` : slug
}

/** A link to a PR or issue page on GitHub, or on the Forgejo host of `context`. */
export function hostedRef(url: string, context: string | null): { repo: string; number: number } | null {
  const github = /^https:\/\/github\.com\/([\w.-]+\/[\w.-]+)\/(pull|issues)\/(\d+)\/?(?:[#?].*)?$/.exec(url)
  if (github) return { repo: github[1], number: Number(github[3]) }
  const host = forgeHost(context)
  if (!host) return null
  const m = /^https:\/\/([\w.-]+)\/([\w.-]+\/[\w.-]+)\/(pulls|issues)\/(\d+)\/?(?:[#?].*)?$/.exec(url)
  return m && m[1].toLowerCase() === host ? { repo: `${host}/${m[2]}`, number: Number(m[4]) } : null
}
