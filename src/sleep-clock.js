export const maxSleepMinutes = 720

export function sleepPresets(prefs) {
  const defaults = [15, 30, 45, 60, 90]
  const valid = (n) => Number.isInteger(n) && n >= 1 && n <= maxSleepMinutes
  const old = prefs.sleepMinutes
  const last = Number.isInteger(old) && old > 0 && old <= 1440 ? Math.min(old, maxSleepMinutes) : 30
  const stored = prefs.sleepPresets
  if (!Array.isArray(stored) || stored.length !== defaults.length) {
    // Keep a custom duration from 0.9.5 available in the last slot.
    if (!defaults.includes(last)) defaults[4] = last
    return { minutes: defaults, selected: defaults.indexOf(last) }
  }
  const minutes = defaults.map((fallback, i) => (valid(stored[i]) ? stored[i] : fallback))
  const index = prefs.sleepPresetIndex
  const selected =
    Number.isInteger(index) && index >= 0 && index < minutes.length
      ? index
      : minutes.includes(last)
        ? minutes.indexOf(last)
        : 1
  return { minutes, selected }
}

// A wall-clock deadline survives pauses, background timer throttling and PC sleep.
// Only the selected duration/fade settings are persisted, never the deadline.
export function sleepClock({ now = Date.now, level, stop, reset, change, render }) {
  let deadline = 0,
    start = 0,
    fadeMs = 0,
    lastLevel = 1,
    tick
  function clear() {
    clearTimeout(tick)
    start = deadline = fadeMs = 0
    lastLevel = 1
    change(0)
    render(null)
  }
  function check() {
    clearTimeout(tick)
    if (!deadline) return
    const ms = deadline - now()
    if (ms <= 0) {
      clear()
      try {
        level(0)
        stop()
      } finally {
        reset()
      }
      return
    }
    const gain = fadeMs ? Math.min(1, ms / fadeMs) : 1
    if (gain !== lastLevel) {
      level(gain)
      lastLevel = gain
    }
    render({ deadline, seconds: Math.ceil(ms / 1000), fraction: Math.min(1, ms / (deadline - start)) })
    const untilBoundary = ((ms - 1) % 1000) + 1
    tick = setTimeout(check, Math.min(untilBoundary, ms <= fadeMs ? 100 : ms - fadeMs))
  }
  return {
    get deadline() {
      return deadline
    },
    check,
    start(minutes, fadeSeconds) {
      if (
        !Number.isInteger(minutes) ||
        minutes < 1 ||
        minutes > maxSleepMinutes ||
        !Number.isInteger(fadeSeconds) ||
        fadeSeconds < 0 ||
        fadeSeconds > Math.min(300, 60 * minutes)
      )
        return false
      start = now()
      deadline = start + minutes * 60000
      fadeMs = fadeSeconds * 1000
      change(deadline)
      check()
      return true
    },
    extend() {
      if (!deadline) return
      if (deadline <= now()) return check()
      deadline += 600000
      change(deadline)
      check()
    },
    cancel() {
      if (!deadline) return
      if (deadline <= now()) return check()
      clear()
      reset()
    },
  }
}
