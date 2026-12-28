import { alarmClock, alarmPresets, nextAlarm } from './alarm-clock.js'
import { alarmSound } from './alarm-sound.js'
import { $, icon, label, show, paintSlider, msg } from './ui.js'
import { pick, fromFiles } from './library.js'
import { prefs, changed } from './profile.js'
import { tr } from './i18n.js'

function hhmm(at) {
  const d = new Date(at)
  return [d.getHours(), d.getMinutes()].map((n) => String(n).padStart(2, '0')).join(':')
}
function minutesOfDay(time) {
  const [h, m] = time.split(':').map(Number)
  return h * 60 + m
}
function clockTime(minutes) {
  return [Math.floor(minutes / 60), minutes % 60].map((n) => String(n).padStart(2, '0')).join(':')
}
function scheduled(at) {
  return (
    (new Date(at).toDateString() === new Date(Date.now()).toDateString() ? tr('今日') : tr('明日')) +
    ' ' +
    hhmm(at)
  )
}
const title = tr('目覚まし')
const builtin = tr('内蔵アラーム音')
const defaultVolume = 20,
  normalMax = 50
const validFade = (n) => Number.isInteger(n) && n >= 1 && n <= 300
function audioStatus(status, track) {
  if (status === 'error') return tr('設定から出力先を確認してください')
  if (status === 'loading') return tr('読み込み中')
  if (status === 'fallback') return tr('音源を再生できないため、内蔵音を鳴らしています。')
  return track?.name || builtin
}

