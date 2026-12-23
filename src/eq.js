import { tr } from './i18n.js'
import { $, icon, btn, msg, show, label } from './ui.js'
import { frequencies, presets, flat, safeEQ, trackKey } from './model.js'

import { readEQ as read, writeEQ as update } from './profile.js'
function userPresets() {
  const data = read('/presets', [])
  return Array.isArray(data)
    ? data
        .filter((x) => typeof x?.[0] === 'string')
        .map(([name, gains]) => [name, safeEQ({ gains }).gains])
    : []
}
function decibels(n) {
  return (n > 0 ? '+' : '') + n
}
const same = (a, b) => a.every((v, i) => v === b[i])

export function setupEQ(root, channel) {
  const pane = $('.equalizer', root),
    open = $('.eq', root)
  pane.innerHTML = `
 <div class="eqbar flex">
  <button class="power boxed" aria-label="${tr('イコライザーを適用')}"></button>
  <select class="grow" aria-label="${tr('EQプリセット')}"></select>
  ${btn('save', tr('新しいプリセットとして保存'))}${btn('trash', tr('自作プリセットを削除'))}
 </div>
 <div class="bands">${frequencies
   .map(
     (freq) => `<label>
 <output></output>
 <div class="fader"><input type="range" min="-6" max="6" step="0.5" aria-label="${freq} Hz" value="0"></div>
 <span>${freq >= 1000 ? freq / 1000 + 'k' : freq}</span>
 </label>`,
   )
   .join('')}</div>
 <div class="eqfooter flex"><label class="flex grow"><input type="checkbox">${tr('この音声のEQを記憶')}</label>
 <small>±6 dB</small>${btn('back', tr('すべての帯域を0 dBに戻す'), '', tr('リセット'))}</div>`
  const select = $('select', pane),
    power = $('.power', pane),
    remember = $('[type=checkbox]', pane)
  const bands = [...pane.querySelectorAll('[type=range]')]
  let options,
    base = flat(),
    beforeTrack = flat(),
    current = flat(),
    key = '',
    chosen = ''
  function menu() {
    options = [...presets, ...userPresets()]
    select.replaceChildren(new Option(tr('カスタム'), '-1'))
    select.options[0].disabled = true
    options.forEach(([name], i) => select.add(new Option(name, String(i))))
    matchPreset()
  }
  function matchPreset() {
    let i = options.findIndex(([name, g]) => name === chosen && same(g, current.gains))
    if (i < 0) i = options.findIndex(([, g]) => same(g, current.gains))
    select.value = String(i)
    $('.trash', pane).hidden = i < presets.length
  }
  function render(edit = false) {
    if (edit) {
      if (remember.checked) {
        if (!update(key, current)) remember.checked = false
      } else base = safeEQ(current)
    }
    channel.eq(current)
    open.classList.toggle('on', current.on)
    label(
      open,
      tr('イコライザーを') +
        (pane.hidden ? tr('開く') : tr('閉じる')) +
        '（' +
        (current.on ? tr('適用中') : tr('オフ')) +
        '）',
    )
    power.classList.toggle('on', current.on)
    power.setAttribute('aria-pressed', current.on)
    power.textContent = current.on ? 'EQ ON' : 'EQ OFF'
    power.title = current.on ? tr('EQをバイパスして原音と比較') : tr('EQを適用')
    matchPreset()
    bands.forEach((input, i) => {
      const gain = current.gains[i],
        db = decibels(gain)
      input.value = gain
      input.setAttribute('aria-valuetext', db + ' dB')
      input.title = frequencies[i] + ' Hz  ' + db + (' ' + tr('dB（ダブルクリックで0）'))
      input.parentElement.style.setProperty('--gain', gain)
      $('output', input.closest('label')).textContent = db
    })
  }
  open.onclick = () => {
    pane.hidden = !pane.hidden
    open.setAttribute('aria-expanded', !pane.hidden)
    if (!pane.hidden) menu()
    label(
      open,
      tr('イコライザーを') +
        (pane.hidden ? tr('開く') : tr('閉じる')) +
        '（' +
        (current.on ? tr('適用中') : tr('オフ')) +
        '）',
    )
  }
  power.onclick = () => {
    current.on = !current.on
    render(true)
  }
  $('.back', pane).onclick = () => {
    current.gains = flat().gains
    chosen = ''
    render(true)
  }
  bands.forEach((input, i) => {
    input.oninput = () => {
      current.gains[i] = +input.value
      current.on = true
      render(true)
    }
    input.ondblclick = () => {
      input.value = 0
      input.oninput()
    }
  })
  remember.onchange = () => {
    if (!update(key, remember.checked ? current : null)) {
      remember.checked = !remember.checked
      return
    }
    msg(
      remember.checked
        ? tr('この音声のEQを記憶します')
        : tr('記憶を解除しました。ペインの設定に戻ります'),
    )
    if (remember.checked) base = safeEQ(beforeTrack)
    else {
      current = safeEQ(base)
      render()
    }
  }
  select.onchange = () => {
    const [name, gains] = options[+select.value]
    chosen = name
    current = safeEQ({ on: true, gains })
    render(true)
  }
  $('.save', pane).onclick = () => {
    const snapshot = [...current.gains]
    const dlg = show(
      tr('EQプリセットを保存'),
      `<form class="flex"><input type="text" class="grow" placeholder="${tr('プリセット名')}" maxlength="40" required autofocus><button class="primary">${tr('保存')}</button></form><p class="dim">${tr('10バンドの値を保存し、全ペインから呼び出せます。')}</p>`,
    )
    $('form', dlg).onsubmit = (e) => {
      e.preventDefault()
      const name = $('input', dlg).value.trim(),
        user = userPresets()
      if (!name || presets.some(([k]) => k === name)) {
        $('p', dlg).textContent = tr('別の名前を入力してください')
        return
      }
      if (user.some(([k]) => k === name) && !confirm(tr('同名のプリセットを上書きしますか？'))) return
      dlg.close()
      if (update('/presets', [...user.filter(([k]) => k !== name), [name, snapshot]])) {
        chosen = name
        window.dispatchEvent(new Event('mimi-presets'))
        msg(tr('プリセットを保存しました'))
      }
    }
  }
  $('.trash', pane).onclick = () => {
    if (+select.value < presets.length) return
    const name = options[+select.value][0]
    if (
      confirm('「' + name + tr('」を削除しますか？')) &&
      update(
        '/presets',
        userPresets().filter(([k]) => k !== name),
      )
    )
      window.dispatchEvent(new Event('mimi-presets'))
  }
  window.addEventListener('mimi-presets', menu)
  menu()
  return {
    select(track, playlistEQ, snapshot, resumeEQ = false) {
      if (playlistEQ) base = safeEQ(playlistEQ)
      beforeTrack = safeEQ(base)
      key = '/file/' + trackKey(track)
      const saved = track ? read(key, null) : null
      remember.disabled = !track || !!track.missing
      remember.checked = !!saved && (!snapshot || resumeEQ)
      current = safeEQ(snapshot || saved || base)
      render()
    },
    paneEQ: () => safeEQ(base),
    snapshot: () => safeEQ(current),
  }
}
