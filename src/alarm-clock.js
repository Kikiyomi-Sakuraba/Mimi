// Local clock times follow the calendar, including days with a DST transition.
export const validClock = (s) => typeof s === 'string' && /^([01]\d|2[0-3]):[0-5]\d$/.test(s)
export const validDelay = (n) => Number.isInteger(n) && n >= 1 && n <= 720
export function nextAlarm(now, mode, value) {
  if (mode === 'delay') return validDelay(value) ? now + value * 60000 : null
  if (mode !== 'time' || !validClock(value)) return null
  const [h, m] = value.split(':').map(Number)
  const next = new Date(now)
  next.setHours(h, m, 0, 0)
  if (next.getTime() <= now) {
    next.setDate(next.getDate() + 1)
    next.setHours(h, m, 0, 0)
  }
  return next.getTime()
}

export function alarmPresets(prefs, mode) {
  const time = mode === 'time'
  const valid = time ? validClock : validDelay
  const defaults = time ? ['07:00', '07:30', '08:00', '08:30', '09:00'] : [30, 60, 90, 120, 180]
  const stored = prefs[mode + 's']
  const selected = prefs[mode + 'Index']
  const latest = prefs[mode]
  let values
  if (Array.isArray(stored) && stored.length === defaults.length) {
    // Every position is editable, including repeated times.
    values = defaults.map((value, i) => (valid(stored[i]) ? stored[i] : value))
  } else {
    // Keep 0.9.6's recent choices in place, then fill the two new slots.
    const old = Array.isArray(stored) ? stored.filter(valid).slice(0, 3) : []
    if (valid(latest) && !old.includes(latest)) old.push(latest)
    values = [...new Set([...old, ...defaults.slice(old.length), ...defaults])].slice(0, 5)
  }
  const index =
    Number.isInteger(selected) && selected >= 0 && selected < values.length
      ? selected
      : Math.max(0, values.indexOf(latest))
  return { values, index }
}

// Only user choices are saved. Active deadlines and snoozes live in this session.
export function alarmClock({ now = () => Date.now(), changed, fire, silence }) {
  let deadline = 0,
    ringing = false,
    handle
  function tick() {
    clearTimeout(handle)
    if (!deadline) return
    const left = deadline - now()
    if (left > 0 && !ringing) {
      handle = setTimeout(tick, Math.min(left, 1000))
      return
    }
    if (ringing) return
    ringing = true
    handle = setTimeout(stop, 600000)
    changed(deadline, true)
    fire(deadline)
  }
  function check() {
    if (!ringing) tick()
  }
  function arm(at) {
    if (!Number.isSafeInteger(at) || at <= now()) return false
    if (ringing) silence()
    ringing = false
    deadline = at
    changed(at, false)
    tick()
    return true
  }
  function stop() {
    clearTimeout(handle)
    if (ringing) silence()
    ringing = false
    deadline = 0
    changed(0, false)
  }
  return {
    arm,
    stop,
    check,
    snooze: () => ringing && arm(now() + 300000),
    get deadline() {
      return deadline
    },
    get ringing() {
      return ringing
    },
  }
}
