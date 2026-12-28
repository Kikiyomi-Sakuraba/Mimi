import { tr } from './i18n.js'
import { icon, msg } from './ui.js'

// Native actions accept only an already-registered file ID or a validated watch URL.
async function source(action, track) {
  try {
    await window.mimi.queueSource(action, track.web || track.id)
    if (action.startsWith('copy')) msg(tr('コピーしました'))
  } catch {
    msg(action.startsWith('copy') ? tr('コピーできませんでした') : tr('開けませんでした'))
  }
}

export function queueMenu({ event, box, row, p, items, targets, edit, send, remove }) {
  const t = items.length === 1 ? items[0] : null
  const menu = document.createElement('div')
  menu.className = 'queueMenu'
  menu.popover = 'auto'
  menu.setAttribute('role', 'menu')
  menu.setAttribute('aria-label', tr('再生キュー'))
  menu.style.setProperty('--a', getComputedStyle(p.el).getPropertyValue('--a'))
  document.body.append(menu)
  const origin = row.getBoundingClientRect()
  const mouse = event.type === 'contextmenu' && !!(event.clientX || event.clientY)
  const x = mouse ? event.clientX : origin.left + 12
  const y = mouse ? event.clientY : origin.top + origin.height / 2
  const abort = new AbortController()
  const options = { signal: abort.signal }
  function close(focus = false) {
    abort.abort()
    if (menu.matches(':popover-open')) menu.hidePopover()
    menu.remove()
    if (focus) (row.isConnected ? row : box).focus({ preventScroll: true })
  }
  menu.addEventListener(
    'toggle',
    (e) => {
      if (e.newState === 'closed') close()
    },
    options,
  )
  window.addEventListener('blur', () => close(), options)
  window.addEventListener('resize', () => close(), options)
  window.addEventListener(
    'keydown',
    (e) => {
      if (e.key === 'F1') close()
    },
    { ...options, capture: true },
  )
  menu.oncontextmenu = (e) => e.preventDefault()

  function position(id) {
    const { width, height } = menu.getBoundingClientRect()
    menu.style.left = Math.max(5, Math.min(x, innerWidth - width - 5)) + 'px'
    menu.style.top = Math.max(5, Math.min(y, innerHeight - height - 5)) + 'px'
    const b = menu.querySelector('[data-action="' + id + '"]') || menu.querySelector('button')
    b.focus({ preventScroll: true })
  }
  function divider() {
    const line = document.createElement('hr')
    menu.append(line)
  }
  function item(id, image, label, action, key = '', navigate = false) {
    const b = document.createElement('button')
    b.type = 'button'
    b.tabIndex = -1
    b.setAttribute('role', 'menuitem')
    b.dataset.action = id
    b.innerHTML = icon(image)
    b.firstElementChild.setAttribute('aria-hidden', 'true')
    b.append(document.createTextNode(label))
    if (key) {
      const tip = document.createElement('span')
      tip.textContent = key
      tip.setAttribute('aria-hidden', 'true')
      b.append(tip)
    }
    b.onclick = () => {
      if (navigate) return action()
      close(true)
      const available = new Set(p.q)
      if (!p.el.hidden && items.every((t) => available.has(t))) action()
    }
    menu.append(b)
  }
  let branch = ''
  function destinations(copy, id, title) {
    branch = id
    menu.replaceChildren()
    item('back', 'back', title, () => root(id), '', true)
    divider()
    for (const target of targets) {
      item('pane' + target.index, 'list', tr('ペイン') + ' ' + (target.index + 1), () => {
        if (!target.el.hidden) send(target, copy)
      })
    }
    position('pane' + targets[0].index)
  }
  function root(focus) {
    branch = ''
    menu.replaceChildren()
    if (t) {
      if (t.missing || t.failed) item('relink', 'folder', tr('ファイルを再指定'), () => p.relink(t))
      else {
        const playing = p.track === t && p.running
        item(
          'play',
          playing ? 'pause' : 'play',
          playing ? tr('一時停止') : tr('再生'),
          () => {
            if (p.track === t) p.toggle()
            else p.load(p.q.indexOf(t), true)
          },
          'Enter',
        )
      }
      item('edit', 'pencil', tr('表示名・再生範囲を編集'), () => edit(p, t))
    } else {
      const count = document.createElement('div')
      count.textContent = items.length + tr('件')
      menu.append(count)
    }
    item('duplicate', 'layers', tr('複製して追加'), () => send(p, true))
    if (targets.length) {
      divider()
      const move = tr('別のペインへ移動'),
        copy = tr('別のペインへコピー')
      item('move', 'flip', move, () => destinations(false, 'move', move), '›', true)
      item('copy', 'layers', copy, () => destinations(true, 'copy', copy), '›', true)
    }
    if (t && window.mimi?.queueSource && !t.sample) {
      divider()
      if (t.web) {
        item('openVideo', 'browser', tr('ブラウザーで開く'), () => source('openVideo', t))
        item('copyURL', 'layers', tr('URLをコピー'), () => source('copyURL', t))
      } else if (t.id) {
        if (!t.missing) item('reveal', 'folder', tr('エクスプローラーで表示'), () => source('reveal', t))
        item('copyPath', 'layers', tr('ファイルパスをコピー'), () => source('copyPath', t))
      }
    }
    divider()
    item('remove', 'x', tr('キューから外す'), remove, 'Del')
    position(focus)
  }
  menu.onkeydown = (e) => {
    const buttons = Array.from(menu.querySelectorAll('button'))
    const index = buttons.indexOf(e.target)
    const n = buttons.length
    if (e.key === 'Delete' && !branch && !e.repeat) menu.querySelector('[data-action=remove]').click()
    else if (e.key === 'ArrowDown') buttons[(index + 1) % n].focus()
    else if (e.key === 'ArrowUp') buttons[(index + n - 1) % n].focus()
    else if (e.key === 'Home') buttons[0].focus()
    else if (e.key === 'End') buttons[n - 1].focus()
    else if (e.key === 'ArrowRight' && ['copy', 'move'].includes(e.target.dataset.action))
      e.target.click()
    else if (branch && ['Escape', 'ArrowLeft'].includes(e.key)) root(branch)
    else if (e.key === 'Escape' || e.key === 'Tab') close(true)
    else return
    e.preventDefault()
    e.stopPropagation()
  }
  menu.showPopover()
  root()
}
