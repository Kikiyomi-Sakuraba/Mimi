import { tr } from './i18n.js'
import { droppedPages } from './drop.js'
import { $, icon, msg, paintSlider } from './ui.js'
import { prefs, applyTheme, changed } from './profile.js'

const native = window.mimi
const base = '#b9a2ff'
const original = [base, '#70ddc4', '#ffb482']
const originalLight = ['#6643bc', '#087666', '#a45413']
const defaults = { opacity: 50, glass: 50, blur: 4, fit: 'cover', anchor: 'center', miniGlass: false }
let picture = ''
function hex(x, fallback) {
  return /^#[a-f\d]{6}$/i.test(x) ? x.toLowerCase() : fallback
}
function rgb(s) {
  return s
    .slice(1)
    .match(/../g)
    .map((k) => parseInt(k, 16) / 255)
}
function css(a) {
  return (
    '#' +
    a
      .map((k) =>
        Math.round(k * 255)
          .toString(16)
          .padStart(2, '0'),
      )
      .join('')
  )
}
function autoColor(seed, i, offset = 0) {
  if (seed === base && !offset) return original[i]
  const [r, g, b] = rgb(seed)
  // Derive complementary accents from the base hue, including for muted base colors.
  const angle = (Math.atan2(Math.sqrt(3) * (g - b), 2 * r - g - b) * 180) / Math.PI
  const hue = angle + (i === 1 ? -94 : 126) + offset
  const l = i === 1 ? 0.65 : 0.75,
    s = i === 1 ? 0.62 : 0.92
  return css(
    [0, 8, 4].map((n) => {
      const k = (n + hue / 30 + 24) % 12
      return l - s * Math.min(l, 1 - l) * Math.max(-1, Math.min(k - 3, 9 - k, 1))
    }),
  )
}
function readable(color, light) {
  const match = original.indexOf(color)
  if (match >= 0) return light ? originalLight[match] : color
  const a = rgb(color)
  for (let step = 0; step <= 100; step++) {
    const b = a.map((x) => x + (((light ? 0 : 1) - x) * step) / 100)
    const y = b.reduce(
      (sum, c, i) =>
        sum + [0.2126, 0.7152, 0.0722][i] * (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4),
      0,
    )
    if (light ? y <= 0.15 : y >= 0.32) return css(b)
  }
}
function palette() {
  const seed = hex(prefs.baseColor, base)
  // Leave explicit choices untouched. Move automatic accents away from any nearby manual color.
  const chosen = original.map((_, i) => hex(prefs.colors?.[i], i === 0 ? seed : null))
  for (const i of [1, 2]) {
    if (chosen[i]) continue
    const taken = chosen.filter(Boolean).map(rgb)
    let best = -1
    for (const turn of [0, 60, -60, 120, -120, 180]) {
      const candidate = autoColor(seed, i, turn)
      const distance = Math.min(
        ...taken.map((other) => Math.hypot(...rgb(candidate).map((v, k) => v - other[k]))),
      )
      if (distance > best) {
        chosen[i] = candidate
        best = distance
      }
      if (distance > 0.35) break
    }
  }
  return [seed, ...chosen]
}
function settings() {
  const p = { ...defaults, ...prefs.wall }
  if (!['cover', 'contain', 'tile'].includes(p.fit)) p.fit = 'cover'
  if (!['center', 'top', 'bottom', 'left', 'right'].includes(p.anchor)) p.anchor = 'center'
  for (const k of ['opacity', 'glass', 'blur'])
    p[k] = Math.min(k === 'blur' ? 32 : 100, Math.max(0, Number(p[k]) || 0))
  return p
}
export function renderLook(doc = document) {
  const light = document.documentElement.dataset.mode === 'light'
  doc.documentElement.dataset.mode = light ? 'light' : 'dark'
  const { body } = doc,
    s = body.style,
    wall = settings()
  const colors = palette().map((x) => readable(x, light))
  s.setProperty('--a', colors[0])
  colors.slice(1).forEach((c, i) => s.setProperty('--channel' + i, c))
  body.classList.toggle('wall', !!picture && wall.opacity > 0)
  body.classList.toggle('wallMini', !!wall.miniGlass)
  s.setProperty('--photo', picture ? 'url("' + picture + '")' : 'none')
  s.setProperty('--opacity', wall.opacity / 100)
  s.setProperty('--solid', 100 - wall.glass + '%')
  s.setProperty('--frost', wall.blur + 'px')
  s.setProperty('--fit', wall.fit === 'tile' ? 'auto' : wall.fit)
  s.setProperty('--repeat', wall.fit === 'tile' ? 'repeat' : 'no-repeat')
  s.setProperty('--anchor', wall.anchor)
}
function browserPicture(value) {
  return new Promise((resolve, reject) => {
    const req = indexedDB.open('mimi-background', 1)
    req.onupgradeneeded = () => req.result.createObjectStore('picture')
    req.onerror = () => reject(req.error)
    req.onsuccess = () => {
      const db = req.result,
        t = db.transaction('picture', 'readwrite'),
        s = t.objectStore('picture')
      const op = value === undefined ? s.get(1) : value === null ? s.delete(1) : s.put(value, 1)
      t.oncomplete = () => {
        db.close()
        resolve(op.result)
      }
      t.onabort = () => {
        db.close()
        reject(t.error)
      }
    }
  })
}
function replacePhoto(bytes) {
  if (picture) URL.revokeObjectURL(picture)
  picture = bytes ? URL.createObjectURL(new Blob([bytes], { type: 'image/webp' })) : ''
  applyTheme()
  window.dispatchEvent(new Event('mimi-photo'))
}
let loading
// File picker and drop use the same conversion and storage. Mixed selections go to the queue.
let writing = false
async function savePhoto(file, notify) {
  if (writing) return notify(tr('背景画像を保存中です'))
  if (file?.size > 40 * 1024 * 1024) return notify(tr('40 MB以下の画像を選択してください'))
  writing = true
  try {
    await loading
    const bytes = file ? await convert(file) : null
    if (native) await native.setPicture(bytes)
    else await browserPicture(bytes)
    replacePhoto(bytes)
    notify(bytes ? tr('背景画像を保存しました') : tr('背景画像を解除しました'))
  } catch {
    notify(tr('画像を保存できません。形式と空き容量を確認してください'))
  } finally {
    writing = false
  }
}
function enablePhotoDrop() {
  const dialog = $('dialog')
  function target() {
    if (document.body.classList.contains('compact')) return null
    if (!dialog.open) return document.body
    if ($('[data-page=wall]:not([hidden])', dialog)) return dialog
  }
  function reset() {
    document.body.classList.remove('photoDrag')
    dialog.classList.remove('photoDrag')
  }
  window.addEventListener(
    'dragover',
    (e) => {
      const root = target(),
        items = e.dataTransfer.items
      if (!root || items.length !== 1 || !items[0].type.startsWith('image/')) return
      e.preventDefault()
      e.stopPropagation()
      e.dataTransfer.dropEffect = 'copy'
      root.classList.add('photoDrag')
    },
    true,
  )
  window.addEventListener(
    'dragleave',
    (e) => {
      if (!e.relatedTarget) reset()
    },
    true,
  )
  window.addEventListener('dragend', reset, true)
  window.addEventListener(
    'drop',
    (e) => {
      reset()
      const root = target(),
        files = [...e.dataTransfer.files]
      if (!root || !files.length) return
      const images = files.filter((f) => /\.(png|jpe?g|webp|avif|bmp)$/i.test(f.name))
      if (root !== dialog && images.length !== files.length) return
      if (
        root !== dialog &&
        native &&
        e.target.closest?.('article') &&
        droppedPages(e.dataTransfer).length
      )
        return
      e.preventDefault()
      e.stopPropagation()
      document.querySelectorAll('article.over').forEach((el) => el.classList.remove('over'))
      const notify = (t) => {
        const line = root === dialog && dialog.open && $('.prefMessage', dialog)
        if (line) line.textContent = t
        else msg(t)
      }
      if (files.length !== 1 || !images.length)
        return notify(tr('背景にする画像を1枚ドロップしてください'))
      savePhoto(images[0], notify)
    },
    true,
  )
}
export function initLook() {
  enablePhotoDrop()
  window.addEventListener('mimi-theme', () => renderLook())
  prefs.wall = settings()
  if (!Array.isArray(prefs.colors)) prefs.colors = [null, null, null]
  prefs.miniWidth = Math.max(380, Math.min(800, Number(prefs.miniWidth) || 460))
  renderLook()
  loading = (native ? native.picture() : browserPicture())
    .then((b) => {
      if (b) replacePhoto(b)
    })
    .catch(() => msg(tr('背景を読み込めませんでした')))
}
async function convert(file) {
  if (file.size > 40 * 1024 * 1024) throw Error('size')
  const bitmap = await createImageBitmap(file)
  const canvas = document.createElement('canvas')
  const scale = Math.min(1, 3840 / Math.max(bitmap.width, bitmap.height))
  canvas.width = Math.max(1, Math.round(bitmap.width * scale))
  canvas.height = Math.max(1, Math.round(bitmap.height * scale))
  canvas.getContext('2d').drawImage(bitmap, 0, 0, canvas.width, canvas.height)
  bitmap.close()
  const blob = await new Promise((resolve) => canvas.toBlob(resolve, 'image/webp', 0.92))
  return new Uint8Array(await blob.arrayBuffer())
}
function range(key, title, min, max, unit, step = 1) {
  return (
    '<label class="lookRange">' +
    title +
    '<input type="range" id="' +
    key +
    '" min="' +
    min +
    '" max="' +
    max +
    '" step="' +
    step +
    '"><output data-unit="' +
    unit +
    '"></output></label>'
  )
}
export const sizingUI =
  (native
    ? `
 <h4>${tr('ペイン数を変更したとき')}</h4>
 <select id="widthMode" aria-label="${tr('ウィンドウ幅')}">
 <option value="window">${tr('ウィンドウ幅を維持')}</option>
 <option value="pane">${tr('ペイン幅を維持')}</option>
 <option value="remember">${tr('ペイン数ごとに幅を記憶')}</option>
 </select>
 <p class="dim widthHelp"></p>`
    : '')
