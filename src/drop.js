import { page } from '../desktop/entry.cjs'

// A browser drag can offer several representations of the same link, plus a file.
// Prefer the most complete representation; don't merge unrelated drag formats.
export function uniquePages(pages) {
  const seen = new Set()
  return pages.filter((t) => {
    if (seen.has(t.web)) return false
    seen.add(t.web)
    return true
  })
}
export function droppedPages(data) {
  let best = []
  for (const type of [
    'text/uri-list',
    'text/x-moz-url-data',
    'text/x-moz-url',
    'text/plain',
    'text/html',
  ]) {
    const raw = data.getData(type).replaceAll('\0', '').trim()
    if (!raw) continue
    let values
    if (type === 'text/html') {
      // Never attach the fragment or load the thumbnail.
      const tpl = document.createElement('template')
      tpl.innerHTML = raw
      values = Array.from(tpl.content.querySelectorAll('a[href]'), (a) => {
        const href = a.getAttribute('href')
        if (/^\/watch\?/.test(href)) return 'https://www.youtube.com' + href
        if (/^\/watch\/(?:sm|so|nm)?\d+/.test(href)) return 'https://www.nicovideo.jp' + href
        return href
      })
    } else {
      const lines = raw.split(/\r\n?|\n/)
      if (type === 'text/x-moz-url') values = lines.filter((_, i) => i % 2 === 0)
      else if (type === 'text/uri-list')
        values = lines.filter((line) => !line.trimStart().startsWith('#'))
      else values = raw.split(/\s+/)
    }
    const pages = uniquePages(values.map(page).filter(Boolean))
    if (pages.length > best.length) best = pages
  }
  return best
}

// Only read the URL field. Never launch a shortcut or resolve its icon path.
export async function shortcut(file) {
  if (file.size > 65536) return
  const bytes = new Uint8Array(await file.arrayBuffer())
  const encoding =
    bytes[0] === 255 && bytes[1] === 254
      ? 'utf-16le'
      : bytes[0] === 254 && bytes[1] === 255
        ? 'utf-16be'
        : 'utf-8'
  let active = false
  for (const line of new TextDecoder(encoding).decode(bytes).split(/\r\n?|\n/)) {
    if (line.trimStart().startsWith('[')) active = /^\[InternetShortcut\]$/i.test(line.trim())
    const match = active && /^\s*URL\s*=\s*(.+)$/i.exec(line)
    if (match) return page(match[1].trim())
  }
}
