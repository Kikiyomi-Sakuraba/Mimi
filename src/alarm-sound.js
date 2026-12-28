import { videoFile } from '../desktop/media.cjs'

// A pair of soft pulses. The built-in sound needs no external files or network.
function signal(ctx) {
  const buffer = ctx.createBuffer(1, Math.round(ctx.sampleRate * 2.1), ctx.sampleRate)
  const samples = buffer.getChannelData(0)
  for (let i = 0; i < samples.length; i++) {
    const time = i / ctx.sampleRate
    const t = time < 0.42 ? time : time - 0.42
    if (t >= 0.38) continue
    const envelope = Math.min(1, t / 0.025, (0.38 - t) / 0.1) * Math.exp(-3 * t)
    samples[i] = 0.55 * envelope * Math.sin(2 * Math.PI * 660 * t)
  }
  const source = ctx.createBufferSource()
  source.buffer = buffer
  source.loop = true
  return source
}

// The selected output device is shared. Pane gains and sleep fades are independent.
export function alarmSound(ctx, track, volume, report, fadeSeconds = 60) {
  const bus = ctx.createGain()
  bus.connect(ctx.destination)
  let stopped = false,
    tone,
    element,
    node,
    url,
    watchdog,
    previous,
    lastProgress
  function setLevel(value, seconds = 0.1, fromZero = false) {
    const at = ctx.currentTime
    const gain = bus.gain
    const current = fromZero ? 0 : gain.value
    gain.cancelScheduledValues(at)
    gain.setValueAtTime(current, at)
    const target = Math.max(0, Math.min(100, value)) / 100
    if (seconds > 0) gain.linearRampToValueAtTime(target, at + seconds)
    else gain.setValueAtTime(target, at)
  }
  bus.gain.value = 0
  function detach() {
    clearInterval(watchdog)
    if (element) {
      element.onerror = element.onloadedmetadata = element.onplaying = null
      element.pause()
      element.removeAttribute('src')
      element.load()
      node?.disconnect()
      element = null
    }
    if (url) URL.revokeObjectURL(url)
    url = null
  }
  function fallback() {
    if (stopped || tone) return
    detach()
    tone = signal(ctx)
    tone.connect(bus)
    // A fallback can follow a stalled file, so restart its fade from silence.
    setLevel(volume, fadeSeconds, true)
    tone.start()
    report(track ? 'fallback' : 'builtin')
  }
  function playFile() {
    element = new Audio()
    element.loop = true
    element.onerror = fallback
    element.onloadedmetadata = () => {
      if (videoFile(track.name)) {
        if (element.audioTracks?.length === 0) return fallback()
        for (const v of element.videoTracks || []) v.selected = false
      }
    }
    element.onplaying = () => {
      if (!element || stopped || previous !== undefined) return
      previous = element.currentTime
      lastProgress = performance.now()
      setLevel(volume, fadeSeconds, true)
      report('file')
    }
    node = ctx.createMediaElementSource(element)
    node.connect(bus)
    if (track.file) url = URL.createObjectURL(track.file)
    // Avoid replaying cached bytes from a preview after the file goes offline.
    element.src = url || 'mimi://local/audio/' + track.id + '?alarm=' + crypto.randomUUID()
    lastProgress = performance.now()
    watchdog = setInterval(() => {
      if (!element || stopped) return
      if (previous !== undefined && previous !== element.currentTime) {
        previous = element.currentTime
        lastProgress = performance.now()
      } else if (performance.now() - lastProgress >= 5000) fallback()
    }, 500)
    element.play().catch(fallback)
  }
  ctx.resume().catch(() => {
    if (!stopped) report('error')
  })
  if (!track) fallback()
  else {
    report('loading')
    try {
      playFile()
    } catch {
      fallback()
    }
  }
  return {
    volume(value) {
      volume = value
      if (tone || previous !== undefined) setLevel(value)
    },
    stop() {
      if (stopped) return
      stopped = true
      detach()
      tone?.stop()
      tone?.disconnect()
      bus.disconnect()
    },
  }
}
