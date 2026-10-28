/** `crypto.randomUUID` only exists in secure contexts, and the page is plain http over the VPN. */
export function randomId(): string {
  const bytes = crypto.getRandomValues(new Uint8Array(16))
  return Array.from(bytes, (b) => b.toString(16).padStart(2, '0')).join('')
}
