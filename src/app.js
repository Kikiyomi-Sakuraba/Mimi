import { setupRepair } from './repair.js'
import { setupAlarm } from './alarm.js'
import { setupSleep } from './sleep.js'
import { openHelp } from './help.js'
import { openFiles } from './external.js'
import { tr } from './i18n.js'
import { initLook, renderLook } from './look.js'
import { prefs, startup, persist } from './profile.js'
import { sets, pack } from './library.js'
import { unpackSet } from './model.js'
import { $, icon, btn, label, msg, paintSlider } from './ui.js'
import { masterBus, smooth } from './audio.js'
import { Pane } from './pane.js'
import { setupOutput } from './output.js'

const ctx = new AudioContext()
const master = masterBus(ctx)
const panes = [],
  paused = new Set()
const all = $('#all'),
  out = $('#mini'),
  main = $('main'),
  nav = $('nav')
let popup = null,
  compact = false
const visible = () => panes.filter((p) => !p.el.hidden)
function activity(p, switched) {
  if (p && (switched || p.running)) paused.delete(p)
  const running = visible().some((x) => x.running)
  const state = running ? tr('一括停止') : paused.size ? tr('一括再開') : tr('一括再生')
  for (const b of [
    all,
    document.querySelector('#compact .group'),
    popup && !popup.closed ? popup.document?.querySelector('.group') : null,
  ])
    if (b) {
      b.innerHTML = icon(running ? 'pause' : 'playAll') + '<span>' + state + '</span>'
      label(
        b,
        running
          ? tr('再生中のペインを一時停止')
          : paused.size
            ? tr('一時停止したペインだけ再開')
            : tr('表示中のペインをすべて再生'),
      )
    }
}
function pause() {
  const playing = visible().filter((p) => p.running || p.pendingPlay || p.deferred)
  if (!playing.length) return false
  paused.clear()
  for (const p of playing) {
    p.pause()
    paused.add(p)
  }
  activity()
  return true
}
function group() {
  if (pause()) return
  const list = paused.size ? [...paused] : visible()
  paused.clear()
  for (const p of list) if (p.track && !p.track.missing && !p.track.failed) p.play()
  activity()
}
all.onclick = group
const slider = $('.master input')
$('#speaker').innerHTML = icon('sound')
slider.oninput = () => {
  smooth(master.gain, +slider.value / 100, ctx)
  $('.master output').textContent = slider.value
  slider.title = tr('全体音量') + ' ' + slider.value
  paintSlider(slider)
  for (const p of panes) if (p.track?.web) p.remote.sendVolume()
}
slider.oninput()

