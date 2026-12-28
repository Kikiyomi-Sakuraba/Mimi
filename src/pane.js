import { suggestRepair } from './repair.js'
import { queueControls } from './queue.js'
import { tr } from './i18n.js'
import { droppedPages, shortcut, uniquePages } from './drop.js'
import { schedule } from './fade.js'
import { bounds, clipLabel, display, edit, addURL } from './clips.js'
import { Remote } from './remote.js'
import { $, icon, btn, esc, label, fmt, paintSlider, msg } from './ui.js'
import { safeEQ, loops, nextIndex, shuffleTail } from './model.js'
import { art, demo, titles } from './demo.js'
import { channel } from './audio.js'
import { setupWave } from './wave.js'
import { setupEQ } from './eq.js'
import { mime, videoFile } from '../desktop/media.cjs'
import { prefs, changed } from './profile.js'
import { fromFiles, pick, library } from './library.js'

const controls = btn('prev', tr('前へ')) + btn('play', tr('再生')) + btn('next', tr('次へ'))
const queueError = tr('再生できません。形式や元ファイルの場所を確認してください')
const trackURL = (t) =>
  t.url || URL.createObjectURL(videoFile(t.name) ? t.file.slice(0, t.file.size, mime(t.name)) : t.file)
function selectAudio(a, t) {
  if (!videoFile(t.name)) return true
  if (a.audioTracks?.length === 0) return false
  if (a.videoTracks) for (const track of a.videoTracks) track.selected = false
  return true
}
const thumbnails = new Map()
window.addEventListener('mimi-art', () => {
  if (!prefs.videoArt) thumbnails.clear()
})
const cover = (t) => {
  if (t.sample) return art(t.art)
  const src = t.web
    ? prefs.videoArt && thumbnails.get(t.web)
    : prefs.localArt && /^[a-f0-9]{64}$/.test(t.coverId) && 'mimi://local/cover/' + t.coverId
  return (
    '<div class="cover fileIcon">' +
    icon(t.web ? 'browser' : 'sound') +
    (src ? '<img alt="" loading="lazy" decoding="async" src="' + esc(src) + '">' : '') +
    '</div>'
  )
}
const pickerError = () => msg(tr('ファイルを開けません。形式やアクセス権を確認してください'))
function paneView(index) {
  return `
 <section><div class="badge grow">PANE 0${index + 1}</div>${btn('folder', tr('プレイリストを開く'), '', tr('プレイリスト'))}${btn('save', tr('リストを保存'))}</section>
 <div class="flex title"><div class="art"></div><div class="grow"><b class="cut"></b><small></small></div><button type="button" class="time clock"></button></div>
 <div class="wave" tabindex="0" role="slider" aria-label="${tr('再生位置')}" aria-valuemin="0">
  <canvas></canvas><div class="head" hidden></div><span class="waveNote"></span><span class="tip" hidden></span>
 </div>
 <div class="flex ctrl">${btn('shuffle', tr('この後のキューをシャッフル'))}
  ${btn('prev', tr('前へ'))}<button class="rew" title="${tr('10秒戻る')}" aria-label="${tr('10秒戻る')}">${icon('back')}<span>10</span></button>
  ${btn('play', tr('再生'))}<button class="fwd" title="${tr('10秒進む')}" aria-label="${tr('10秒進む')}">${icon('back')}<span>10</span></button>
  ${btn('next', tr('次へ'))}${btn('loop', tr('ループなし'))}
 </div>
 <div class="flex mix">
  <label>${icon('sound')}<input type="range" aria-label="${tr('音量')}"><output></output></label>
  <div class="pan">L<div class="rail"><input type="range" min="-100" max="100" step="20" value="0" aria-label="${tr('パン')}"><div class="ticks" aria-hidden="true">${Array.from({ length: 11 }, (_, i) => '<i style="left:' + i * 10 + '%"></i>').join('')}</div></div>R<button class="center boxed" title="${tr('パンを中央に戻す')}" aria-label="${tr('パンを中央に戻す')}"></button></div>
  <div class="modes flex">${btn('flip', tr('左右フリップ'), 'boxed', tr('左右反転'))}${btn('mono', tr('モノラル化'), 'boxed', tr('モノラル'))}<button class="boxed eq" aria-expanded="false">${icon('eq')}EQ${icon('down')}</button></div>
 </div>
 <div class="equalizer" hidden></div>
 <div class="queue">
  <section>${icon('list')}<b>${tr('再生キュー')}</b><span class="count"></span><div class="grow"></div>${btn('trash', tr('キューを空にする'))}${window.mimi ? btn('browser', tr('動画URLを追加'), 'webAdd') : ''}${btn('plus', tr('ファイルを追加'), 'boxed', tr('追加'))}</section>
  <div class="rows"></div>
  ${btn('add', tr('ファイルを選択'), 'drop', window.mimi ? tr('音声・動画・URLをドロップ') : tr('音声・動画ファイルをドロップ'))}
 </div>`
}

