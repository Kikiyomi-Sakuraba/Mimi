export function openFiles(panes, last, files, prefs) {
  if (!files.length || !panes.length) return
  const idle = (p) => !p.running && !p.pendingPlay && !p.deferred && p.q.every((t) => t.sample)
  const p =
    (prefs.openTarget === 'last'
      ? panes.find((p) => p.index === last)
      : prefs.openTarget === 'empty'
        ? panes.find(idle)
        : null) || panes[0]
  const mode = prefs.openMode
  const play = mode !== 'append' && mode !== 'next'
  if (mode === 'replace' || idle(p)) {
    p.q = []
    p.collection = null
  }
  const empty = !p.q.length
  const at = mode === 'next' && !empty ? p.i + 1 : p.q.length
  p.q.splice(at, 0, ...files.map((f, i) => ({ ...f, art: (at + i) % 8 })))
  if (play || empty) p.load(at, play)
  else p.rows()
  p.readMetadata()
  return p
}
