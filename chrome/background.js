(function(){const browser={i18n:chrome.i18n,windows:chrome.windows,storage:chrome.storage,tabs:chrome.tabs,runtime:{getURL:path=>chrome.runtime.getURL(path),sendMessage:m=>chrome.runtime.sendMessage(m),onMessage:{addListener:fn=>chrome.runtime.onMessage.addListener((m,s,reply)=>{Promise.resolve(fn(m,s)).then(reply,()=>reply(null));return true})}}};
// No general tab access. Only control tabs created for an active Mimi session.
const tabs = browser.tabs
let connection = null
const pages =
  /^https:\/\/www\.(?:youtube\.com\/watch\?v=[\w-]{11}|nicovideo\.jp\/watch\/(?:sm|so|nm)?\d{1,15}|bilibili\.com\/video\/BV[a-zA-Z0-9]{10}\/(?:\?p=[1-9]\d{0,4})?)$/
// Shared by the local importer, the tab monitor and the content script.
function biliPage(url) {
  const id = url.pathname.match(
    /^\/(?:[a-z]{2,3}(?:-[a-zA-Z]{2,4})?\/)?video\/(BV[a-zA-Z0-9]{10})\/?$/,
  )?.[1]
  const part = url.searchParams.get('p') ?? '1'
  if (!id || !/^[1-9]\d{0,4}$/.test(part) || url.searchParams.getAll('p').length > 1) return
  return { id, part }
}
function same(url, web) {
  if (!url || !web) return false
  try {
    const u = new URL(url),
      w = new URL(web)
    if (u.origin !== w.origin || u.username || u.password) return false
    if (w.hostname === 'www.bilibili.com') {
      const a = biliPage(u),
        b = biliPage(w)
      return !!a && !!b && a.id === b.id && a.part === b.part
    }
    return (
      u.pathname.replace(/\/$/, '') === w.pathname.replace(/\/$/, '') &&
      u.searchParams.get('v') === w.searchParams.get('v')
    )
  } catch {
    return false
  }
}
function report(job, state, data = {}) {
  if (job.socket.readyState === 1)
    job.socket.send(JSON.stringify({ pane: job.pane, id: job.id, ...data, state }))
}
async function relinquish(job) {
  if (job.protected) {
    job.protected = false
    try {
      await tabs.update(job.tab, { autoDiscardable: true })
    } catch {}
  }
}
// Store only geometry, never reuse an unverified browser window.
const layouts = new Map()
async function closePlayback(job) {
  let tab = await tabs.get(job.tab)
  // Firefox can return a provisional document while the first navigation commits.
  for (
    let i = 0;
    i < 15 && !job.attached && (!tab.url || tab.url === 'about:blank') && tab.status === 'loading';
    i++
  ) {
    await new Promise((resolve) => setTimeout(resolve, 80))
    tab = await tabs.get(job.tab)
  }
  if (!same(tab.url, job.web)) return false
  if (job.windowId != null && tab.windowId === job.windowId) {
    const win = await browser.windows.get(job.windowId, { populate: true })
    const owned = win.tabs.find((t) => t.id === job.tab)
    if (!owned || !same(owned.url, job.web)) return false
    if (win.type === 'popup' && win.tabs.length === 1 && !owned.pinned) {
      if (win.state === 'normal' && [win.width, win.height, win.left, win.top].every(Number.isInteger)) {
        const { width, height, left, top } = win
        layouts.set(job.pane, { width, height, left, top })
      }
      // Removing only the last tab can leave a blank window in Firefox.
      await browser.windows.remove(job.windowId)
      return true
    }
    if (owned.pinned) return false
  }
  if (tab.pinned) return false
  await tabs.remove(job.tab)
  return true
}
async function release(job) {
  if (job.closed) return
  job.closed = true
  clearInterval(job.interval)
  try {
    if (!(await closePlayback(job))) {
      await relinquish(job)
      return report(job, 'lost')
    }
    report(job, 'closed')
  } catch {
    report(job, 'lost')
  }
}
// Never pass external URLs to Mimi. Decode only on the extension side.
// A failed first image must not suppress later metadata. No URLs in diagnostics.
async function tryPosters(job, candidates) {
  const art = (job.art ??= { seen: new Set(), start: Date.now() })
  if (art.busy || job.requested) return
  art.busy = true
  try {
    for (const raw of candidates) {
      if (job.closed || job.art !== art || !job.config.thumbnail) return
      if (art.seen.has(raw) || art.seen.size >= 8) continue
      art.seen.add(raw)
      let status
      try {
        status = await thumbnail(job, raw, art)
      } catch {
        status = 'network'
      }
      if (status === 'ok') {
        if (job.art === art) job.requested = true
        art.status = status
        return
      }
      if (status !== 'host' || !art.status) art.status = status
    }
    if (Date.now() - art.start > 15000 || art.seen.size >= 8) {
      art.status ||= 'none'
      if (job.art === art) job.requested = true
    }
  } finally {
    art.busy = false
  }
}
async function thumbnail(job, raw, art) {
  const u = new URL(raw)
  const yt = job.web.startsWith('https://www.youtube.com/')
  const allowed = job.web.includes('bilibili.com')
    ? ['i0.hdslb.com', 'i1.hdslb.com', 'i2.hdslb.com']
    : yt
      ? ['i.ytimg.com', 'i9.ytimg.com']
      : ['nicovideo.cdn.nimg.jp', 'tn.smilevideo.jp', 'img.cdn.nimg.jp']
  if (u.protocol !== 'https:' || u.username || u.password || u.port || !allowed.includes(u.hostname))
    return 'host'
  const response = await fetch(u.href, {
    credentials: 'omit',
    redirect: 'error',
    referrerPolicy: 'no-referrer',
    cache: 'no-store',
    signal: AbortSignal.timeout(8000),
  })
  if (!response.ok) return 'HTTP ' + response.status
  if (!/^image\/(jpeg|png|webp|avif)\b/i.test(response.headers.get('content-type') || '')) return 'format'
  const reader = response.body.getReader()
  const chunks = []
  let size = 0
  while (true) {
    const { done, value } = await reader.read()
    if (done) break
    size += value.length
    if (size > 4 * 1024 * 1024) {
      await reader.cancel()
      return 'size'
    }
    chunks.push(value)
  }
  let bitmap
  try {
    bitmap = await createImageBitmap(new Blob(chunks, { type: response.headers.get('content-type') }))
  } catch {
    return 'format'
  }
  const canvas =
    typeof document === 'undefined' ? new OffscreenCanvas(144, 144) : document.createElement('canvas')
  canvas.width = canvas.height = 144
  const side = Math.min(bitmap.width, bitmap.height)
  canvas
    .getContext('2d')
    .drawImage(bitmap, (bitmap.width - side) / 2, (bitmap.height - side) / 2, side, side, 0, 0, 144, 144)
  bitmap.close()
  const image = canvas.toDataURL
    ? canvas.toDataURL('image/jpeg', 0.83)
    : 'data:image/jpeg;base64,' +
      btoa(
        String.fromCharCode(
          ...new Uint8Array(
            await (await canvas.convertToBlob({ type: 'image/jpeg', quality: 0.83 })).arrayBuffer(),
          ),
        ),
      )
  if (image.length >= 60000) return 'size'
  if (!job.closed && job.art === art && job.config.thumbnail) report(job, 'thumbnail', { image })
  return 'ok'
}
async function poll(job) {
  if (job.closed || job.busy) return
  job.busy = true
  try {
    const tab = await tabs.get(job.tab)
    if (!same(tab.url, job.web)) {
      if ((!tab.url || tab.url === 'about:blank') && Date.now() - job.at < 12000) {
        job.attached = false
        return
      }
      clearInterval(job.interval)
      await relinquish(job)
      job.closed = true
      report(job, 'lost')
      return
    }
    if (!job.attached) {
      await chrome.scripting.executeScript({target:{tabId:job.tab},files:['player.js'],injectImmediately:true})
      job.attached = true
    }
    const request = {
      web: job.web,
      config: job.config,
      poster: !job.requested && !job.art?.busy,
      confirm: job.confirm,
      action: job.action,
      volume: job.volume,
      time: job.time,
    }
    const result = await tabs.sendMessage(job.tab, request)
    if (!result) {
      job.attached = false
      return
    }
    if (job.fallback && !result.notice)
      result.notice = '専用ウィンドウを開けなかったため通常タブで再生しています'
    for (const key of ['action', 'time', 'volume', 'confirm'])
      if (job[key] === request[key]) delete job[key]
    if (job.closed) return
    if (result?.state === 'lost') {
      job.closed = true
      clearInterval(job.interval)
      await relinquish(job)
    }
    if (result?.poster) {
      if (!job.requested && job.config.thumbnail) {
        void tryPosters(job, result.poster)
      }
      delete result.poster
    }
    if (result) report(job, result.state, result)
  } catch {
    job.attached = false
    if (Date.now() - job.at > 15000 && !job.closed) report(job, 'wait')
  } finally {
    job.busy = false
  }
}
async function command(s, m) {
  const { pane, id, web, op } = m
  if (![0, 1, 2].includes(pane) || typeof id !== 'string') return
  let job = s.jobs.get(pane)
  if (op === 'open') {
    if (!pages.test(web) || s.socket !== connection?.socket) return
    if (job && !job.closed) await release(job)
    job = {
      pane,
      id,
      web,
      socket: s.socket,
      action: 'play',
      config: m.config,
      volume: m.volume,
      at: Date.now(),
    }
    s.jobs.set(pane, job)
    try {
      const url = new URL(web)
      const offset = Math.floor(m.config?.clip?.start || 0)
      if (offset > 0) url.searchParams.set(web.includes('nicovideo.jp') ? 'from' : 't', String(offset))
      let tab
      if (m.separate) {
        const options = { url: url.href, type: 'popup', width: 500, height: 420 }
        const layout = layouts.get(pane)
        let win
        try {
          win = layout
            ? await browser.windows
                .create({ ...options, ...layout })
                .catch(() => browser.windows.create(options))
            : await browser.windows.create(options)
        } catch {
          job.fallback = true
          tab = await tabs.create({ url: url.href, active: true })
        }
        if (win) {
          job.windowId = win.id
          tab = win.tabs?.[0]
          for (let i = 0; !tab && i < 10; i++) {
            if (i) await new Promise((resolve) => setTimeout(resolve, 100))
            tab = (await tabs.query({ windowId: win.id }))[0]
          }
        }
      } else tab = await tabs.create({ url: url.href, active: true })
      job.tab = tab.id
      if (tab.autoDiscardable !== false) {
        try {
          job.protected =
            (await tabs.update(tab.id, { autoDiscardable: false })).autoDiscardable === false
        } catch {}
      }
    } catch {
      job.closed = true
      return report(job, 'openFailed')
    }
    if (job.closed) return
    if (connection !== s) return release(job)
    job.interval = setInterval(() => poll(job), 320)
    return poll(job)
  }
  if (!job || job.id !== id || job.closed) return report({ socket: s.socket, pane, id }, 'lost')
  if (op === 'close') {
    s.jobs.delete(pane)
    return release(job)
  }
  if (op === 'focus') {
    const tab = await tabs.get(job.tab)
    if (same(tab.url, web || job.web)) {
      await tabs.update(job.tab, { active: true })
      await browser.windows.update(tab.windowId, { focused: true })
    }
    return
  }
  if (op === 'configure') {
    job.config = m.config
    if (!m.config.thumbnail) {
      job.requested = false
      job.art = null
    }
  }
  if (op === 'confirm') job.confirm = m.confirm
  if (op === 'volume') job.volume = m.volume
  if (op === 'seek') job.time = m.time
  if (op === 'pause' || op === 'play') job.action = op
  await poll(job)
}
tabs.onRemoved.addListener((tab) => {
  if (!connection) return
  for (const job of connection.jobs.values())
    if (job.tab === tab && !job.closed) {
      job.closed = true
      clearInterval(job.interval)
      report(job, 'lost')
    }
})
// The first code is short lived. Only a derived pairing key is persisted.
// Both endpoints prove possession before accepting playback commands.
const hex = (a) => Array.from(new Uint8Array(a), (b) => b.toString(16).padStart(2, '0')).join('')
async function signer(secret) {
  const encoder = new TextEncoder()
  const key = await crypto.subtle.importKey(
    'raw',
    encoder.encode(secret),
    { name: 'HMAC', hash: 'SHA-256' },
    false,
    ['sign'],
  )
  return async (text) => hex(await crypto.subtle.sign('HMAC', key, encoder.encode(text)))
}
let saved,
  retry,
  delay = 800
const storage = browser.storage.local
const loaded = storage
  .get('pair')
  .then(({ pair }) => {
    if (
      pair &&
      Number.isInteger(pair.port) &&
      pair.port >= 1024 &&
      pair.port <= 65535 &&
      /^[a-f0-9]{64}$/.test(pair.key)
    ) {
      saved = pair
      schedule()
    }
  })
  .catch(() => {})
function schedule() {
  clearTimeout(retry)
  if (!saved || connection) return
  retry = setTimeout(() => {
    if (saved && !connection) connect(saved, true)
  }, delay)
  delay = Math.min(6000, delay * 1.6)
}
async function forget(send = true) {
  clearTimeout(retry)
  saved = null
  const s = connection
  connection = null
  if (send && s?.ready && s.socket.readyState === 1) s.socket.send(JSON.stringify({ op: 'forget' }))
  s?.socket.close()
  await storage.remove('pair')
  return '未接続'
}
function connect({ port, key }, auto) {
  clearTimeout(retry)
  const socket = new WebSocket('ws://127.0.0.1:' + port + '/mimi')
  const s = (connection = { socket, auto, jobs: new Map(), queue: Promise.resolve() })
  const hello = hex(crypto.getRandomValues(new Uint8Array(18)))
  let challenge, sign
  const timeout = setTimeout(() => socket.close(), 5000)
  return new Promise((resolve) => {
    socket.onopen = () => socket.send(JSON.stringify({ hello }))
    socket.onmessage = (e) => {
      s.queue = s.queue
        .then(async () => {
          if (s !== connection) return
          const m = JSON.parse(e.data)
          if (!challenge) {
            if (typeof m.nonce !== 'string' || !/^[a-f0-9]{36}$/.test(m.nonce)) return socket.close()
            sign = await signer(key)
            challenge = hello + ':' + m.nonce
            if (m.proof !== (await sign('server:' + challenge))) return socket.close()
            socket.send(JSON.stringify({ proof: await sign('client:' + challenge) }))
            return
          }
          if (!s.ready) {
            if (m.op !== 'ready') return socket.close()
            clearTimeout(timeout)
            delay = 800
            if (!auto && m.remember) {
              const pair = { port, key: await sign('pair:' + challenge) }
              if (s !== connection) return
              saved = pair
              await storage.set({ pair }).catch(() => {})
            }
            s.ready = true
            resolve('接続済み')
            return
          }
          if (m.op === 'forget') return forget(false)
          await command(s, m)
        })
        .catch(() => {
          if (!s.ready) socket.close()
        })
    }
    socket.onclose = () => {
      clearTimeout(timeout)
      if (s === connection) {
        connection = null
        schedule()
      }
      for (const job of s.jobs.values()) if (!job.closed && job.tab != null) release(job)
      resolve('接続できません。Mimiの接続コードを確認してください')
    }
  })
}
browser.runtime.onMessage.addListener(async (m, sender) => {
  if (sender.url !== browser.runtime.getURL('popup.html')) return
  await loaded
  if (m.diagnostics)
    return [...(connection?.jobs.values() || [])]
      .filter((j) => !j.closed)
      .map((j) => [j.pane + 1, !j.config.thumbnail ? 'off' : j.art?.status || 'pending'])
  if (m.disconnect) return forget()
  if (connection?.ready) return '接続済み'
  if (!m.code) return saved ? '自動再接続待ち' : connection ? '接続中' : '未接続'
  if (!/^\d{4,5}-[a-f0-9]{36}$/.test(m.code)) return 'コードを確認してください'
  const [port, key] = m.code.split('-')
  if (+port > 65535 || +port < 1024) return 'コードを確認してください'
  if (connection) connection.socket.close()
  return connect({ port: +port, key }, false)
})

 // A connected MV3 worker requires activity even before the first video.
 setInterval(()=>{if(connection?.ready&&connection.socket.readyState===1)connection.socket.send('{}')},20000)
 chrome.alarms.onAlarm.addListener(async alarm=>{await loaded;if(alarm.name==='reconnect'&&saved&&!connection)connect(saved,true)})
 async function syncAlarm(){
 if(saved)await chrome.alarms.create('reconnect',{periodInMinutes:0.5})
 else await chrome.alarms.clear('reconnect')
 }
 loaded.then(syncAlarm)
 chrome.storage.onChanged.addListener((changes,area)=>{if(area==='local'&&changes.pair)syncAlarm()})
 
})();