export class Pane {
  constructor(index, ctx, master, changed, withDemo = true) {
    this.ctx = ctx
    this.master = master
    this.index = index
    this.changed = changed

    this.vol = index === 0 ? 65 : 35
    this.flip = false
    this.mono = false
    this.balance = 0
    this.loop = 0
    this.i = -1
    this.q = []
    this.collection = null
    this.audio = new Audio()
    this.audio.preload = 'metadata'
    this.fade = ctx.createGain()
    ctx.createMediaElementSource(this.audio).connect(this.fade)
    this.channel = channel(ctx, this.fade, master)
    for (const type of ['playing', 'pause', 'seeked', 'waiting', 'ratechange', 'loadedmetadata'])
      this.audio.addEventListener(type, () => this.syncFade())
    const el = (this.el = document.createElement('article'))
    el.dataset.channel = index
    el.setAttribute('aria-label', tr('ペイン') + ' ' + (index + 1))
    el.innerHTML = paneView(index)
    $('main').append(el)
    this.eq = setupEQ(el, this.channel)
    this.wave = setupWave(
      $('.wave', el),
      this.audio,
      (data) => this.info(data),
      (t) => this.noAudio(t),
      (time) => this.seek(time),
      (time, start) => this.mark(time, start),
    )
    this.remote = new Remote(this)
    el.addEventListener(
      'load',
      (e) => {
        if (e.target.matches?.('.fileIcon img')) e.target.classList.add('loaded')
      },
      true,
    )
    window.addEventListener('mimi-art', () => {
      $('.art', el).innerHTML = this.track ? cover(this.track) : ''
      this.rows()
      this.remote.configure()
    })
    window.addEventListener('mimi-thumb', ({ detail }) => {
      if (this.track?.web === detail) $('.art', el).innerHTML = cover(this.track)
      if (this.q.some((t) => t.web === detail)) this.rows()
    })
    this.controls = queueControls(this,tr('クリックで選択、ダブルクリックで再生。番号をドラッグして範囲選択、曲名をドラッグして移動。Ctrlでコピー。'))
    this.bind()
    $('.wave', el).title = tr('Shift＋クリックで開始位置、Alt＋クリックで終了位置を指定')
    if (!withDemo) return
    this.q = Array.from({ length: 4 }, (_, j) => {
      const art = ([0, 4, 2][index] + j) % 8
      return { sample: true, name: titles[art], art, sec: 36 + 4 * art }
    })
    this.load(0)
  }
  thumbnail(web, image) {
    if (!prefs.videoArt || !web) return
    thumbnails.set(web, image)
    if (thumbnails.size > 128) thumbnails.delete(thumbnails.keys().next().value)
    window.dispatchEvent(new CustomEvent('mimi-thumb', { detail: web }))
  }
  get track() {
    return this.q[this.i]
  }
  get running() {
    if (this.pendingPlay || this.deferred) return true
    if (this.track?.web) return this.remote.running
    return !this.audio.paused && !this.audio.ended
  }
  noAudio(t) {
    if (t !== this.track) return
    this.audio.pause()
    t.failed = true
    t.noAudio = true
    this.info()
    this.rows()
    $('.waveNote', this.el).textContent = tr('音声トラックなし')
    msg(tr('再生できる音声トラックがありません'))
  }
  bindTransport(el) {
    const clock = $('.clock', el)
    clock.onclick = (e) => {
      const remaining = !prefs.remaining[this.index]
      if (e.shiftKey) prefs.remaining.fill(remaining)
      else prefs.remaining[this.index] = remaining
      this.tick()
      changed()
    }
    $('.prev', el).onclick = () => this.step(-1)
    $('.play', el).onclick = () => this.toggle()
    $('.next', el).onclick = () => this.step(1)
  }
  bind() {
    const el = this.el,
      r = (s) => $(s, el),
      a = this.audio
    this.bindTransport(el)
    if (window.mimi) {
      r('.webAdd').onclick = () => addURL(this)
      el.onpointerdown = el.onfocusin = () => {
        window.mimiTarget = this
      }
      if (!this.index)
        window.addEventListener('paste', (e) => {
          if (
            $('dialog').open ||
            document.body.classList.contains('compact') ||
            e.target.matches('input:not([type=range]),textarea')
          )
            return
          const target = window.mimiTarget
          const p = target && !target.el.hidden ? target : this
          const items = droppedPages(e.clipboardData)
          if (items.length) {
            e.preventDefault()
            p.add(items)
            msg(
              tr('ペイン') +
                ' ' +
                (p.index + 1) +
                (' ' + tr('に動画URLを') + ' ') +
                items.length +
                (' ' + tr('件追加しました')),
            )
          }
        })
    }
    r('.add').onclick = r('.plus').onclick = async () => {
      try {
        const files = await pick()
        if (files.length) this.add(files)
      } catch {
        pickerError()
      }
    }
    el.ondragover = (e) => {
      e.preventDefault()
      const dt = e.dataTransfer
      if (!dt.types.some((t) => t.startsWith('mimi/')) && dt.effectAllowed !== 'move')
        dt.dropEffect = ['link', 'linkMove'].includes(dt.effectAllowed) ? 'link' : 'copy'
      el.classList.add('over')
    }
    el.ondragleave = (e) => {
      if (!el.contains(e.relatedTarget)) el.classList.remove('over')
    }
    el.ondrop = async (e) => {
      e.preventDefault()
      el.classList.remove('over')
      const dt = e.dataTransfer
      if (dt.types.some((t) => t.startsWith('mimi/'))) return
      const files = Array.from(dt.files)
      const shortcuts = files.filter((f) => /\.url$/i.test(f.name))
      const hint = tr(
        '動画URLを読み取れません。YouTube・ニコニコ動画・BilibiliのURLをコピーし、ペインを選んで Ctrl＋V をお試しください',
      )
      try {
        if (window.mimi) {
          let pages = droppedPages(dt)
          if (!pages.length) {
            for (const f of shortcuts) {
              const t = await shortcut(f).catch(() => null)
              if (t) pages.push(t)
            }
          }
          pages=uniquePages(pages)
          if (pages.length) {
            const media = files.filter((f) => mime(f.name))
            this.add(media.length ? [...(await fromFiles(media)), ...pages] : pages)
            msg(
              tr('ペイン') +
                ' ' +
                (this.index + 1) +
                (' ' + tr('に動画URLを') + ' ') +
                pages.length +
                (' ' + tr('件追加しました')),
            )
            return
          }
          if (!files.length || (shortcuts.length && !files.some((f) => mime(f.name)))) return msg(hint)
        }
        if (files.length) this.add(await fromFiles(files))
      } catch {
        pickerError()
      }
    }
    r('.queue .trash').onclick = () => {
      if (this.q.length && confirm(tr('このペインのキューを空にしますか？'))) {
        this.controls.clear()
      }
    }
    r('section .save').onclick = () => library(this, true)
    r('.folder').onclick = () => library(this, false)
    r('.shuffle').onclick = () => {
      if (this.q.length - this.i <= 2) return msg(tr('現在の音声の後に2件以上必要です'))
      shuffleTail(this.q, this.i)
      this.rows()
      msg(tr('この後の再生順をシャッフルしました'))
    }
    const loop = r('.loop')
    loop.onclick = () => {
      this.setLoop((this.loop + 1) % 3)
      msg(loops[this.loop])
    }
    r('.rew').onclick = () => this.seek(this.media.currentTime - 10)
    r('.fwd').onclick = () => this.seek(this.media.currentTime + 10)
    for (const key of ['mono', 'flip']) {
      const b = r('.' + key)
      b.setAttribute('aria-pressed', 'false')
      b.onclick = () => {
        this[key] = !this[key]
        b.classList.toggle('on', this[key])
        b.setAttribute('aria-pressed', this[key])
        this.channel.controls(this)
        this.remote.configure()
      }
    }
    const volume = r('.mix label input'),
      pan = r('.rail input'),
      center = r('.center')
    volume.oninput = () => this.volume(+volume.value)
    volume.ondblclick = () => this.volume(this.index ? 35 : 65)
    this.volume(this.vol)
    pan.oninput = () => {
      this.balance = +pan.value
      this.channel.controls(this)
      this.remote.configure()
      paintSlider(pan, true)
      const text = !this.balance ? tr('中央') : (this.balance < 0 ? 'L' : 'R') + Math.abs(this.balance)
      center.textContent = text
      pan.setAttribute('aria-valuetext', text)
      pan.title = tr('パン') + ' ' + text
    }
    center.onclick = pan.ondblclick = () => {
      pan.value = 0
      pan.oninput()
    }
    pan.oninput()
    a.onloadedmetadata = () => {
      if (!this.track || a.currentSrc !== a.src || !Number.isFinite(a.duration) || a.duration <= 0) return
      if (!selectAudio(a, this.track)) return this.noAudio(this.track)
      if (this.pendingPosition || this.track.clip) {
        const [start, end] = bounds(this.track, a.duration)
        this.seek(this.pendingPosition >= end ? start : this.pendingPosition)
        if (end <= start) {
          this.pendingPlay = false
          a.pause()
          msg(tr('再生範囲が音源の長さを超えています'))
        }
        this.pendingPosition = 0
      }
      this.track.sec = a.duration
      this.updateDuration(this.track)
      if (this.pendingPlay) {
        this.pendingPlay = false
        this.play()
      }
      if (!this.el.hidden) this.startWave()
    }
    a.ontimeupdate = () => {
      this.checkEnd()
      if (this.track?.clip) this.syncFade()
    }
    a.onended = () => {
      if (a.ended && !this.track?.failed) this.step(1, true)
    }
    a.onerror = () => {
      if (!this.track || !a.error) return
      this.pendingPlay = false
      this.updateButtons()
      this.changed(this)
      this.track.failed = true
      this.info()
      this.rows()
      msg(queueError)
    }
    a.onplay = a.onpause = () => {
      this.updateButtons()
      this.changed(this)
    }
  }
  volume(v, send = true) {
    this.vol = v
    const slider = $('.mix label input', this.el)
    slider.value = v
    slider.title = tr('音量') + ' ' + v
    paintSlider(slider)
    $('.mix output', this.el).textContent = v
    if (this.mini) {
      const input = $('input', this.mini)
      input.value = v
      input.title = slider.title
      const vol = $('.miniVol', this.mini)
      $('output', vol).textContent = v
      label(vol, tr('音量') + ' ' + v + (' ' + tr('・ ホイールで調整／クリックでスライダー')))
      paintSlider(input)
    }
    this.channel.controls(this)
    if (this.track?.web) {
      if (send) this.remote.sendVolume()
      else this.remote.volumeHint()
    }
  }
  get media() {
    return this.track?.web ? this.remote : this.audio
  }
  caption() {
    const t = this.track
    $('.title b', this.el).textContent = display(t) || tr('音声を追加')
    $('.title b', this.el).title = t?.web || t?.name || ''
  }
  mark(time, start) {
    const t = this.track
    const c = { start: 0, end: 0, tail: 0, ...t.clip }
    time = Math.floor(time * 1000) / 1000
    if (start) c.start = time
    else {
      c.end = time
      c.tail = 0
    }
    if (bounds({ clip: c }, t.sec)[1] - c.start < 0.1) return msg(tr('開始と終了を確認してください'))
    t.clip = c
    this.fitClip()
    this.rows()
  }
  syncFade() {
    schedule(this.ctx, this.fade.gain, this.audio, this.track?.web ? null : this.track?.clip)
  }
  fitClip() {
    this.syncFade()
    const a = this.audio
    if (!Number.isFinite(a.duration)) return
    const [start, end] = bounds(this.track, a.duration)
    if (a.currentTime < start || a.currentTime >= end) this.seek(start)
  }
  checkEnd() {
    const a = this.audio,
      t = this.track
    if (!t?.clip || a.paused || a.seeking || a.ended) return
    if (a.currentTime >= bounds(t, a.duration)[1]) {
      a.pause()
      this.step(1, true)
    }
  }
  seek(time) {
    if (this.track?.web) return this.remote.seek(time)
    const [start, end] = bounds(this.track, this.audio.duration)
    if (Number.isFinite(end) && end > start) this.audio.currentTime = Math.min(end, Math.max(start, time))
  }
  pause() {
    {
      this.pendingPlay = false
      this.deferred = false
      if (this.track?.web) this.remote.pause()
      else this.audio.pause()
      this.updateButtons()
      this.changed(this)
    }
  }
  play() {
    if (!this.track || this.el.hidden) return
    this.sleepPaused = false
    if (this.remote.barrier) {
      this.deferred = true
      this.updateButtons()
      this.changed(this)
      return
    }
    if (this.track.web) return this.remote.play()
    if (this.track.missing || this.track.failed) return this.relink(this.track)
    if (this.track.clip) {
      if (!Number.isFinite(this.audio.duration)) {
        this.pendingPlay = true
        this.ctx.resume()
        return
      }
      if (bounds(this.track, this.audio.duration)[1] <= this.track.clip.start)
        return msg(tr('再生範囲を確認してください'))
      this.fitClip()
    }
    this.ctx.resume().catch(() => msg(tr('オーディオ出力を確認してください')))
    this.syncFade()
    this.audio.play().catch((e) => {
      if (e.name !== 'AbortError') msg(queueError)
    })
  }
  toggle() {
    if (this.running) this.pause()
    else this.play()
  }
  step(dir, auto = false) {
    // An ended event may already be queued when a timer pauses the player.
    if (!this.q.length || (auto && this.sleepPaused)) return
    const i = nextIndex(this.i, this.q.length, this.loop, dir, auto)
    if (this.track?.web && i === this.i) return this.load(i, true)
    if (i < 0) {
      if (this.track?.web) return this.load(this.i)
      this.audio.pause()
      this.seek(0)
      this.updateButtons()
      return
    }
    if (i === this.i) {
      this.seek(0)
      this.play()
      return
    }
    this.load(i, true)
  }
  add(files) {
    if (!files.length) return pickerError()
    if (this.q.every((t) => t.sample)) {
      this.q = []
      this.collection = null
    }
    const first = this.q.length === 0
    for (const f of files) {
      const t={...f,art:this.q.length%8}
      if(t.web && t.clip?.start && !prefs.urlStart){
        if(t.clip.end)t.clip={...t.clip,start:0}
        else delete t.clip
      }
      this.q.push(t)
    }
    if (first) this.load(0)
    else this.rows()
    this.readMetadata()
  }
  replace(item) {
    this.q = localizeSamples(item.q)
    this.collection = { id: item.id, name: item.name, folder: item.folder }
    this.load(0, false, item.eq ? safeEQ(item.eq) : undefined)
    this.readMetadata()
  }
  async relink(t) {
    try {
      const [other] = await pick(true)
      if (!this.q.includes(t) || !other) return
      await suggestRepair(t, other, () => {
        const i = this.q.indexOf(t)
        if (i === -1) return
        this.q[i] = { ...other, art: t.art, alias: t.alias, clip: t.clip }
        if (i === this.i) this.load(i)
        else this.rows()
        this.readMetadata()
        msg(tr('ファイルを再指定しました。リストに残すには上書き保存してください'))
      })
    } catch {
      pickerError()
    }
  }
  setLoop(mode) {
    this.loop = mode
    const button = $('.loop', this.el)
    button.classList.toggle('active', !!mode)
    button.innerHTML = icon('loop') + (mode === 1 ? '<sup>1</sup>' : '')
    label(button, loops[mode])
  }
  snapshot() {
    const { i, vol, balance, flip, mono, loop } = this
    return {
      length: this.q.length,
      i,
      time: this.track?.web ? 0 : this.pendingPosition || this.audio.currentTime,
      playing: this.running,
      vol,
      balance,
      flip,
      mono,
      loop,
      eq: this.eq.snapshot(),
      base: this.eq.paneEQ(),
    }
  }
  restore(saved) {
    this.collection = null
    this.q = localizeSamples(saved.q)
    this.volume(saved.vol)
    const pan = $('.rail input', this.el)
    pan.value = saved.balance
    pan.oninput()
    for (const k of ['flip', 'mono']) if (this[k] !== saved[k]) $('.' + k, this.el).click()
    this.setLoop(saved.loop)
    this.load(saved.i, false, saved.base, saved)
    this.readMetadata()
  }
  startWave() {
    this.wave.start(this.track, this.demo?.wave)
  }
  load(index, run = false, eq, saved) {
    const a = this.audio
    a.pause()
    this.pendingPlay = false
    this.deferred = false
    this.remote.release()
    this.wave.clear()
    this.demo?.release()
    this.demo = null
    if (this.blobURL) URL.revokeObjectURL(this.blobURL)
    this.blobURL = null
    this.i = index
    const t = this.track
    this.pendingPosition = saved?.time || 0
    this.remote.load(t)
    this.syncFade()
    this.eq.select(t, eq, saved?.eq, saved?.resumeEQ)
    if (t?.web) {
      a.removeAttribute('src')
      a.load()
      if (run) this.play()
    } else if (t && !t.missing && !t.failed) {
      if (t.sample) {
        this.demo = demo(t.art)
        a.src = this.demo.url
      } else if (t.url) a.src = t.url
      else a.src = this.blobURL = trackURL(t)
      if (run) this.play()
    } else {
      a.removeAttribute('src')
      a.load()
      if (t && run)
        msg(
          t.noAudio
            ? tr('音声トラックがないため停止しました。行を押すと再指定できます')
            : tr('音声が見つからないため停止しました。行を押すと再指定できます'),
        )
    }
    this.info()
    $('.art', this.el).innerHTML = t ? cover(t) : ''
    this.caption()
    this.rows()
    this.updateButtons()
    this.tick()
    this.changed(this, true)
    if (t) this.revealCurrent()
  }
  revealCurrent() {
    const box = $('.rows', this.el),
      active = $('.row.sel', box)
    if (!active) return
    const b = box.getBoundingClientRect(),
      r = active.getBoundingClientRect()
    if (r.top < b.top) box.scrollTop += r.top - b.top
    if (r.bottom > b.bottom) box.scrollTop += r.bottom - b.bottom
  }
  info(wave) {
    const t = this.track
    const text = !t
      ? tr('ファイルをドロップ')
      : t.web
        ? (t.web.includes('youtube.com')
            ? 'YouTube'
            : t.web.includes('bilibili.com')
              ? 'Bilibili'
              : tr('ニコニコ動画')) +
          ('　' + tr('/　ブラウザー'))
        : t.noAudio
          ? tr('再生できる音声がありません')
          : t.missing || t.failed
            ? tr('再指定するにはキューの行をクリック')
            : (t.sample
                ? tr('デモ音源')
                : t.name.split('.').pop().toUpperCase() + (videoFile(t.name) ? ' ' + tr('音声') : '')) +
              (wave
                ? '　/　' +
                  wave.rate / 1000 +
                  ' kHz　/　' +
                  (wave.channels === 2 ? 'Stereo' : wave.channels === 1 ? 'Mono' : wave.channels + 'ch')
                : '')
    $('.title small', this.el).textContent = text
  }
  async readMetadata() {
    if (this.reading) return
    this.reading = true
    try {
      while (true) {
        const t = this.q.find(
          (x) =>
            !x.sample && !x.web && !x.checked && !x.missing && !x.sec && !x.failed && x !== this.track,
        )
        if (!t) break
        t.checked = true
        const a = new Audio()
        a.preload = 'metadata'
        const url = trackURL(t)
        await new Promise((done) => {
          const timeout = setTimeout(done, 6000)
          a.onloadedmetadata = a.onerror = () => {
            clearTimeout(timeout)
            done()
          }
          a.src = url
        })
        if (Number.isFinite(a.duration) && !selectAudio(a, t)) {
          t.failed = true
          t.noAudio = true
          this.rows()
        } else if (Number.isFinite(a.duration)) {
          t.sec = a.duration
          this.updateDuration(t)
        }
        a.removeAttribute('src')
        a.load()
        if (!t.url) URL.revokeObjectURL(url)
      }
    } finally {
      this.reading = false
    }
  }
  updateDuration(t) {
    const row = $('.rows', this.el).children[this.q.indexOf(t)]
    if (row) $('.time', row).textContent = fmt(t.sec)
  }
  rows() {
    changed()
    const root = $('.rows', this.el)
    $('.count', this.el).textContent = this.q.length
    const fragment = document.createDocumentFragment()
    this.q.forEach((t, i) => {
      const row = document.createElement('div')
      row.className = 'flex row' + (i === this.i ? ' sel' : '')
      row.tabIndex = 0
      row.draggable = true
      row.innerHTML = `<div class="idx">${i === this.i && this.running ? icon('sound') : String(i + 1).padStart(2, '0')}</div>
   ${cover(t)}<div class="grow cut" title="${esc(t.web || t.name)}">${esc(display(t))}${t.clip ? '<small class="cut segment">' + esc(clipLabel(t)) + '</small>' : ''}</div>
   <span class="time">${t.missing ? tr('見つかりません') : t.noAudio ? tr('音声なし') : t.failed ? tr('再指定') : fmt(t.sec)}</span>${btn('pencil', tr('表示名・再生範囲を編集'))}${btn('x', tr('リストから外す'))}`
      this.controls.bind(row,t,()=>{
        if (t.missing || t.failed) this.relink(t)
        else if (i === this.i) this.toggle()
        else this.load(i,true)
      })
      $('.pencil', row).onclick = (e) => {
        e.stopPropagation()
        edit(this, t)
      }
      fragment.append(row)
    })
    const focused=root.contains(document.activeElement)
    root.replaceChildren(fragment)
    this.controls.paint()
    if(focused)root.focus({preventScroll:true})
  }
  updateButtons() {
    const blocked = this.track?.web && this.remote.mode === 'blocked'
    for (const el of [this.el, this.mini])
      if (el) {
        const b = $('.play', el)
        b.innerHTML = icon(this.running ? 'pause' : 'play')
        label(b, this.running ? tr('一時停止') : tr('再生'))
        if (blocked) label(b, tr('ブラウザーを表示して再生を許可'))
        b.disabled = !this.track
        for (const key of ['.prev', '.next']) $(key, el).disabled = !this.track
      }
    const idx = $('.sel .idx', this.el)
    if (idx) idx.innerHTML = this.running ? icon('sound') : String(this.i + 1).padStart(2, '0')
    if (this.mini) {
      $('.cut', this.mini).textContent =
        (blocked ? tr('ブラウザーで再生を許可 ・') + ' ' : '') + (display(this.track) || tr('未選択'))
      $('.cut', this.mini).title = $('.cut', this.mini).textContent
    }
  }
  tick() {
    if (this.el.hidden) return
    this.checkEnd()
    const a = this.media
    const c = this.track?.clip
    const w = $('.wave', this.el)
    if (c && a.duration) {
      const [lo, hi] = bounds(this.track, a.duration)
      const key = [lo, hi, a.duration].join('/')
      if (w.dataset.clip !== key) {
        w.dataset.clip = key
        w.style.setProperty('--lo', (100 * lo) / a.duration + '%')
        w.style.setProperty('--hi', (100 * hi) / a.duration + '%')
      }
    } else if (w.dataset.clip) delete w.dataset.clip
    const remaining = prefs.remaining[this.index]
    const known = Number.isFinite(a.duration)
    const s =
      remaining && known
        ? '-' + fmt(Math.floor(a.duration) - Math.floor(a.currentTime))
        : fmt(a.currentTime)
    const d = fmt(a.duration)
    for (const root of [this.el, this.mini]) {
      if (!root) continue
      const clock = $('.clock', root)
      const text = s + ' / ' + d
      if (clock.textContent !== text || clock.disabled || clock.dataset.mode !== String(remaining)) {
        clock.disabled = false
        clock.dataset.mode = String(remaining)
        clock.innerHTML = '<span>' + s + '</span> / ' + d
        clock.classList.toggle('longTime', text.length > 15)
        label(
          clock,
          (remaining ? tr('経過時間') : tr('残り時間')) + tr('に切り替え（Shift＋クリックで全ペイン）'),
        )
        clock.setAttribute('aria-pressed', String(remaining))
      }
    }
    if (!this.track?.web) this.wave.draw()
    if (this.mini) $('progress', this.mini).value = a.currentTime / a.duration || 0
  }
  mountMini(root) {
    const r = (this.mini = root.ownerDocument.createElement('div'))
    root.append(r)
    r.className = 'mini flex'
    r.dataset.channel = this.index
    r.innerHTML =
      `<div class="badge" title="${tr('ドラッグして移動')}">` +
      (this.index + 1) +
      '</div>' +
      controls +
      '<button class="miniVol" aria-expanded="false">' +
      icon('sound') +
      '<output></output></button>' +
      `<div class="miniInfo"><div class="cut"></div><button type="button" class="time clock"></button><div class="seekStrip"><progress value="0" max="1" aria-label="${tr('再生位置')}"></progress></div></div>` +
      `<div class="volBox" hidden><input aria-label="${tr('音量')}" type="range"></div>`
    this.bindTransport(r)
    const s = $('input', r),
      box = $('.volBox', r),
      vol = $('.miniVol', r)
    const toggle = (open) => {
      box.hidden = !open
      vol.setAttribute('aria-expanded', open)
      if (open) s.focus()
    }
    vol.onclick = () => toggle(box.hidden)
    r.onfocusout = (e) => {
      if (e.relatedTarget !== vol && e.relatedTarget !== s) toggle(false)
    }
    r.onkeydown = (e) => {
      if (e.key === 'Escape' && !box.hidden) {
        e.preventDefault()
        toggle(false)
        vol.focus()
      }
    }
    const scroll = (e) => {
      e.preventDefault()
      if (!e.deltaY) return
      this.volume(Math.max(0, Math.min(100, this.vol - Math.sign(e.deltaY) * (e.shiftKey ? 5 : 1))))
      changed()
    }
    vol.onwheel = s.onwheel = scroll
    s.oninput = () => {
      this.volume(+s.value)
      changed()
    }
    s.onchange = () => toggle(false)
    // Opening the mini player must not overwrite an adjustment made in Firefox.
    this.volume(this.vol, false)
    const strip = $('.seekStrip', r)
    const scrub = (e) => {
      const rect = strip.getBoundingClientRect()
      if (Number.isFinite(this.media.duration) && rect.width)
        this.seek((this.media.duration * (e.clientX - rect.left)) / rect.width)
    }
    strip.onpointerdown = (e) => {
      if (e.button !== 0) return
      strip.setPointerCapture(e.pointerId)
      scrub(e)
    }
    strip.onpointermove = (e) => {
      if (strip.hasPointerCapture(e.pointerId)) scrub(e)
    }
    this.updateButtons()
    this.tick()
  }
}

function localizeSamples(queue) {
  return queue.map(t => t.sample && titles[t.art] ? {...t, name: titles[t.art]} : t)
}
