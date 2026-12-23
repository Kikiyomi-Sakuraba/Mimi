const { biliPage } = require('./site.cjs')
function seconds(raw) {
  if (!raw) return 0
  const token = /^(?:(\d+)h)?(?:(\d+)m)?(?:(\d+(?:\.\d+)?)s?)?$/i.exec(raw)
  const n = token ? 3600 * Number(token[1] || 0) + 60 * Number(token[2] || 0) + Number(token[3] || 0) : 0
  return Number.isFinite(n) && n < 1e7 ? n : 0
}
function watch(u, web, name) {
  const q = u.searchParams
  const start = seconds(
    q.get('t') || q.get('start') || q.get('from') || new URLSearchParams(u.hash.slice(1)).get('t'),
  )
  const end = seconds(q.get('end'))
  const clip = { start, end: end > start ? end : 0, tail: 0 }
  return start || clip.end ? { web, name, clip } : { web, name }
}
// The URL is a page identifier, never a media URL. Discard tracking and playlist parameters.
function page(text) {
  try {
    const u = new URL(text)
    if (u.protocol !== 'https:' || u.username || u.password || u.port) return
    const h = u.hostname,
      p = u.pathname
    if (['www.bilibili.com', 'bilibili.com', 'm.bilibili.com'].includes(h)) {
      const { id: bv, part } = biliPage(u) || {}
      if (bv)
        return watch(
          u,
          'https://www.bilibili.com/video/' + bv + '/' + (part === '1' ? '' : '?p=' + part),
          'Bilibili · ' + bv + (part === '1' ? '' : ' P' + part),
        )
      return
    }
    let id
    if (['www.youtube.com', 'youtube.com', 'm.youtube.com', 'music.youtube.com'].includes(h))
      id = p === '/watch' ? u.searchParams.get('v') : p.match(/^\/(?:shorts|live)\/([\w-]+)\/?$/)?.[1]
    if (h === 'youtu.be') id = p.slice(1)
    if (typeof id === 'string' && /^[\w-]{11}$/.test(id))
      return watch(u, 'https://www.youtube.com/watch?v=' + id, 'YouTube · ' + id)
    if (['www.nicovideo.jp', 'nicovideo.jp', 'sp.nicovideo.jp', 'nico.ms'].includes(h)) {
      id = h === 'nico.ms' ? p.slice(1) : p.match(/^\/watch\/([^/]+)\/?$/)?.[1]
      if (typeof id === 'string' && /^(?:sm|so|nm)?\d{1,15}$/.test(id))
        return watch(u, 'https://www.nicovideo.jp/watch/' + id, 'ニコニコ · ' + id)
    }
  } catch {}
}
function entry(t) {
  const fields = {}
  if (typeof t.alias === 'string' && t.alias.trim()) fields.alias = t.alias.trim().slice(0, 200)
  if (t.clip) {
    const { start, end, tail } = t.clip
    const fades = {}
    for (const k of ['fadeIn', 'fadeOut'])
      if (Number.isFinite(t.clip[k]) && t.clip[k] > 0) fades[k] = Math.min(30, t.clip[k])
    if (
      [start, end, tail].every((x) => Number.isFinite(x) && x >= 0) &&
      (start || end || tail || fades.fadeIn || fades.fadeOut) &&
      !(end && tail)
    )
      fields.clip = { start, end, tail, ...fades }
  }
  if (t.web) {
    const link = page(t.web)
    if (!link) throw Error('Invalid page')
    if (typeof t.name === 'string' && t.name.trim()) link.name = t.name.trim().slice(0, 200)
    if (Number.isFinite(t.sec) && t.sec > 0) link.sec = t.sec
    return { ...link, ...fields }
  }
  return fields
}
module.exports = { entry, page }
