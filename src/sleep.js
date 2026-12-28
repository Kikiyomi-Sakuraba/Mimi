import { maxSleepMinutes, sleepClock, sleepPresets } from './sleep-clock.js'
import { sleepAudio } from './sleep-audio.js'
import { tr } from './i18n.js'
import { $, label, icon, show, fmt, msg, paintSlider } from './ui.js'
import { prefs, changed } from './profile.js'

const two = (n) => String(n).padStart(2, '0')
function timeOfDay(end) {
  const t = new Date(end)
  return two(t.getHours()) + ':' + two(t.getMinutes())
}

export function setupSleep(ctx, master, panes, pause, expand) {
  const audio = sleepAudio(ctx, master, panes)
  const title = tr('スリープタイマー')
  const button = $('#sleep')
  button.innerHTML = icon('moon') + '<span></span>'
  label(button, title)
  let lastText = '',
    miniButton,
    dialog
  function render(state) {
    const text = state ? fmt(state.seconds) : ''
    if (lastText !== text) {
      lastText = text
      button.classList.toggle('timed', Boolean(text))
      $('span', button).textContent = text
      label(button, text ? title + ' · ' + text : title)
    }
    if (miniButton) {
      miniButton.hidden = !text
      label(miniButton, button.title)
    }
    if (!dialog?.open || !dialog.classList.contains('sleepRunning')) return
    if (!state) {
      dialog.close()
      return
    }
    $('.sleepLeft', dialog).textContent = text
    $('.sleepEnd', dialog).textContent = timeOfDay(state.deadline)
    $('.sleepArc', dialog).style.strokeDashoffset = String(100 - state.fraction * 100)
  }
  const clock = sleepClock({
    now: () => Date.now(),
    level: (value) => audio.level(value),
    stop: () => {
      pause()
      msg(tr('スリープタイマーが終了しました'))
      audio.expire()
    },
    reset: () => audio.resume(),
    change: (deadline) => window.mimi?.sleepDeadline?.(deadline),
    render,
  })
  function open() {
    clock.check()
    if (clock.deadline) {
      dialog = show(
        title,
        `
        <div class="sleepStatus">
          <svg viewBox="0 0 56 56" aria-hidden="true">
            <circle cx="28" cy="28" r="25" />
            <circle class="sleepArc" cx="28" cy="28" r="25" pathLength="100" stroke-dasharray="100" transform="rotate(-90 28 28)" />
            <g transform="translate(15 15) scale(1.1)">${$('svg', button).innerHTML}</g>
          </svg>
          <div><small>${tr('残り時間')}</small><div class="sleepLeft" role="timer"></div></div>
          <div><small>${tr('終了予定')}</small><div class="sleepEnd"></div></div>
        </div>
        <div class="sleepActions"><button class="boxed sleepCancel">${tr('タイマーを解除')}</button>
        <button class="primary sleepExtend">${tr('10分延長')}</button></div>`,
        'sleepDialog sleepRunning',
      )
      $('.sleepCancel', dialog).onclick = clock.cancel
      $('.sleepExtend', dialog).onclick = clock.extend
      clock.check()
      return
    }
    const presets = sleepPresets(prefs)
    const min = tr('分')
    const formDialog = show(
      title,
      `
      <div class="sleepPresets" role="group" aria-label="${tr('停止までの時間')}">
        ${presets.minutes.map((n) => `<button type="button" data-minutes="${n}" aria-keyshortcuts="F2" aria-describedby="sleepPresetHint">${n} ${min}</button>`).join('')}
      </div>
      <form id="sleepSetup">
        <div class="sleepHelp">
          <small id="sleepPresetHint">${tr('ダブルクリックまたは F2 で時間を編集できます。')}</small>
          <button type="button" class="sleepEditPreset">${icon('pencil')}</button>
        </div>
        <div class="sleepLine">
          <label class="prefRow"><input type="checkbox" role="switch" id="sleepFade">${tr('フェードアウト')}</label>
          <input type="number" required min="1" max="300" id="sleepSeconds" aria-label="${tr('フェードアウト')} (${tr('秒')})">${tr('秒')}
        </div>
        <p class="dim">${tr('指定した時間が経つと、すべてのペインを一時停止します。')}</p>
        <div class="sleepActions"><span>${tr('終了予定')} <b class="sleepEnd"></b></span>
        <button type="submit" class="primary">${tr('開始')}</button></div>
      </form>`,
      'sleepDialog',
    )
    const form = $('#sleepSetup', formDialog),
      group = $('.sleepPresets', formDialog),
      editButton = $('.sleepEditPreset', form),
      fade = $('#sleepFade', form),
      seconds = $('#sleepSeconds', form)
    seconds.value =
      Number.isInteger(prefs.sleepSeconds) && prefs.sleepSeconds >= 1 && prefs.sleepSeconds <= 300
        ? prefs.sleepSeconds
        : 30
    fade.checked = prefs.sleepFade !== false
    const choices = group.querySelectorAll('[data-minutes]')
    const duration = () => presets.minutes[presets.selected]
    function preview() {
      $('.sleepEnd', form).textContent = timeOfDay(Date.now() + duration() * 60000)
    }
    function update() {
      choices.forEach((choice, i) => choice.setAttribute('aria-pressed', i === presets.selected))
      seconds.disabled = !fade.checked
      seconds.max = String(Math.min(300, 60 * duration()))
      if (seconds.valueAsNumber > +seconds.max) seconds.value = seconds.max
      preview()
    }
    function remember() {
      prefs.sleepPresets = presets.minutes.slice()
      prefs.sleepPresetIndex = presets.selected
      prefs.sleepMinutes = duration()
      changed()
    }
    function edit(i) {
      presets.selected = i
      update()
      group.inert = true
      form.hidden = true
      const editor = document.createElement('form')
      editor.id = 'sleepEditor'
      const rangeLabel = tr('停止までの時間') + ' (' + min + ')'
      editor.innerHTML = `
        <p class="dim">${tr('1～720分の範囲で設定できます。')}</p>
        <div class="sleepLine">
          <input type="range" id="sleepRange" aria-label="${rangeLabel}" min="1" max="${maxSleepMinutes}" value="${duration()}">
          <input type="number" id="sleepMinutes" aria-label="${rangeLabel}" required min="1" max="${maxSleepMinutes}" value="${duration()}">${min}
        </div>
        <div class="sleepActions"><button type="button" class="boxed">${tr('キャンセル')}</button>
        <button type="submit" class="primary">${tr('保存')}</button></div>`
      form.after(editor)
      const input = $('#sleepMinutes', editor),
        slider = $('#sleepRange', editor)
      slider.oninput = () => {
        input.value = slider.value
        paintSlider(slider)
      }
      input.oninput = () => {
        if (input.validity.valid) slider.value = input.value
        paintSlider(slider)
      }
      paintSlider(slider)
      input.focus()
      input.select()
      function finish() {
        formDialog.oncancel = null
        editor.remove()
        group.inert = false
        form.hidden = false
        update()
        choices[i].focus()
      }
      $('.boxed', editor).onclick = finish
      formDialog.oncancel = (e) => {
        e.preventDefault()
        finish()
      }
      editor.onsubmit = (e) => {
        e.preventDefault()
        presets.minutes[i] = input.valueAsNumber
        choices[i].dataset.minutes = duration()
        choices[i].textContent = duration() + ' ' + min
        remember()
        finish()
      }
    }
    label(editButton, tr('選択した時間を編集'))
    editButton.onclick = () => edit(presets.selected)
    choices.forEach((choice, i) => {
      choice.onclick = () => {
        presets.selected = i
        update()
      }
      choice.ondblclick = () => edit(i)
      choice.onkeydown = (e) => {
        if (e.key === 'F2') {
          e.preventDefault()
          edit(i)
        }
      }
    })
    fade.onchange = update
    update()
    const refresh = setInterval(preview, 1000)
    formDialog.addEventListener('close', () => clearInterval(refresh), { once: true })
    form.onsubmit = (e) => {
      e.preventDefault()
      if (clock.start(duration(), fade.checked ? seconds.valueAsNumber : 0)) {
        prefs.sleepFade = fade.checked
        if (fade.checked) prefs.sleepSeconds = seconds.valueAsNumber
        remember()
        formDialog.close()
      }
    }
  }
  button.onclick = open
  window.addEventListener('focus', clock.check)
  document.addEventListener('visibilitychange', clock.check)
  return {
    check: clock.check,
    cancel: clock.cancel,
    mount(root) {
      miniButton = root.ownerDocument.createElement('button')
      miniButton.className = 'miniSleep'
      miniButton.innerHTML = icon('moon')
      miniButton.hidden = !clock.deadline
      label(miniButton, button.title)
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
