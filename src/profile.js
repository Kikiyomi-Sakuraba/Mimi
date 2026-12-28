import { tr } from './i18n.js'
import { msg } from './ui.js'
const native = window.mimi
const key = 'mimi.prefs.v1',
  prefix = 'mimi.eq.v1'
const defaults = {
  theme: 'system',
  openTarget: 'first',
  openMode: 'play',
  webWindow: true,
  urlStart: false,
  language: 'system',
  localArt: true,
  videoArt: true,
  restore: !!native,
  tray: false,
  sink: '',
  widthMode: 'window',
  miniWidth: 460,
  remaining: [false, false, false],
}
export const prefs = { ...defaults }
let eq = {},
  getState,
  dir = '',
  timer,
  last = '',
  active = false
export const dataDirectory = () => dir
export let portable = false
export function copyRepairEQ(copies) {
  for (const [key, value] of Object.entries(copies || {}))
    if (key.startsWith(prefix + '/file/') && typeof value === 'string') eq[key] ??= value
}
export function readEQ(id, fallback) {
  try {
    return JSON.parse(eq[prefix + id]) ?? fallback
  } catch {
    return fallback
  }
}
export function writeEQ(id, value) {
  const k = prefix + id
  try {
    if (value === null) {
      if (!native) localStorage.removeItem(k)
      delete eq[k]
    } else {
      const text = JSON.stringify(value)
      if (!native) localStorage.setItem(k, text)
      eq[k] = text
    }
    changed()
    return true
  } catch {
    msg(tr('EQを保存できませんでした'))
    return false
  }
}
// Keep the v0.2 playlist database untouched. In the browser copy audio only when
// the queue actually changes and the user has explicitly enabled resume.
function browserDB(operation) {
  return new Promise((resolve, reject) => {
    const req = indexedDB.open('mimi-session', 1)
    req.onupgradeneeded = () => req.result.createObjectStore('state')
    req.onerror = reject
    req.onsuccess = () => {
      const db = req.result,
        tr = db.transaction('state', 'readwrite')
      const read = operation(tr.objectStore('state'))
      tr.oncomplete = () => {
        db.close()
        resolve(read?.())
      }
      tr.onabort = () => {
        db.close()
        reject(tr.error)
      }
    }
  })
}
let previousFiles = []
async function readSession() {
  const [state, files] = await browserDB((store) => {
    const meta = store.get('meta'),
      files = store.get('files')
    return () => [meta.result, files.result]
  })
  if (!state) return null
  if (!files || state.q.length !== files.length) throw Error('Invalid session')
  previousFiles = files
  state.q.forEach((t, i) => {
    t.file = files[i]
  })
  return state
}
async function writeSession(session) {
  if (!session) {
    await browserDB((store) => {
      store.clear()
    })
    previousFiles = []
    return
  }
  const files = session.q.map((t) => t.file)
  const replace = files.length !== previousFiles.length || files.some((f, i) => f !== previousFiles[i])
  const q = session.q.map(({ file, ...t }) => t)
  await browserDB((store) => {
    if (replace || files.length === 0) store.put(files, 'files')
    store.put({ ...session, q }, 'meta')
  })
  previousFiles = files
}
export async function startup() {
  let state = null,
    warning = ''
  if (native) {
    const storage = await native.storage()
    dir = storage.dir
    portable = storage.portable
  }
  if (!portable) {
    try {
      for (const k of Object.keys(localStorage))
        if (k.startsWith(prefix + '/')) eq[k] = localStorage.getItem(k)
    } catch {}
  }
  if (native) {
    const data = await native.start(eq)
    eq = data.eq || {}
    Object.assign(prefs, data.prefs)
    state = data.session
    warning = data.warning
  } else {
    try {
      Object.assign(prefs, JSON.parse(localStorage.getItem(key) || '{}'))
    } catch {}
    if (prefs.restore)
      try {
        state = await readSession()
      } catch {
        warning = tr('前回の状態を読み込めませんでした')
      }
  }
  if (!['dark', 'light', 'system'].includes(prefs.theme)) prefs.theme = 'system'
  prefs.remaining = [0, 1, 2].map((i) => prefs.remaining?.[i] === true)
  applyTheme()
  if (warning) msg(warning)
  return state
}
export function applyTheme() {
  const media = matchMedia('(prefers-color-scheme:light)')
  const light = prefs.theme === 'light' || (prefs.theme === 'system' && media.matches)
  document.documentElement.dataset.mode = light ? 'light' : 'dark'
  window.dispatchEvent(new Event('mimi-theme'))
}
matchMedia('(prefers-color-scheme:light)').addEventListener('change', applyTheme)

let queue = Promise.resolve()
export function saveNow() {
  clearTimeout(timer)
  if (!active) return Promise.reject(Error('Profile unavailable'))
  const task = async () => {
    if (native) prefs.widths = await native.widthState()
    const session = prefs.restore ? getState() : null
    const data = { prefs, eq, session }
    const hash = JSON.stringify(data, (k, v) => (k === 'file' ? undefined : v))
    if (hash === last && (!session || native || session.q.every((t, i) => t.file === previousFiles[i])))
      return
    if (native) await native.persist(data)
    else {
      const old = JSON.parse(localStorage.getItem(key) || '{}')
      if (prefs.restore || old.restore) await writeSession(session)
      localStorage.setItem(key, JSON.stringify(prefs))
    }
    last = hash
  }
  const next = queue.then(task)
  queue = next.catch(() =>
    msg(tr('設定または再生状態を保存できませんでした。保存領域を確認してください')),
  )
  return next
}
export function changed() {
  if (!active) return
  clearTimeout(timer)
  timer = setTimeout(() => saveNow(), 400)
}
export function persist(getSnapshot) {
  getState = getSnapshot
  active = true
  window.mimiSaveForExit = saveNow
  for (const k of ['change', 'click', 'drop', 'keyup', 'pointerup'])
    document.addEventListener(k, changed, true)
  setInterval(() => {
    if (prefs.restore) saveNow()
  }, 8000)
  document.addEventListener('visibilitychange', () => {
    if (document.hidden) saveNow()
  })
  window.addEventListener('pagehide', saveNow)
  changed()
}
