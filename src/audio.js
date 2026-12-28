import { frequencies, matrix } from './model.js'
export function smooth(param, value, ctx) {
  if (ctx.state === 'running') param.setTargetAtTime(value, ctx.currentTime, 0.012)
  else {
    param.cancelScheduledValues(ctx.currentTime)
    param.setValueAtTime(value, ctx.currentTime)
  }
}
export function masterBus(ctx) {
  const master = ctx.createGain()
  const guard = ctx.createDynamicsCompressor()
  guard.threshold.value = -2
  guard.ratio.value = 20
  guard.knee.value = 0
  guard.attack.value = 0.002
  guard.release.value = 0.15
  // Timer attenuation is independent of the user's saved master and per-pane gains.
  const sleep = ctx.createGain()
  master.sleepGain = sleep.gain
  master.sleepLevel = 1
  master.connect(guard).connect(sleep).connect(ctx.destination)
  return master
}
export function channel(ctx, source, bus) {
  const stereo = ctx.createGain()
  stereo.channelCount = 2
  stereo.channelCountMode = 'explicit'
  const split = ctx.createChannelSplitter(2),
    join = ctx.createChannelMerger(2)
  source.connect(stereo).connect(split)
  const routes = [0, 1, 2, 3].map((i) => {
    const g = ctx.createGain()
    g.gain.value = i == 0 || i == 3 ? 1 : 0
    split.connect(g, i >> 1)
    g.connect(join, 0, i % 2)
    return g
  })
  const pan = ctx.createStereoPanner(),
    level = ctx.createGain()
  level.gain.value = 0
  // Both ears share the same filter settings. The dry branch bypasses the whole EQ.
  const dry = ctx.createGain(),
    wet = ctx.createGain()
  wet.gain.value = 0
  const filters = frequencies.map((freq, i) => {
    const f = ctx.createBiquadFilter()
    f.type = i === 0 ? 'lowshelf' : i === frequencies.length - 1 ? 'highshelf' : 'peaking'
    f.frequency.value = Math.min(freq, ctx.sampleRate * 0.47)
    f.Q.value = 1.36
    return f
  })
  join.connect(dry).connect(pan)
  filters
    .reduce((prev, f) => prev.connect(f), join)
    .connect(wet)
    .connect(pan)
  pan.connect(level).connect(bus)
  return {
    input: stereo,
    controls({ flip, mono, vol, balance }) {
      matrix(flip, mono).forEach((v, i) => smooth(routes[i].gain, v, ctx))
      smooth(pan.pan, balance / 100, ctx)
      smooth(level.gain, vol / 100, ctx)
    },
    eq({ on, gains }) {
      filters.forEach((f, i) => smooth(f.gain, gains[i], ctx))
      smooth(wet.gain, on ? 1 : 0, ctx)
      smooth(dry.gain, on ? 0 : 1, ctx)
    },
  }
}
