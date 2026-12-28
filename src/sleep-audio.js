import { smooth } from './audio.js'

// Existing panes and panes added mid-fade all use the same master bus.
// The renderer can update the local gain frequently; browser commands are
// limited to four per second plus the start/end values.
export function sleepAudio(ctx, master, panes) {
  let nextUpdate = 0
  function level(value) {
    const factor = Math.min(1, Math.max(0, value))
    if (!Number.isFinite(factor) || master.sleepLevel === factor) return
    master.sleepLevel = factor
    smooth(master.sleepGain, factor, ctx)
    const now = performance.now()
    if (factor > 0 && factor < 1 && now < nextUpdate) return
    nextUpdate = now + 250
    for (const p of panes) if (p.remote.id && !p.remote.sleepHold) p.remote.sendVolume()
  }
  async function expire() {
    // The caller has paused the active group. Clear all outstanding starts,
    // including hidden panes, metadata loads and ongoing tab handoffs.
    const stops = panes.map((p) => {
      p.sleepPaused = true
      p.pendingPlay = false
      p.deferred = false
      p.audio.pause()
      if (p.remote.barrier) return p.remote.barrier
      return p.remote.sleepPause()
    })
    return (await Promise.all(stops)).every(Boolean)
  }
  return { level, expire, resume: () => level(1) }
}
