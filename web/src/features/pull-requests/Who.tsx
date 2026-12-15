import { Avatar } from '../../ui/Avatar/Avatar'

/**
 * A login's avatar: a GitHub login's noreply address is what the opt-in avatar fetch knows. A
 * Forgejo login is no GitHub account, so it keeps its initials.
 */
export function Who({ login, size = 20, github = true }: { login: string; size?: number; github?: boolean }) {
  return <Avatar name={login} email={github ? `${login}@users.noreply.github.com` : ''} size={size} />
}
