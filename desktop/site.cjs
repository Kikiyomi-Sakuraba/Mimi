// Shared by the local importer, the tab monitor and the content script.
function biliPage(url) {
  const id = url.pathname.match(
    /^\/(?:[a-z]{2,3}(?:-[a-zA-Z]{2,4})?\/)?video\/(BV[a-zA-Z0-9]{10})\/?$/,
  )?.[1]
  const part = url.searchParams.get('p') ?? '1'
  if (!id || !/^[1-9]\d{0,4}$/.test(part) || url.searchParams.getAll('p').length > 1) return
  return { id, part }
}
function same(url, web) {
  if (!url || !web) return false
  try {
    const u = new URL(url),
      w = new URL(web)
    if (u.origin !== w.origin || u.username || u.password) return false
    if (w.hostname === 'www.bilibili.com') {
      const a = biliPage(u),
        b = biliPage(w)
      return !!a && !!b && a.id === b.id && a.part === b.part
    }
    return (
      u.pathname.replace(/\/$/, '') === w.pathname.replace(/\/$/, '') &&
      u.searchParams.get('v') === w.searchParams.get('v')
    )
  } catch {
    return false
  }
}
module.exports = { biliPage, same }
