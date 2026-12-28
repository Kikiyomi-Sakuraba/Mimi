// A small, self-contained preview. Sound is generated here, never requested from a server.
import { Mixer } from './sound.js'

const en = document.documentElement.lang === 'en'
const say = (ja, english) => (en ? english : ja)
const names = say(
  [
    '夜の雨音',
    '遠くの波音',
    '焚き火のそばで',
    '木々のざわめき',
    '深海のゆらぎ',
    '静かな小川',
    '夜更けの風',
    'まどろみの音',
  ],
  [
    'Night rain',
    'Distant waves',
    'By the campfire',
    'Rustling leaves',
    'Deep sea',
    'Quiet stream',
    'Midnight breeze',
    'Drifting off',
  ],
)
const scenes = {
  // [track, volume, pan]
  initial: [
    [0, 55, 0],
    [4, 35, 0],
    [2, 45, 0],
  ],
  split: [
    [0, 45, -100],
    [4, 0, 0],
    [2, 45, 100],
  ],
  night: [
    [6, 20, -20],
    [5, 35, 40],
    [3, 45, -40],
  ],
}
const paths = {
  play: '<path stroke="none" fill="currentColor" d="M5.8 3.8q0-1.6 1.5-.77l14 8.03q1.52.94 0 1.88l-14 8.03q-1.5.83-1.5-.77z"/>',
  pause: '<path stroke-width="4.6" d="M7.5 5v14m9-14v14"/>',
  arrow: '<path d="m5 9 7 7 7-7"/>',
  volume: '<path d="M3 9h4l5-4v14l-5-4H3zM16 8a6 6 0 0 1 0 8M19 5a10 10 0 0 1 0 14"/>',
  muted: '<path d="M3 9h4l5-4v14l-5-4H3zM16 9l6 6m0-6-6 6"/>',
}
function icon(id, size = 20) {
  return (
    '<svg viewBox="0 0 24 24" width="' +
    size +
    '" height="' +
    size +
    '" aria-hidden="true" stroke="currentColor" fill="none" stroke-linejoin="round" stroke-linecap="round" stroke-width="1.8">' +
    paths[id] +
    '</svg>'
  )
}
const time = (s) => Math.floor(s / 60) + ':' + String(Math.floor(s % 60)).padStart(2, '0')
const $ = (selector) => document.querySelector(selector)
const sound = new Mixer()
const notice = $('#notice')
const presetLabel = $('.scenes span')
const presetCaption = presetLabel.textContent
const all = $('#all')
const reset = $('#reset')
const picks = [...document.querySelectorAll('[data-scene]')]
const panes = []
const active = () => panes.some((p, i) => sound.playing(i))
const forgetPreset = () => {
  presetLabel.textContent = presetCaption
  picks.forEach((button) => button.setAttribute('aria-pressed', 'false'))
}

function label(node, text) {
  node.setAttribute('aria-label', text)
  node.title = text
}
function renderTransport() {
  const on = active()
  presetLabel.textContent =
    !on && picks.some((b) => b.getAttribute('aria-pressed') === 'true')
      ? say('「一括再生」で試聴', 'Press Play all to listen')
      : presetCaption
  all.innerHTML =
    icon(on ? 'pause' : 'play', 16) + (on ? say('一括停止', 'Pause all') : say('一括再生', 'Play all'))
  for (const [i, p] of panes.entries()) {
    const running = sound.playing(i)
    p.play.innerHTML = icon(running ? 'pause' : 'play', 22)
    label(p.play, (running ? say('一時停止', 'Pause') : say('再生', 'Play')) + ' · ' + names[p.id])
    p.root.classList.toggle('playing', running)
  }
  updateQuickStop()
}
function pauseAll() {
  panes.forEach((p, i) => sound.pause(i))
  refresh()
  renderTransport()
}
async function play(i) {
  notice.textContent = ''
  try {
    const result = sound.play(i)
    renderTransport()
    await result
  } catch {
    sound.pause(i)
    notice.textContent = say(
      '音声を再生できませんでした。ブラウザーの音声設定を確認してください。',
      'Could not play audio. Check the sound settings in your browser.',
    )
  }
  refresh()
  renderTransport()
}