export const miniUI =
  `<h4>${tr('ミニプレーヤー')}</h4>` +
  range('miniWidth', tr('横幅'), 380, 800, 'px', 10)
export const lookUI = `
 <h4 class="flex"><span class="grow">${tr('アクセントカラー')}</span><button class="resetColors">${tr('配色をリセット')}</button></h4>
 <div class="colorRows">${[tr('基本色'), tr('ペイン 1'), tr('ペイン 2'), tr('ペイン 3')]
   .map(
     (title, i) => `
 <div class="colorRow" data-i="${i}">
 <label><input type="color" aria-label="${title}${tr('の色')}">${title}</label>
 ${i ? '<select aria-label="' + title + `${tr('の配色')}"><option value="auto">` + (i === 1 ? tr('基本色を使う') : tr('おまかせ')) + `</option><option value="custom">${tr('色を指定')}</option></select>` : `<small>${tr('共通の操作ボタン')}</small>`}
 <input type="text" aria-label="${title}${tr('のカラーコード')}" maxlength="7" spellcheck="false">
 </div>`,
   )
   .join('')}</div>
 <p class="dim">${tr('色の丸を押すと変更できます。文字と波形はテーマに合わせて明るさを調整します。')}</p>`
export const wallUI = `
 <h4>${tr('背景画像')}</h4>
 <div class="flex photoLine"><div class="photoSample">${icon('picture')}</div>
 <div class="grow"><div class="flex"><button id="pickImage" class="boxed">${tr('画像を選択')}</button><button id="clearImage">${tr('解除')}</button></div><small>${tr('画像をここにドロップできます。')}</small></div></div>
 <div class="flex wallSelect">
 <select aria-label="${tr('表示方法')}" id="fit"><option value="cover">${tr('画面を覆う')}</option><option value="contain">${tr('全体を収める')}</option><option value="tile">${tr('並べる')}</option></select>
 <select aria-label="${tr('表示位置')}" id="anchor"><option value="center">${tr('中央')}</option><option value="top">${tr('上')}</option><option value="bottom">${tr('下')}</option><option value="left">${tr('左')}</option><option value="right">${tr('右')}</option></select></div>
 ${range('opacity', tr('画像の不透明度'), 0, 100, '%')}
 ${range('glass', tr('ペインの透明度'), 0, 100, '%')}
 ${range('blur', tr('すりガラスのぼかし'), 0, 32, 'px')}
 <label class="prefRow"><span class="grow">${tr('ミニプレーヤーにも表示')}</span><input type="checkbox" role="switch" id="miniGlass"></label>
 <div class="actions"><button id="resetWall">${tr('表示設定をリセット')}</button></div>`

