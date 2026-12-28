export const peakBins = 4096

// Keep a bounded number of completed stereo envelopes (32 KiB each) outside the
// queue and undo history. The pane keeps its current envelope while displaying it.
export function waveCache(limit = 128) {
  const entries = new Map()
  const files = new WeakMap()
  function key(t) {
    if (t.id && Number.isFinite(t.size) && Number.isFinite(t.mtime))
      return JSON.stringify([t.id, t.size, t.mtime])
    // Browser files may have identical names, sizes and modification times.
    // The symbol shares peaks across copies without holding the file itself.
    if (!t.file) return
    if (!files.has(t.file)) files.set(t.file, Symbol())
    return files.get(t.file)
  }
  return {
    get(t) {
      const id = key(t)
      const data = entries.get(id)
      if (data) {
        entries.delete(id)
        entries.set(id, data)
      }
      return data
    },
    put(t, data) {
      const id = key(t)
      if (!id || !data.done) return
      entries.delete(id)
      entries.set(id, data)
      if (entries.size > limit) entries.delete(entries.keys().next().value)
    },
  }
}