// Draw the waveform from measured peaks once. Only the cursor moves during playback.
function draw(svg, peaks) {
  let d = ''
  for (let k = 0; k < peaks.length; k++) {
    const peak = Math.max(0.65, peaks[k] * 25)
    d += 'M' + (k * 2 + 1) + ' ' + (26 - peak).toFixed(1) + 'v' + (peak * 2).toFixed(1)
  }
  svg.querySelector('path').setAttribute('d', d)
}
let ticker
function refresh() {
  clearTimeout(ticker)
  panes.forEach((p, i) => {
    if (!p.track) return
    const s = sound.position(i)
    p.cursor.style.left = (s / p.track.duration) * 100 + '%'
    p.seek.value = s
    const text = time(s)
    if (p.elapsed.textContent !== text) {
      p.elapsed.textContent = text
      p.seek.setAttribute('aria-valuetext', text + ' / ' + time(p.track.duration))
    }
  })
  if (active()) ticker = setTimeout(refresh, 100)
}
function makePane(i) {
  const root = document.createElement('div')
  root.className = 'deck'
  root.setAttribute('role', 'group')
  const pane = say('ペイン ', 'Pane ') + (i + 1)
  root.setAttribute('aria-label', pane)
  const options = names.map((name, id) => '<option value="' + id + '">' + name + '</option>').join('')
  root.innerHTML = `
   <div class="track">
    <img width="54" height="54" alt="">
    <div class="track-meta">
      <span class="number">PANE 0${i + 1}</span>
      <div class="choose"><span aria-hidden="true"></span>${icon('arrow', 16)}<select>${options}</select></div>
    </div>
    <button type="button" class="play"></button>
   </div>
   <div class="timeline">
    <svg aria-hidden="true" viewBox="0 0 512 52" preserveAspectRatio="none"><path fill="none" stroke="currentColor" stroke-width="1.48"/></svg>
    <span class="cursor"></span>
    <input type="range" step="0.1" min="0" value="0">
   </div>
   <div class="times"><span class="elapsed"></span><span class="duration"></span></div>
   <div class="strips">
    <div class="volume"><button class="mute" type="button"></button><input min="0" max="100" type="range"><span></span></div>
    <div class="balance"><span>L</span><input min="-100" max="100" step="20" type="range"><span>R</span></div>
   </div>`
  $('#mix').append(root)
  const find = (selector) => root.querySelector(selector)
  const p = {
    root,
    play: find('.play'),
    seek: find('.timeline input'),
    cursor: find('.cursor'),
    elapsed: find('.elapsed'),
  }
  const choose = find('select'),
    mute = find('.mute'),
    volume = find('.volume input'),
    pan = find('.balance input')
  label(choose, pane + ' · ' + say('音源を選択', 'Select sound'))
  label(p.seek, pane + ' · ' + say('再生位置', 'Seek'))
  label(volume, pane + ' · ' + say('音量', 'Volume'))
  label(pan, pane + ' · ' + say('左右の位置', 'Pan'))
  let lastVolume = 40
  p.load = (id) => {
    p.id = id
    choose.value = id
    find('.choose span').textContent = names[id]
    find('img').src = new URL('./covers/' + id + '.svg', import.meta.url).href
    p.track = sound.load(i, id)
    draw(find('.timeline svg'), p.track.peaks)
    p.seek.max = p.track.duration
    find('.duration').textContent = time(p.track.duration)
    p.elapsed.textContent = ''
  }
  p.gain = (v, resetMute = false) => {
    volume.value = v
    if (resetMute) lastVolume = 40
    if (v > 0) lastVolume = v
    sound.volume(i, v / 100)
    mute.innerHTML = icon(v ? 'volume' : 'muted')
    label(mute, (v ? say('ミュート', 'Mute') : say('ミュート解除', 'Unmute')) + ' · ' + names[p.id])
    volume.style.setProperty('--level', v + '%')
    find('.volume span').textContent = v
  }
  p.pan = (v) => {
    pan.value = v
    sound.pan(i, v / 100)
    const text = v === 0 ? say('中央', 'Center') : (v < 0 ? 'L' : 'R') + Math.abs(v)
    pan.setAttribute('aria-valuetext', text)
    pan.title = say('左右の位置', 'Pan') + ' · ' + text
  }
  choose.onchange = () => {
    const running = sound.playing(i)
    p.load(+choose.value)
    p.gain(+volume.value)
    forgetPreset()
    if (running) play(i)
    else {
      refresh()
      renderTransport()
    }
  }
  p.seek.oninput = () => {
    sound.seek(i, +p.seek.value)
    refresh()
  }
  p.seek.onkeydown = (e) => {
    if (!['ArrowRight', 'ArrowLeft', 'ArrowUp', 'ArrowDown'].includes(e.key)) return
    e.preventDefault()
    const dir = e.key === 'ArrowRight' || e.key === 'ArrowUp' ? 1 : -1
    sound.seek(i, Math.floor(sound.position(i)) + dir * (e.shiftKey ? 5 : 1))
    refresh()
  }
  p.play.onclick = () => {
    if (sound.playing(i)) {
      sound.pause(i)
      refresh()
      renderTransport()
    } else play(i)
  }
  volume.oninput = () => {
    p.gain(+volume.value)
    forgetPreset()
  }
  pan.oninput = () => {
    p.pan(+pan.value)
    forgetPreset()
  }
  mute.onclick = () => {
    p.gain(+volume.value ? 0 : lastVolume)
    forgetPreset()
  }
  pan.ondblclick = () => {
    p.pan(0)
    forgetPreset()
  }
  return p
}

