/** `navigator.clipboard` only exists in secure contexts; over plain http the old copy command still works. */
export function copyText(text: string) {
  if (navigator.clipboard) {
    void navigator.clipboard.writeText(text).catch(() => fallback(text))
    return
  }
  fallback(text)
}

function fallback(text: string) {
  const area = document.createElement('textarea')
  area.value = text
  area.style.position = 'fixed'
  area.style.opacity = '0'
  document.body.appendChild(area)
  area.select()
  document.execCommand('copy')
  area.remove()
}
