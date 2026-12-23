// Media time can stop or jump independently of the audio context. Re-anchor on transport events.
export function envelope(clip, duration) {
  const { start = 0, end = 0, tail = 0, fadeIn = 0, fadeOut = 0 } = clip || {}
  const stop = end ? Math.min(end, duration) : duration - tail
  const scale = Math.min(1, Math.max(0, stop - start) / (fadeIn + fadeOut || 1))
  return { start, stop, rise: fadeIn * scale, fall: fadeOut * scale }
}
export function fadeAt(env, t) {
  const { start, stop, rise, fall } = env
  return Math.max(0, Math.min(1, rise ? (t - start) / rise : 1, fall ? (stop - t) / fall : 1))
}
export function schedule(ctx, gain, a, clip) {
  const now = ctx.currentTime
  gain.cancelScheduledValues(now)
  if (!Number.isFinite(a.duration) || !(clip?.fadeIn || clip?.fadeOut)) {
    gain.setValueAtTime(1, now)
    return
  }
  const env = envelope(clip, a.duration),
    t = a.currentTime
  gain.setValueAtTime(fadeAt(env, t), now)
  if (a.paused || a.seeking || a.readyState < 3 || a.playbackRate <= 0) return
  const { start, rise, stop, fall } = env
  const at = (x) => now + (x - t) / a.playbackRate
  if (rise && t < start + rise) gain.linearRampToValueAtTime(1, at(start + rise))
  if (fall && t < stop) {
    if (t < stop - fall) gain.setValueAtTime(1, at(stop - fall))
    gain.linearRampToValueAtTime(0, at(stop))
  }
}
