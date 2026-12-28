// Mimi's eight procedural demos, adapted from src/demo.js for the static site.
// Keep the desktop generator's seed, sample order and 16-bit quantization.
const rate = 16000
const filters = [0.43, 0.07, 0.18, 0.12, 0.025, 0.28, 0.042, 0.01]
const clamp = (n, lo, hi) => (Number.isFinite(n) ? Math.max(lo, Math.min(hi, n)) : 0)

function synthesize(i) {
  const duration = 36 + i * 4
  const frames = rate * duration
  const samples = new Int16Array(2 * frames)
  const peaks = new Float32Array(256)
  const f = filters[i]
  const gain = Math.sqrt(f)
  let seed = i + 47
  const rand = () => ((seed = Math.imul(seed, 16807)) >>> 0) / 2147483648 - 1
  const sin = Math.sin
  let scale = 1
  for (let k = 0; k < 2; k++) {
    let low = 0,
      hit = 0,
      e = 0
    for (let j = 0; j < frames; j++) {
      const t = j / rate
      const r = rand()
      low += f * (r - low)
      if (rand() > 0.9993) hit = rand()
      hit *= 0.992
      if (j % 160 === 0)
        e =
          (0.59 + 0.29 * sin(t * (0.64 + i * 0.07) + k * 0.6) + 0.12 * sin(t * 2.7 + i)) *
          (0.78 + 0.22 * sin(t * 0.39 + k)) *
          Math.min(1, (frames - j) / 4000, j / 3000)
      let y = (low * 0.16) / gain + hit * (i === 2 ? r * 0.68 : i === 5 ? sin(t * 3200) * 0.24 : 0)
      if (i === 7) y += 0.12 * sin(t * 690) + 0.09 * sin(t * (1036 + k))
      const pcm = Math.trunc(Math.max(-1, Math.min(1, e * y)) * 32000)
      samples[k * frames + j] = pcm
      const bin = Math.floor((j * peaks.length) / frames)
      peaks[bin] = Math.max(peaks[bin], Math.abs(pcm))
      scale = Math.max(scale, peaks[bin])
    }
  }
  for (let j = 0; j < peaks.length; j++) peaks[j] /= scale
  return { id: i, duration, peaks, samples }
}

// Expand PCM only when played. Copies in different panes share one immutable buffer.
function bufferFor(ctx, track) {
  if (!track.buffer) {
    const n = track.duration * rate
    const buffer = ctx.createBuffer(2, n, rate)
    for (let k = 0; k < 2; k++) {
      const channel = buffer.getChannelData(k)
      for (let j = 0; j < n; j++) channel[j] = track.samples[k * n + j] / 32768
    }
    track.buffer = buffer
    track.samples = null
  }
  return track.buffer
}

function start(ctx, output, pane) {
  const source = ctx.createBufferSource()
  source.buffer = bufferFor(ctx, pane.track)
  source.loop = pane.loop
  const pan = ctx.createStereoPanner()
  pan.pan.value = pane.pan
  const level = ctx.createGain()
  level.gain.value = pane.volume
  const fade = ctx.createGain()
  source.connect(pan).connect(level).connect(fade).connect(output)
  const at = ctx.currentTime
  fade.gain.setValueAtTime(0, at)
  fade.gain.linearRampToValueAtTime(1, at + 0.025)
  source.onended = () => {
    source.disconnect()
    pan.disconnect()
    level.disconnect()
    fade.disconnect()
    if (pane.voice?.source === source) {
      pane.voice = null
      pane.offset = pane.track.duration
    }
  }
  if (pane.offset >= pane.track.duration) pane.offset = 0
  source.start(at, pane.offset)
  pane.voice = { source, at, pan: pan.pan, level: level.gain, fade: fade.gain }
}

function stop(ctx, pane) {
  if (!pane.voice) return
  const { source, fade } = pane.voice
  pane.voice = null
  const now = ctx.currentTime
  const value = fade.value
  fade.cancelScheduledValues(now)
  fade.setValueAtTime(value, now)
  fade.linearRampToValueAtTime(0, now + 0.015)
  source.stop(now + 0.015)
}

export class Mixer {
  constructor() {
    this.panes = Array.from({ length: 3 }, () => ({ offset: 0, volume: 0.5, pan: 0, loop: true }))
  }

  load(index, demoId) {
    if (!Number.isInteger(demoId) || demoId < 0 || demoId >= filters.length)
      throw new RangeError('Invalid demo')
    this.pause(index)
    const pane = this.panes[index]
    pane.offset = 0
    pane.track = this.panes.find((p) => p.track?.id === demoId)?.track ?? synthesize(demoId)
    const { duration, peaks } = pane.track
    return { duration, peaks }
  }

  async play(index) {
    const pane = this.panes[index]
    if (!pane.track) return false
    if (!this.ctx) {
      this.ctx = new AudioContext()
      const guard = this.ctx.createDynamicsCompressor()
      guard.threshold.value = -3
      guard.knee.value = 0
      guard.ratio.value = 20
      this.output = this.ctx.createGain()
      this.output.gain.value = 0.7
      this.output.connect(guard).connect(this.ctx.destination)
    }
    // Resume during the click, before yielding. A pause or track change during
    // the permission handshake must not cause delayed playback.
    const request = (pane.request = Symbol())
    try {
      await this.ctx.resume()
      if (pane.request !== request) return false
      if (!pane.voice) start(this.ctx, this.output, pane)
      return true
    } finally {
      if (pane.request === request) pane.request = null
    }
  }

  pause(index) {
    const pane = this.panes[index]
    pane.request = null
    pane.offset = this.position(index)
    stop(this.ctx, pane)
  }

  seek(index, seconds) {
    const pane = this.panes[index]
    if (!pane.track) return
    pane.offset = clamp(seconds, 0, pane.track.duration)
    if (pane.voice) {
      stop(this.ctx, pane)
      if (pane.loop || pane.offset < pane.track.duration) start(this.ctx, this.output, pane)
    }
  }

  volume(index, value) {
    const pane = this.panes[index]
    pane.volume = clamp(value, 0, 1)
    pane.voice?.level.setTargetAtTime(pane.volume, this.ctx.currentTime, 0.012)
  }

  pan(index, value) {
    const pane = this.panes[index]
    pane.pan = clamp(value, -1, 1)
    pane.voice?.pan.setTargetAtTime(pane.pan, this.ctx.currentTime, 0.012)
  }

  loop(index, enabled) {
    const pane = this.panes[index]
    if (pane.voice) {
      pane.offset = this.position(index)
      pane.voice.at = this.ctx.currentTime
      pane.voice.source.loop = !!enabled
    }
    pane.loop = !!enabled
  }

  position(index) {
    const { offset, voice, track, loop } = this.panes[index]
    if (!voice) return offset
    const position = offset + (this.ctx.currentTime - voice.at)
    return loop ? position % track.duration : Math.min(position, track.duration)
  }

  playing(index) {
    const pane = this.panes[index]
    return !!(pane.voice || pane.request)
  }

  close() {
    for (let i = 0; i < this.panes.length; i++) this.pause(i)
    const closed = this.ctx?.close()
    this.ctx = this.output = null
    return closed
  }
}
