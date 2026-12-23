// Widths in logical (DIP) pixels. Match the main grid's 2.4% padding and responsive gap.
function paneWidth(w, n) {
  const gap = w > 1100 ? 16 : 10
  const content = w * 0.952
  if (w <= 650 && n > 1) return Math.max(300, content - 20)
  return Math.max(300, (content - gap * (n - 1)) / n)
}
function desiredWidth(pane, n) {
  const narrow = (pane * n + 10 * (n - 1)) / 0.952
  return Math.round(
    Math.max([0, 420, 651, 967][n], narrow <= 1100 ? narrow : (pane * n + 16 * (n - 1)) / 0.952),
  )
}
function placement(bounds, area, requested, frame) {
  const width = Math.min(area.width, Math.round(requested + frame))
  const x = Math.max(area.x, Math.min(bounds.x, area.x + area.width - width))
  return { ...bounds, width, x }
}
class WidthMemory {
  constructor() {
    this.count = 0
    this.mode = 'window'
    this.state = {}
    this.applied = 0
  }
  sample(width) {
    if (!this.count || !width || Math.abs(width - this.applied) <= 1) return
    if (this.mode === 'pane') this.state.pane = paneWidth(width, this.count)
    if (this.mode === 'remember') this.state[this.count] = width
    this.applied = width
  }
  switchTo(n, mode, w, saved, enabled, measured) {
    if (![1, 2, 3].includes(n)) return
    const prev = this.count
    if (!prev && saved)
      for (const k of ['pane', 1, 2, 3]) {
        if (Number.isFinite(saved[k]) && saved[k] >= 300 && saved[k] < 100000) this.state[k] = saved[k]
      }
    if (enabled) this.sample(w)
    const changeMode = prev && this.mode !== mode
    this.count = n
    this.mode = mode
    this.applied = w
    if (!enabled || mode === 'window') return
    if (changeMode) {
      if (mode === 'pane')
        this.state.pane = Number.isFinite(measured) && measured >= 300 ? measured : paneWidth(w, prev)
      if (mode === 'remember') this.state[prev] = w
    }
    if (prev === n) {
      if (changeMode && mode === 'pane' && w > desiredWidth(this.state.pane, n) + 2)
        return desiredWidth(this.state.pane, n)
      return
    }
    if (mode === 'pane') {
      this.state.pane ??= paneWidth(w, prev || n)
      return desiredWidth(this.state.pane, n)
    }
    if (mode === 'remember') {
      this.state[n] ??= prev ? desiredWidth(paneWidth(w, prev), n) : w
      return this.state[n]
    }
  }
}
module.exports = { WidthMemory, placement, paneWidth, desiredWidth }