async function expandPlayer() {
  if (compact) await mini()
  else if (popup) {
    popup.close()
    releaseMini()
    window.focus()
  }
}
const sleep = setupSleep(ctx, master, panes, pause, expandPlayer)
const alarm = setupAlarm(ctx, expandPlayer)
const helpButton = $('#help')
helpButton.innerHTML = icon('help')
label(helpButton, tr('ヘルプとショートカット') + ' (F1)')
helpButton.onclick = openHelp
window.addEventListener('mimi-expand-help', async () => {
  if (compact) await mini()
  openHelp()
})
function releaseMini() {
  sleep.detach()
  alarm.detach()
  for (const p of panes) p.mini = null
  popup = null
}
async function mini() {
  if (popup && !popup.closed) return popup.focus()
  let root,
    rows = visible()
  if (window.mimi) {
    compact = !compact
    if (compact) $('#msg').hidden = true
    document.body.classList.toggle('compact', compact)
    root = $('#compact')
    root.hidden = !compact
    root.replaceChildren()
    try {
      await window.mimi.mini(compact ? rows.length : 0, prefs.miniWidth)
    } catch {
      compact = false
      document.body.classList.remove('compact')
      root.hidden = true
      msg(tr('ウィンドウサイズの変更に失敗しました'))
    }
    if (!compact) {
      releaseMini()
      return
    }
  } else {
    const height = 30 * rows.length,
      width = prefs.miniWidth
    try {
      popup = await documentPictureInPicture.requestWindow({ width, height })
    } catch {
      popup = window.open('', 'MimiMini', 'popup,width=' + width + ',height=' + height)
    }
    if (!popup) return msg(tr('ポップアップを許可してください'))
    const doc = popup.document
    doc.title = 'Mimi mini'
    doc.documentElement.lang = document.documentElement.lang
    doc.documentElement.dataset.mode = document.documentElement.dataset.mode
    doc.head.append($('style').cloneNode(true))
    root = doc.body
    root.replaceChildren()
    const target = popup
    popup.onpagehide = () => {
      if (popup === target) releaseMini()
    }
  }
  const bar = root.ownerDocument.createElement('div')
  bar.className = 'miniBar flex'
  root.classList.add('miniRoot')
  renderLook(root.ownerDocument)
  root.dataset.rows = rows.length
  bar.innerHTML =
    (rows.length > 1 ? '<button class="group"></button>' : '') +
    btn('expand', tr('通常表示に戻す')) +
    btn('x', window.mimi ? tr('Mimiを終了') : tr('ミニ画面を閉じる'))
  root.append(bar)
  $('.expand', bar).onclick = () => {
    if (window.mimi) mini()
    else popup?.close()
  }
  $('.x', bar).onclick = () => {
    if (window.mimi) window.mimi.close()
    else popup?.close()
  }
  if (rows.length > 1) $('.group', bar).onclick = group
  if (popup)
    popup.onkeydown = (e) => {
      if (e.key === 'Escape' && !e.defaultPrevented) popup?.close()
      if (e.key === 'F1') {
        e.preventDefault()
        popup?.close()
        window.focus()
        openHelp()
      }
    }
  for (const p of rows) p.mountMini(root)
  sleep.mount(root)
  alarm.mount(root)
  activity()
}
function fitWindow(n) {
  if (!window.mimi) return
  const measured = $('article', main)?.getBoundingClientRect().width
  main.classList.toggle('fitWidth', prefs.widthMode !== 'window')
  window.mimi
    .layout(n, prefs.widthMode, prefs.widths, measured)
    .catch(() => msg(tr('ウィンドウ幅を調整できませんでした')))
}
window.addEventListener('mimi-width', () => fitWindow(visible().length))
function layout(n, restoreCount = 0) {
  fitWindow(n)
  if (popup) {
    popup.close()
    releaseMini()
  }
  main.classList.toggle('single', n === 1)
  main.dataset.panes = n
  main.style.setProperty('--panes', n)
  main.scrollLeft = 0
  // Restoring a session/set supplies queues immediately, including hidden panes.
  while (panes.length < Math.max(n, restoreCount))
    panes.push(new Pane(panes.length, ctx, master, activity, !restoreCount))
  panes.forEach((p, i) => {
    p.el.hidden = i >= n
    if (i >= n) {
      p.pause()
      paused.delete(p)
      p.wave.clear()
    } else if (
      !restoreCount && p.wasHidden && p.track && Number.isFinite(p.audio.duration) && p.audio.duration > 0
    ) p.startWave()
    p.wasHidden = p.el.hidden
  })
  Array.from(nav.children).forEach((b, i) => {
    b.classList.toggle('on', n === i + 1)
    b.setAttribute('aria-pressed', n === i + 1)
  })
  activity()
}
for (let n = 1; n <= 3; n++) {
  const b = document.createElement('button')
  label(b, n + tr('ペイン'))
  b.innerHTML =
    '<svg viewBox="0 0 22 18" fill="none" stroke="currentColor" stroke-width="1.5">' +
    Array.from(
      { length: n },
      (_, i) =>
        '<rect x="' + ((i * 22) / n + 1) + '" y="1" width="' + (22 / n - 2) + '" height="16" rx="1.5"/>',
    ).join('') +
    '</svg>' +
    n
  b.onclick = () => layout(n)
  nav.append(b)
}
out.innerHTML = icon('mini') + `<span>${tr('ミニプレーヤー')}</span>`
out.onclick = mini
window.ondragover = window.ondrop = (e) => e.preventDefault()
window.addEventListener('keydown', (e) => {
  if (e.code === 'Space' && !e.repeat && e.target === document.body && !$('dialog[open]')) {
    e.preventDefault()
    group()
  }
  if (e.key === 'Escape' && compact && !e.defaultPrevented) mini()
})
setInterval(() => panes.forEach((p) => p.tick()), 100)
$('#sets').innerHTML = icon('layers') + `<span>${tr('セット')}</span>`
$('#sets').onclick = () => sets(visible(), (data) => restore(data, false))
function restore(data, session) {
  const entries = unpackSet(data)
  if (
    !session &&
    panes.slice(0, entries.length).some((p) => p.q.some((t) => !t.sample)) &&
    !confirm(tr('対象ペインのキューをセットで置き換えますか？ 未保存の変更は失われます'))
  )
    return false
  pause()
  paused.clear()
  const count = session
    ? Math.max(1, Math.min(entries.length, Number(data.visible) || entries.length))
    : entries.length
  layout(count, entries.length)
  if (session && Number.isFinite(data.master)) {
    slider.value = data.master
    slider.oninput()
  }
  entries.forEach((item, i) => {
    const p = panes[i]
    if (session) item.resumeEQ = data.mix[i]?.remember === true
    p.restore(item)
    if (session) p.collection = data.mix[i]?.collection || null
    if (i < count && item.playing && p.track && !p.track.missing) paused.add(p)
  })
  activity()
}
function snapshot() {
  return {
    master: +slider.value,
    visible: visible().length,
    q: panes.flatMap((p) => p.q.map(pack)),
    mix: panes.map((p) => ({
      ...p.snapshot(),
      remember: $('.eqfooter input', p.el).checked,
      playing: p.running || paused.has(p),
      collection: p.collection,
    })),
  }
}
window.addEventListener('mimi-theme', () => {
  if (popup && !popup.closed) renderLook(popup.document)
})
window.addEventListener('mimi-catalog', ({ detail }) => {
  for (const p of panes)
    if (p.collection) {
      const l = detail.find((l) => l.id === p.collection.id)
      if (l) p.collection = { id: l.id, name: l.name, folder: l.folder }
      else p.collection = null
    }
})
async function boot() {
  document.querySelector('header').inert = true
  let ready = false
  try {
    const session = await startup()
    initLook()
    window.mimi?.theme(prefs.theme)
    if (session) {
      restore(session, true)
      if (session.q.some((t) => t.missing))
        msg(tr('見つからないファイルがあります。行から場所を再指定できます'))
    } else layout(2)
    ready = true
  } catch (err) {
    console.error(err)
    layout(2)
    msg(tr('データを読み込めませんでした。設定と前回の状態の自動保存を停止しました'))
  }
  setupOutput(ctx, () => {
    const sounded = alarm.stopSound()
    return pause() || sounded
  }, visible)
  setupRepair(panes)
  if (ready) persist(snapshot)
  let last = 0
  for (const event of ['pointerdown', 'focusin', 'wheel']) {
    document.addEventListener(event, (e) => {
      const el = e.target.closest?.('[data-channel]')
      if (el) last = Number(el.dataset.channel)
    }, true)
  }
  if (window.mimi) {
    $('#settings').setAttribute('aria-keyshortcuts', 'Control+,')
    out.setAttribute('aria-keyshortcuts', 'Control+M')
    window.addEventListener('keydown', (e) => {
      if (
        !e.ctrlKey || e.altKey || e.metaKey || e.shiftKey || e.repeat || e.isComposing ||
        e.defaultPrevented || $('dialog[open], .queueMenu:popover-open') ||
        e.target.closest?.('textarea,select,input:not([type=range]),[contenteditable=true]')
      ) return
      const key = e.key.toLowerCase()
      if (key === 'm') {
        e.preventDefault()
        mini()
      } else if (!compact && key === ',') {
        e.preventDefault()
        $('#settings').click()
      } else if (!compact && key === 'o') {
        e.preventDefault()
        const target = visible().find((p) => p.index === last) || panes[0]
        $('.plus', target.el).click()
      }
    })
  }
  window.mimi?.onFiles?.((items, failed) => {
    const target = openFiles(visible(), last, items, prefs)
    if (target && target.running) paused.delete(target)
    if (failed) msg(tr('開けないファイルがあります'))
  })
  window.mimi?.onCommand((cmd) => {
    if (cmd === 'group') group()
    if (cmd === 'wake') {
      sleep.check()
      alarm.check()
    }
    if (cmd === 'alarm-stop') alarm.cancel()
    if (cmd === 'sleep-cancel') sleep.cancel()
  })
  document.querySelector('header').inert = false
}
boot()
