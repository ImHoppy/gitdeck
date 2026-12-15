const norm = (p: string) => p.replaceAll('\\', '/').replace(/\/+$/, '').toLowerCase()

/** Same folder, whatever the slashes or case (paths come from git and from Windows dialogs). */
export const samePath = (a: string, b: string) => norm(a) === norm(b)