function setScene(name) {
  const resume = active() && name !== 'initial'
  pauseAll()
  notice.textContent = ''
  scenes[name].forEach(([id, level, pan], i) => {
    const p = panes[i]
    p.load(id)
    p.gain(level, true)
    p.pan(pan)
  })
  picks.forEach((b) => b.setAttribute('aria-pressed', String(b.dataset.scene === name)))
  if (resume) playAll()
  else {
    refresh()
    renderTransport()
  }
}
function playAll() {
  for (let i = 0; i < panes.length; i++) play(i)
}

// Keep an explicit stop control available while reading the installation guide.
const quickStop = document.createElement('button')
quickStop.type = 'button'
quickStop.className = 'quick-stop'
quickStop.innerHTML = icon('pause', 16) + say('試聴を停止', 'Pause demo')
quickStop.onclick = pauseAll
quickStop.hidden = true
document.body.append(quickStop)
let inView = true
function updateQuickStop() {
  quickStop.hidden = inView || !active()
  document.body.classList.toggle('preview-playing', active())
}
if ('IntersectionObserver' in window) {
  new IntersectionObserver(
    ([entry]) => {
      inView = entry.intersectionRatio >= 0.95
      updateQuickStop()
    },
    { threshold: [0, 0.95] },
  ).observe(all)
}
if ('AudioContext' in window) {
  notice.textContent = ''
  for (let i = 0; i < 3; i++) panes.push(makePane(i))
  setScene('initial')
  all.onclick = () => (active() ? pauseAll() : playAll())
  reset.onclick = () => setScene('initial')
  label(reset, say('リセット（停止して初期設定に戻す）', 'Reset the mix and stop playback'))
  for (const b of picks) b.onclick = () => setScene(b.dataset.scene)
  $('.transport').hidden = false
  $('.scenes').hidden = false
  window.addEventListener('pagehide', () => {
    pauseAll()
    sound.close()
  })
}
