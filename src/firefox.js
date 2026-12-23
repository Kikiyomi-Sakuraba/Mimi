import { candidates } from './posters.js'
import { same } from '../desktop/site.cjs'
// Bundled into firefox/player.js. Only injected into a dedicated playback tab.
import { envelope, schedule } from './fade.js'

function clock(text) {
  const s = text?.trim()
  return /^\d+(?::\d{1,2}){1,2}$/.test(s) ? s.split(':').reduce((a, n) => a * 60 + Number(n), 0) : 0
}
function youtube() {
  const root = document.querySelector('#movie_player')
  if (!root) return {}
  const video = root.querySelector('video.html5-main-video')
  if (root.matches('.ad-showing,.ad-interrupting')) return { video, ad: true }
  const length = clock(root.querySelector('.ytp-time-duration')?.textContent)
  const id = new URL(location.href).searchParams.get('v')
  return {
    video,
    verified:
      !!length &&
      document.querySelector('ytd-watch-flexy[video-id]')?.getAttribute('video-id') === id &&
      Math.abs(video?.duration - length) < 1.1,
  }
}
function nico() {
  const visible = Array.from(document.querySelectorAll('video')).filter(
    (v) => v.clientWidth > 0 && v.clientHeight > 0,
  )
  if (visible.length !== 1) return {}
  const video = visible[0]
  const meta = document.querySelector(
    'meta[property="video:duration"],meta[property="og:video:duration"],meta[itemprop="duration"]',
  )?.content
  const iso = /^PT(?:(\d+)H)?(?:(\d+)M)?(?:(\d+)S)?$/i.exec(meta)
  const duration = iso ? 3600 * (+iso[1] || 0) + 60 * (+iso[2] || 0) + (+iso[3] || 0) : Number(meta)
  const matches = (n) => n > 0 && Math.abs(video.duration - n) < 1.1
  // A visible duration on the seek bar can also identify the main timeline.
  const seek = document.querySelector('[role="slider"][aria-valuemax][aria-valuetext*=":"]')
  const label = seek?.getAttribute('aria-valuetext') || ''
  const text = label.includes('/') ? label.split('/').at(-1) : ''
  return { video, verified: matches(duration) || matches(clock(text)) }
}
function bilibili() {
  const root = document.querySelector('#bilibili-player, .bpx-player-container')
  const video = root?.querySelector('.bpx-player-video-wrap video, video')
  if (!video) return {}
  const ad = !!root.querySelector('.bpx-player-ad-wrap video,.bpx-player-ad-video')
  const d = clock(root.querySelector('.bpx-player-ctrl-time-duration')?.textContent)
  return { video, ad, verified: !ad && !!d && Math.abs(d - video.duration) < 1.1 }
}
function canProcess(v) {
  if (v.mediaKeys || v.srcObject || !v.currentSrc) return false
  try {
    return new URL(v.currentSrc).origin === location.origin || !!v.crossOrigin
  } catch {
    return false
  }
}
function audioGraph(v, ctx) {
  const stereo = ctx.createGain(),
    split = ctx.createChannelSplitter(2),
    join = ctx.createChannelMerger(2)
  stereo.channelCount = 2
  stereo.channelCountMode = 'explicit'
  stereo.connect(split)
  const paths = [0, 1, 2, 3].map((i) => {
    const gain = ctx.createGain()
    gain.gain.value = i % 3 === 0 ? 1 : 0
    split.connect(gain, i >> 1)
    gain.connect(join, 0, i % 2)
    return gain
  })
  const pan = ctx.createStereoPanner(),
    fade = ctx.createGain()
  join.connect(pan).connect(fade).connect(ctx.destination)
  ctx.createMediaElementSource(v).connect(stereo)
  let key
  return {
    apply(config) {
      const { mono, flip, pan: balance } = config
      const next = [mono, flip, balance].join('/')
      if (key === next) return
      key = next
      const levels = mono ? [0.5, 0.5, 0.5, 0.5] : flip ? [0, 1, 1, 0] : [1, 0, 0, 1]
      paths.forEach((p, i) => p.gain.setTargetAtTime(levels[i], ctx.currentTime, 0.01))
      pan.pan.setTargetAtTime(balance || 0, ctx.currentTime, 0.01)
    },
    fade: (clip) => schedule(ctx, fade.gain, v, clip),
  }
}
function connect() {
  const graphs = new WeakMap(),
    failures = new WeakSet()
  let ctx,
    current,
    action,
    volume,
    blocked = false,
    seen,
    web,
    clip,
    previous = '',
    timer,
    finish = false,
    applied = false,
    at = Date.now()
  const identify =
    location.hostname === 'www.youtube.com'
      ? youtube
      : location.hostname === 'www.bilibili.com'
        ? bilibili
        : nico
  let manual,
    token,
    awaitingAudio = false
  function inspect() {
    const info = identify()
    const v = info.video
    if (
      !v ||
      info.ad ||
      v !== current ||
      (manual && (manual.src !== v.currentSrc || Math.abs(manual.duration - v.duration) > 0.25))
    )
      manual = null
    if (manual && manual.video === v) info.verified = true
    return info
  }
  function matches() {
    return same(location.href, web)
  }
  function updateAudio(v, config, range) {
    const needed = config.mono || config.flip || config.pan || range?.fadeIn || range?.fadeOut
    let graph = graphs.get(v)
    if (!graph && needed) {
      if (!canProcess(v)) return 'この動画の音声加工は利用できません'
      if (!failures.has(v)) {
        try {
          ctx ??= new AudioContext()
          if (ctx.state !== 'running') {
            if (!awaitingAudio) {
              awaitingAudio = true
              ctx
                .resume()
                .catch(() => {})
                .finally(() => {
                  awaitingAudio = false
                })
            }
            return '音声加工を使うにはブラウザーで動画をクリックしてください'
          }
          graph = audioGraph(v, ctx)
          graphs.set(v, graph)
        } catch {
          failures.add(v)
        }
      }
      if (!graph) return '音声加工に接続できません。SoundFixerなどとの併用をご確認ください'
    }
    if (graph) {
      graph.apply(config)
      graph.fade(range)
    }
    return ''
  }
  // Check again at the boundary in case an ad, navigation or a seek changed the element.
  function guard() {
    clearTimeout(timer)
    const v = current
    if (!v || !clip || !applied || finish || !matches()) return
    const { verified, video, ad } = inspect()
    if (!verified || ad || video !== v) return
    graphs.get(v)?.fade(clip)
    if (v.seeking || v.paused || v.ended) return
    const { stop } = envelope(clip, v.duration)
    if (stop >= v.duration) return
    const remaining = stop - v.currentTime
    if (remaining <= 0) {
      finish = true
      v.pause()
      return
    }
    if (remaining < 2 && v.playbackRate > 0)
      timer = setTimeout(guard, Math.max(15, (remaining * 1000) / v.playbackRate))
  }
  const events = ['timeupdate', 'playing', 'seeked', 'ratechange', 'pause', 'waiting']
  function detach() {
    clearTimeout(timer)
    if (current) {
      for (const type of events) current.removeEventListener(type, guard)
      const g = graphs.get(current)
      if (g) {
        g.apply({})
        g.fade(null)
      }
    }
    current = null
    manual = null
    token = null
    seen = null
    applied = false
    finish = false
  }
  browser.runtime.onMessage.addListener(async (m) => {
    web = m.web
    if (!matches()) {
      detach()
      return { state: 'lost' }
    }
    if (m.action) action = m.action
    if (Number.isFinite(m.volume)) volume = m.volume
    const config = m.config || {}
    clip = config.clip
    let { video: v, verified, ad } = inspect()
    if (!v) {
      detach()
      return { state: Date.now() - at > 15000 ? 'wait' : 'loading' }
    }
    if (current !== v) {
      detach()
      current = v
      for (const type of events) v.addEventListener(type, guard)
    }
    const key = JSON.stringify(clip)
    if (key !== previous) {
      previous = key
      applied = false
      finish = false
    }
    if (v.error) return { state: 'error' }
    if (volume !== undefined) {
      v.volume = Math.min(1, Math.max(0, volume))
      volume = undefined
    }
    if (action === 'pause') {
      v.pause()
      action = null
      blocked = false
    }
    const known = Number.isFinite(v.duration) && v.duration > 0
    if (!verified && !ad && known && clip && identify !== youtube) {
      if (!token || token.video !== v || token.src !== v.currentSrc || token.duration !== v.duration)
        token = { id: crypto.randomUUID(), video: v, src: v.currentSrc, duration: v.duration }
      if (m.confirm === token.id) {
        manual = token
        verified = true
      }
    } else token = null
    if (!verified || ad) {
      seen = null
      graphs.get(v)?.fade(null)
    }
    if (ad) {
      applied = false
      finish = false
    }
    const { start, stop } = envelope(clip, v.duration)
    if (verified && known && !ad && clip) {
      if (stop <= start) {
        v.pause()
        return { state: 'invalid', duration: v.duration, current: v.currentTime }
      }
      if (!applied && v.seekable.length) {
        if (
          v.currentTime < start ||
          v.currentTime >= stop ||
          (!seen && start > 0 && Math.abs(v.currentTime - start) > 1)
        )
          v.currentTime = start
        applied = true
      }
    }
    // Prepare the Web Audio path before play when Firefox has already allowed the site.
    let notice = ''
    if (!ad && known) notice = updateAudio(v, config, verified ? clip : null)
    if (action === 'play' && (v.readyState >= 1 || v.currentSrc) && !v.ended && !finish) {
      action = null
      blocked = false
      if (v.paused)
        v.play().catch((e) => {
          if (v === current && e.name === 'NotAllowedError') blocked = true
        })
    }
    if (!v.paused) blocked = false
    if (ad) return { state: blocked ? 'blocked' : v.paused ? 'wait' : 'playing' }
    if (known && Number.isFinite(m.time) && v.seekable.length)
      v.currentTime = Math.max(0, Math.min(m.time, v.duration))
    if (verified && !v.paused && !v.ended && v.currentTime > 0) seen = { v, d: v.duration }
    const confirmed = verified && seen?.v === v && Math.abs(seen.d - v.duration) < 0.25
    if (!known) notice = ''
    if (clip && known && !verified) notice = '本編を照合できないため、範囲指定とフェードを保留中'
    if (!blocked && verified && clip) guard()
    const state =
      finish && verified
        ? 'ended'
        : v.ended
          ? confirmed
            ? 'ended'
            : 'wait'
          : !v.paused
            ? v.readyState < 3
              ? 'buffer'
              : 'playing'
            : blocked
              ? 'blocked'
              : action
                ? 'loading'
                : 'paused'
    return {
      state,
      confirm: !blocked && !verified && token ? token.id : '',
      notice: blocked ? '' : notice,
      current: known ? v.currentTime : 0,
      duration: known ? v.duration : 0,
      poster: config.thumbnail && m.poster ? candidates(v) : undefined,
      title: document.title.slice(0, 190),
    }
  })
  window.addEventListener('pagehide', detach)
}
if (!globalThis.mimiController) {
  globalThis.mimiController = true
  connect()
}