export function setupAlarm(ctx, expand) {
  const button = $('#alarm')
  button.innerHTML = icon('alarm') + '<span></span>'
  label(button, title)
  let source, volume, fadeSeconds, armedValue, miniButton, settings, alert, sound, preview, stopPreview
  function display(at, ringing) {
    const name = at ? title + ' · ' + scheduled(at) : title
    label(button, name)
    $('span', button).textContent = at ? hhmm(at) : ''
    button.classList.toggle('timed', !!at)
    if (miniButton) {
      miniButton.hidden = !at
      label(miniButton, name)
    }
    window.mimi?.alarmState?.(at, ringing)
  }
  function silence() {
    sound?.stop()
    sound = null
    alert?.close()
    alert?.remove()
    alert = null
  }
  const clock = alarmClock({
    changed: display,
    silence,
    fire: async (at) => {
      stopPreview?.()
      if (settings?.open && settings.classList.contains('alarmSettings')) settings.close()
      alert = document.createElement('dialog')
      alert.className = 'alarmRing'
      alert.setAttribute('role', 'alertdialog')
      alert.setAttribute('aria-label', title)
      alert.innerHTML = `<div class="alarmBadge">${icon('alarm')}</div>
      <h3>${title}</h3><div class="alarmLarge">${hhmm(at)}</div>
      <p class="alarmMessage" role="status"></p>
      <div class="alarmButtons"><button class="boxed snooze">${tr('5分後にもう一度')}</button>
      <button class="primary stopAlarm" autofocus>${tr('目覚ましを止める')}</button></div>`
      const ring = alert
      $('button.snooze', ring).onclick = clock.snooze
      $('.stopAlarm', ring).onclick = clock.stop
      ring.oncancel = (e) => {
        e.preventDefault()
        clock.stop()
      }
      sound = alarmSound(
        ctx,
        source,
        volume,
        (s) => ($('.alarmMessage', ring).textContent = audioStatus(s, source)),
        fadeSeconds,
      )
      await expand()
      if (alert !== ring) return
      document.body.append(ring)
      ring.showModal()
    },
  })
  function cancel() {
    clock.stop()
    if (settings?.open && settings.classList.contains('alarmSettings')) settings.close()
  }
  function open() {
    clock.check()
    if (clock.ringing) return
    const m = tr('分')
    const remembered = prefs.alarm || {}
    let mode = remembered.mode === 'delay' ? 'delay' : 'time'
    const presets = { time: alarmPresets(remembered, 'time'), delay: alarmPresets(remembered, 'delay') }
    let track = window.mimi ? prefs.alarmTrack : source
    const dlg = (settings = show(
      title,
      `
    ${clock.deadline ? `<div class="alarmActive">${tr('設定中')} · ${scheduled(clock.deadline)} · ${volume}%</div>` : ''}
    <div class="alarmModes">
      <button type="button" data-mode="time">${tr('時刻を指定')}</button>
      <button type="button" data-mode="delay">${tr('今からの時間')}</button>
    </div>
    <div class="alarmChoices sleepPresets" role="group"></div>
    <form id="alarmForm">
      <div class="sleepHelp">
        <small id="alarmPresetHint">${tr('ダブルクリックまたは F2 で時間を編集できます。')}</small>
        <button type="button" class="alarmEditPreset sleepEditPreset">${icon('pencil')}</button>
      </div>
      <div class="alarmSource">
        <button type="button" class="boxed pickAlarm">${icon('folder')}<span class="cut grow"></span></button>
        <button type="button" class="resetAlarm" title="${tr('内蔵音に戻す')}" aria-label="${tr('内蔵音に戻す')}">${icon('x')}</button>
        <button type="button" class="boxed previewAlarm"></button>
      </div>
      <div class="alarmLevel">
        ${icon('sound')}<input type="range" min="1" max="50" id="alarmVolume" aria-label="${tr('目覚ましの音量')}">
        <output for="alarmVolume"></output>
        <button type="button" class="boxed alarmLimit"></button>
      </div>
      <div class="sleepLine">
        <label class="prefRow"><input type="checkbox" role="switch" id="alarmFade">${tr('フェードイン')}</label>
        <input type="number" required min="1" max="300" id="alarmSeconds" aria-label="${tr('フェードイン')} (${tr('秒')})">${tr('秒')}
      </div>
      <div class="alarmAdvice">
        <div role="status" class="alarmMessage"></div>
        <div>${tr('全体音量とは独立しています。音源を再生できない場合は内蔵音を鳴らします。')}</div>
        <div>${tr('Mimiの起動中に1回鳴ります。PCのスリープ中に時刻を過ぎると、復帰時に鳴ります。')}</div>
      </div>
      <div class="alarmButtons">
        <div><small>${tr('鳴る時刻')}</small><b class="alarmDue"></b></div>
        <button type="button" class="boxed cancelAlarm">${tr('解除')}</button>
        <button type="submit" class="primary">${clock.deadline ? tr('変更') : tr('セットする')}</button>
      </div>
    </form>`,
      'alarmSettings',
    ))
    const q = (selector) => $(selector, dlg)
    const form = q('#alarmForm'),
      modes = q('.alarmModes'),
      choices = q('.alarmChoices'),
      editButton = q('.alarmEditPreset'),
      fade = q('#alarmFade'),
      seconds = q('#alarmSeconds')
    const level = q('#alarmVolume'),
      limit = q('.alarmLimit'),
      note = q('.alarmMessage'),
      test = q('.previewAlarm')
    const file = q('.pickAlarm'),
      reset = q('.resetAlarm')
    fade.checked = remembered.fade !== false
    seconds.value = validFade(remembered.seconds) ? remembered.seconds : 60
    seconds.disabled = !fade.checked
    fade.onchange = () => {
      seconds.disabled = !fade.checked
    }
    const value = (key = mode) => presets[key].values[presets[key].index]
    let edited = false
    // Preserve a running delay or snooze on volume-only updates. A preset can
    // have been edited and saved since arming without changing the deadline.
    const due = () =>
      clock.deadline && !edited && armedValue === value()
        ? clock.deadline
        : nextAlarm(Date.now(), mode, value())
    function refresh() {
      const at = due()
      q('.alarmDue').textContent = at ? scheduled(at) : '—'
      q('button[type=submit]').disabled = !at
    }
    function remember(options = {}) {
      prefs.alarm = {
        ...remembered,
        ...options,
        mode,
        time: value('time'),
        delay: value('delay'),
        times: presets.time.values.slice(),
        delays: presets.delay.values.slice(),
        timeIndex: presets.time.index,
        delayIndex: presets.delay.index,
      }
      changed()
    }
    function select(index) {
      presets[mode].index = index
      for (const [i, button] of Array.from(choices.children).entries())
        button.setAttribute('aria-pressed', i === index)
      refresh()
    }
    function edit(index) {
      endPreview()
      select(index)
      modes.inert = choices.inert = true
      form.hidden = true
      const editor = document.createElement('form')
      editor.id = 'alarmEditor'
      const time = mode === 'time'
      const name = time ? tr('時刻を指定') : tr('今からの時間') + ' (' + m + ')'
      editor.innerHTML = `
        <div class="alarmAdvice">${time ? tr('24時間表記で入力してください（00:00～23:59）。') : tr('1～720分の範囲で設定できます。')}</div>
        <div class="sleepLine">
          <input type="range" id="alarmRange" aria-label="${name}" min="${time ? 0 : 1}" max="${time ? 1439 : 720}">
          ${
            time
              ? `<input id="alarmTime" type="text" aria-label="${name}" required placeholder="HH:MM" pattern="([01][0-9]|2[0-3]):[0-5][0-9]">`
              : `<input id="alarmDelay" type="number" aria-label="${name}" required min="1" max="720">${m}`
          }
        </div>
        <div class="alarmButtons">
          <button type="button" class="boxed">${tr('キャンセル')}</button>
          <button type="submit" class="primary">${tr('保存')}</button>
        </div>`
      form.after(editor)
      const input = q(time ? '#alarmTime' : '#alarmDelay')
      const slider = q('#alarmRange')
      function sync() {
        if (!input.validity.valid) return
        slider.value = time ? minutesOfDay(input.value) : input.value
        slider.setAttribute('aria-valuetext', time ? input.value : input.value + ' ' + m)
        paintSlider(slider)
      }
      slider.oninput = () => {
        input.value = time ? clockTime(+slider.value) : slider.value
        sync()
      }
      input.value = value()
      input.oninput = sync
      sync()
      input.focus()
      input.select()
      function finish() {
        dlg.oncancel = null
        editor.remove()
        modes.inert = choices.inert = false
        form.hidden = false
        renderChoices()
        choices.children[index].focus()
      }
      $('.boxed', editor).onclick = finish
      dlg.oncancel = (event) => {
        event.preventDefault()
        finish()
      }
      editor.onsubmit = (event) => {
        event.preventDefault()
        presets[mode].values[index] = time ? input.value : input.valueAsNumber
        edited = true
        remember()
        finish()
      }
    }
    function renderChoices() {
      for (const b of modes.children) b.setAttribute('aria-pressed', b.dataset.mode === mode)
      choices.setAttribute('aria-label', mode === 'time' ? tr('時刻を指定') : tr('今からの時間'))
      choices.replaceChildren()
      presets[mode].values.forEach((v, i) => {
        const b = document.createElement('button')
        b.type = 'button'
        b.setAttribute('aria-keyshortcuts', 'F2')
        b.setAttribute('aria-describedby', 'alarmPresetHint')
        b.textContent = v + (mode === 'time' ? '' : ' ' + m)
        b.value = v
        b.onclick = () => {
          edited = true
          select(i)
        }
        b.ondblclick = () => edit(i)
        b.onkeydown = (event) => {
          if (event.key === 'F2') {
            event.preventDefault()
            edit(i)
          }
        }
        choices.append(b)
      })
      select(presets[mode].index)
    }
    label(editButton, tr('選択した時間を編集'))
    editButton.onclick = () => edit(presets[mode].index)
    for (const b of modes.children)
      b.onclick = () => {
        edited = true
        mode = b.dataset.mode
        renderChoices()
      }
    renderChoices()
    q('.cancelAlarm').hidden = !clock.deadline
    q('.cancelAlarm').onclick = cancel

    function renderSource() {
      $('span', file).textContent = track?.name || builtin
      label(file, tr('音声または動画を選択') + ' · ' + (track?.name || builtin))
      reset.hidden = !track
    }
    renderSource()
    let endTest
    function endPreview() {
      preview?.stop()
      preview = null
      clearTimeout(endTest)
      note.textContent = ''
      test.innerHTML = icon('play') + tr('試聴')
    }
    stopPreview = endPreview
    endPreview()
    async function choose(action) {
      endPreview()
      try {
        const [chosen] = await action()
        if (!dlg.open || !form.isConnected) return
        if (chosen) {
          track = chosen
          renderSource()
        }
      } catch {
        note.textContent = tr('開けませんでした')
      }
    }
    file.onclick = () => choose(() => pick(true))
    reset.onclick = () => {
      endPreview()
      track = null
      renderSource()
    }
    file.ondragover = (e) => {
      e.preventDefault()
      e.dataTransfer.dropEffect = 'copy'
    }
    file.ondrop = (e) => {
      e.preventDefault()
      e.stopPropagation()
      if (e.dataTransfer.files.length) choose(() => fromFiles([e.dataTransfer.files[0]]))
    }
    function updateVolume() {
      q('output').textContent = level.value + '%'
      paintSlider(level)
      preview?.volume(+level.value)
      limit.textContent = +level.max === normalMax ? tr('上限を解除') : tr('上限を戻す')
      q('output').classList.toggle('loud', +level.value > normalMax)
    }
    const saved = clock.deadline ? volume : remembered.volume
    if (clock.deadline && volume > normalMax) level.max = 100
    level.value = Number.isInteger(saved) && saved > 0 ? Math.min(+level.max, saved) : defaultVolume
    level.oninput = updateVolume
    limit.onclick = () => {
      if (+level.max === normalMax) {
        endPreview()
        if (
          !confirm(
            tr(
              '大きな音が出るおそれがあります。ヘッドホンを外し、出力先の音量を確認してください。今回だけ上限を50％から100％に変更しますか？',
            ),
          )
        )
          return
        level.max = 100
      } else level.max = normalMax
      updateVolume()
    }
    updateVolume()
    test.onclick = () => {
      if (preview) return endPreview()
      test.innerHTML = icon('pause') + tr('停止')
      preview = alarmSound(
        ctx,
        track,
        +level.value,
        (s) => {
          note.textContent = audioStatus(s, track)
        },
        0.5,
      )
      endTest = setTimeout(endPreview, 8000)
    }
    const refreshTick = setInterval(refresh, 1000)
    dlg.addEventListener(
      'close',
      () => {
        clearInterval(refreshTick)
        if (stopPreview === endPreview) {
          endPreview()
          stopPreview = null
        }
      },
      { once: true },
    )
    form.onsubmit = (e) => {
      e.preventDefault()
      const at = due()
      if (
        !at ||
        clock.ringing ||
        !level.validity.valid ||
        form.hidden ||
        (fade.checked && !validFade(seconds.valueAsNumber))
      )
        return
      endPreview()
      ctx.resume().catch(() => msg(tr('設定から出力先を確認してください')))
      if (!clock.arm(at)) return
      armedValue = value()
      source = track
      volume = +level.value
      fadeSeconds = fade.checked ? seconds.valueAsNumber : 0
      prefs.alarmTrack = window.mimi && source ? { id: source.id, name: source.name } : null
      remember({
        volume: Math.min(normalMax, volume),
        fade: fade.checked,
        ...(validFade(seconds.valueAsNumber) ? { seconds: seconds.valueAsNumber } : {}),
      })
      dlg.close()
      msg(title + ' · ' + scheduled(at))
    }
  }
  button.onclick = open
  window.addEventListener('focus', clock.check)
  document.addEventListener('visibilitychange', clock.check)
  return {
    cancel,
    check: clock.check,
    stopSound() {
      const playing = clock.ringing || !!preview
      stopPreview?.()
      if (clock.ringing) clock.stop()
      return playing
    },
    mount(root) {
      miniButton = root.ownerDocument.createElement('button')
      miniButton.className = 'miniAlarm'
      miniButton.innerHTML = icon('alarm')
      label(miniButton, button.title)
      miniButton.hidden = !clock.deadline
      miniButton.onclick = async () => {
        await expand()
        open()
      }
      root.append(miniButton)
    },
    detach() {
      miniButton = null
    },
  }
}