export function bindLook(dlg, store, note) {
  const r = (s) => $(s, dlg)
  const rows = Array.from(dlg.querySelectorAll('.colorRow'))
  const sync = () => {
    const colors = palette()
    rows.forEach((row, i) => {
      for (const input of row.querySelectorAll('input')) input.value = colors[i]
      if (i) $('select', row).value = prefs.colors[i - 1] ? 'custom' : 'auto'
    })
  }
  rows.forEach((row, i) => {
    const set = (c) => {
      if (i) prefs.colors[i - 1] = c
      else prefs.baseColor = c
      applyTheme()
      sync()
      changed()
    }
    const color = $('input[type=color]', row),
      code = $('input[type=text]', row)
    color.oninput = () => set(color.value)
    color.onchange = store
    code.onchange = () => {
      const c = hex('#' + code.value.trim().replace(/^#/, ''), null)
      if (!c) {
        sync()
        return note(tr('6桁のカラーコードを入力してください'))
      }
      set(c)
      store()
    }
    code.onkeydown = (e) => {
      if (e.key === 'Enter') code.blur()
    }
    if (i) {
      const select = $('select', row)
      select.onchange = () => {
        set(select.value === 'auto' ? null : color.value)
        store()
      }
    }
  })
  r('.resetColors').onclick = () => {
    prefs.baseColor = base
    prefs.colors = [null, null, null]
    sync()
    applyTheme()
    store()
  }
  sync()
  if (native) {
    const select = r('#widthMode')
    select.value = prefs.widthMode
    const help = () =>
      (r('.widthHelp').textContent = {
        window: tr('同じ幅の中にペインを並べます。'),
        pane: tr('各ペインの幅に合わせて伸縮します。画面の端が上限です。'),
        remember: tr('1・2・3ペインで最後に使った幅にそれぞれ戻します。'),
      }[select.value])
    help()
    select.onchange = () => {
      prefs.widthMode = select.value
      help()
      window.dispatchEvent(new Event('mimi-width'))
      store()
    }
  }
  function wallControls() {
    for (const input of dlg.querySelectorAll('.lookRange input')) {
      const obj = input.id === 'miniWidth' ? prefs : prefs.wall
      input.value = obj[input.id]
      const paint = () => {
        paintSlider(input)
        input.nextElementSibling.textContent = input.value + input.nextElementSibling.dataset.unit
      }
      paint()
      input.oninput = () => {
        obj[input.id] = +input.value
        paint()
        applyTheme()
        changed()
      }
      input.onchange = store
    }
    for (const id of ['fit', 'anchor', 'miniGlass']) {
      const input = r('#' + id),
        key = id === 'miniGlass' ? 'checked' : 'value'
      input[key] = prefs.wall[id]
      input.onchange = () => {
        prefs.wall[id] = input[key]
        applyTheme()
        store()
      }
    }
  }
  wallControls()
  r('#resetWall').onclick = () => {
    prefs.wall = { ...defaults }
    wallControls()
    applyTheme()
    store()
  }
  const pick = r('#pickImage'),
    clear = r('#clearImage')
  const sample = r('.photoSample')
  const refresh = () => {
    clear.disabled = !picture
    sample.classList.toggle('present', !!picture)
  }
  refresh()
  window.addEventListener('mimi-photo', refresh)
  dlg.addEventListener('close', () => window.removeEventListener('mimi-photo', refresh), { once: true })
  async function save(file) {
    pick.disabled = clear.disabled = true
    try {
      await savePhoto(file, (t) => (pick.isConnected ? note(t) : msg(t)))
    } finally {
      pick.disabled = false
      if (pick.isConnected) refresh()
    }
  }
  clear.onclick = () => save(null)
  pick.onclick = async () => {
    if (native) {
      try {
        const bytes = await native.chooseImage()
        if (bytes) await save(new Blob([bytes]))
      } catch {
        note(tr('40 MB以下の画像を選択してください'))
      }
    } else {
      const input = document.createElement('input')
      input.type = 'file'
      input.accept = '.png,.jpg,.jpeg,.webp,.avif,.bmp'
      input.onchange = () => {
        if (input.files.length) save(input.files[0])
      }
      input.click()
    }
  }
}
