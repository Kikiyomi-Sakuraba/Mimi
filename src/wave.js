import { tr } from './i18n.js'
import { videoFile } from '../desktop/media.cjs'
import { $, fmt } from './ui.js'
import { waveCache } from './wave-cache.js'
const completed = waveCache()
let scriptURL
const pending = []
let active = null
function pump() {
  if (active || !pending.length) return
  const job = (active = pending.shift())
  const done = () => {
    job.worker?.terminate()
    if (active === job) {
      active = null
      pump()
    }
  }
  try {
    // A different pane may have just finished this file while the job waited.
    const data = completed.get(job.track)
    if (data) {
      job.notify(data)
      return done()
    }
    scriptURL ??= URL.createObjectURL(new Blob([WORKER_SOURCE], { type: 'text/javascript' }))
    job.worker = new Worker(scriptURL)
    job.worker.onmessage = ({ data }) => {
      job.notify(data)
      if (data.error || data.done) done()
    }
    job.worker.onerror = (e) => {
      job.notify({ error: e.message })
      done()
    }
    const { file, url } = job.track
    job.worker.postMessage({ file, url, seconds: job.seconds })
  } catch (e) {
    job.notify({ error: e.message })
    done()
  }
}
function analyze(track, seconds, notify) {
  const job = { track, seconds, notify }
  pending.push(job)
  pump()
  return () => {
    if (active === job) {
      job.worker.terminate()
      active = null
      pump()
    }
    const i = pending.indexOf(job)
    if (i !== -1) pending.splice(i, 1)
  }
}
export function setupWave(root, audio, info, noAudio, jump, mark) {
  const canvas = $('canvas', root),
    head = $('.head', root),
    tip = $('.tip', root),
    note = $('.waveNote', root)
  let cancel,
    renderKey = '',
    revision = 0,
    lastPosition,
    track = null,
    wave
  function clear() {
    cancel?.()
    cancel = undefined
    track = null
    wave = undefined
    revision++
    note.textContent = ''
    tip.hidden = true
  }
  function start(t, generated) {
    clear()
    track = t
    wave = generated || completed.get(t)
    if (wave) return info(wave)
    note.textContent = tr('波形を解析中')
    cancel = analyze(t, audio.duration, (data) => {
      if (t !== track) return
      if (data.done || data.error) cancel = undefined
      if (data.error === 'no-audio' && videoFile(t.name) && !audio.audioTracks) {
        noAudio(t)
        return
      }
      if (data.error) {
        note.textContent = tr('波形なし ・ シーク可能')
        console.warn('Waveform unavailable', data.error)
      } else {
        wave = data
        if (data.done) completed.put(t, data)
        info(data)
        note.textContent = data.done ? '' : tr('波形') + ' ' + Math.floor(100 * data.fraction) + '%'
      }
      revision++
    })
  }
  function draw() {
    const w = canvas.clientWidth,
      h = canvas.clientHeight,
      d = audio.duration
    if (!w || !h) return
    const valid = Number.isFinite(d) && d > 0,
      at = valid ? audio.currentTime / d : 0
    const light = document.documentElement.dataset.mode === 'light'
    const waveColor = getComputedStyle(root).getPropertyValue('--a').trim()
    const ratio = Math.max(1, Math.min(2, window.devicePixelRatio))
    const key = [w, h, ratio, d, light, waveColor, revision, Math.floor(at * w)].join('/')
    const position = 19 + at * (w - 25)
    if (position !== lastPosition) {
      head.style.left = position + 'px'
      lastPosition = position
    }
    if (head.hidden !== !valid) head.hidden = !valid
    const max = String(valid ? Math.ceil(d) : 0)
    const now = String(Math.floor(audio.currentTime || 0))
    if (root.getAttribute('aria-valuemax') !== max) root.setAttribute('aria-valuemax', max)
    if (root.getAttribute('aria-valuenow') !== now) root.setAttribute('aria-valuenow', now)
    if (key === renderKey) return
    renderKey = key
    // Setting the dimensions, even to the same values, resets the backing store.
    const width = Math.round(w * ratio)
    const height = Math.round(h * ratio)
    if (canvas.width !== width) canvas.width = width
    if (canvas.height !== height) canvas.height = height
    const c = canvas.getContext('2d')
    c.setTransform(ratio, 0, 0, ratio, 0, 0)
    c.clearRect(0, 0, width / ratio, height / ratio)
    c.font = '10px Consolas, monospace'
    const n = Math.max(3, Math.floor(w / (d >= 3600 ? 86 : 68)))
    const left = 19,
      right = w - 6,
      span = right - left
    for (let i = 0; i <= n; i++) {
      const x = left + (span * i) / n
      c.fillStyle = light ? '#dce1ec' : '#292a37'
      c.fillRect(x, 5, 1, h - 24)
      if (valid) {
        c.fillStyle = light ? '#5a6172' : '#9393a8'
        c.textAlign = i === 0 ? 'left' : i === n ? 'right' : 'center'
        c.fillText(fmt((d * i) / n), i === 0 ? 6 : x, h - 5)
      }
    }
    for (let k = 0; k < 2; k++) {
      const y = (h - 20) * (0.25 + 0.5 * k) + 2
      c.fillStyle = light ? '#adb3c0' : '#444554'
      c.fillRect(left, y, span, 1)
      c.fillStyle = light ? '#535b70' : '#b5b5c8'
      c.textAlign = 'left'
      c.fillText('LR'[k], 6, y + 3)

      const r = wave?.peaks[k]
      if (!r) continue
      for (let x = 0; x < span; x++) {
        let m = 0
        for (let j = Math.floor((x * r.length) / span); j < ((x + 1) * r.length) / span; j++)
          m = Math.max(m, r[j] || 0)
        const amp = Math.pow(m / wave.scale, 0.78) * (h - 20) * 0.23
        c.fillStyle = waveColor
        c.globalAlpha = x < at * span ? 1 : 0.58
        c.fillRect(left + x, y - amp, 1, amp * 2)
      }
      c.globalAlpha = 1
    }
  }
  const pos = (e) =>
    Math.max(
      0,
      Math.min(1, (e.clientX - canvas.getBoundingClientRect().left - 19) / (canvas.clientWidth - 25)),
    )
  const seek = (e) => {
    if (Number.isFinite(audio.duration))
      e.shiftKey || e.altKey ? mark(audio.duration * pos(e), e.shiftKey) : jump(audio.duration * pos(e))
  }
  root.onpointerdown = (e) => {
    if (e.button === 0) {
      root.setPointerCapture(e.pointerId)
      seek(e)
    }
  }
  root.onpointermove = (e) => {
    if (!Number.isFinite(audio.duration)) return
    tip.hidden = false
    tip.textContent = fmt(pos(e) * audio.duration)
    tip.style.left =
      Math.max(34, Math.min(root.clientWidth - 34, e.clientX - root.getBoundingClientRect().left)) + 'px'
    if (root.hasPointerCapture(e.pointerId) && !e.shiftKey && !e.altKey) seek(e)
  }
  root.onpointerleave = () => {
    tip.hidden = true
  }
  root.onkeydown = (e) => {
    if (!Number.isFinite(audio.duration)) return
    const x = {
      ArrowLeft: audio.currentTime - 5,
      ArrowRight: audio.currentTime + 5,
      Home: 0,
      End: audio.duration,
    }[e.key]
    if (typeof x === 'number') {
      e.preventDefault()
      jump(x)
    }
  }
  return { clear, start, draw }
}
