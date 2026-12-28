const { tr } = require('./i18n.cjs')
const { app, BaseWindow, WebContentsView, screen, Menu, Tray, nativeTheme, dialog } = require('electron')
const { powerMonitor } = require('electron')
const path = require('node:path')
const { WidthMemory, placement } = require('./width.cjs')
const icon = path.join(__dirname, 'mimi.png')
const title = 'Mimi — ASMR Player'

// The same WebContentsView, including the active audio graph, travels between two native frames.
function createWindows(profile) {
  const area = screen.getPrimaryDisplay().workAreaSize
  const normal = new BaseWindow({
    title,
    icon,
    width: Math.min(area.width, 1360),
    height: Math.min(area.height, 920),
    minWidth: 420,
    minHeight: 480,
    backgroundColor: '#101116',
    show: false,
  })
  const view = new WebContentsView({
    webPreferences: {
      additionalArguments: ['--mimi-language=' + profile.language],
      preload: path.join(__dirname, 'preload.cjs'),
      nodeIntegration: false,
      contextIsolation: true,
      sandbox: true,
      webSecurity: true,
      backgroundThrottling: false,
    },
  })
  const wc = view.webContents
  let current = normal,
    small,
    miniPosition,
    tray,
    exiting = false,
    exitAllowed = false,
    trayEnabled = false
  const fit = () => {
    if (current.isDestroyed() || current.isMinimized() || wc.isDestroyed()) return
    const [width, height] = current.getContentSize()
    // Windows can report a collapsed client area before the minimize event.
    if (width <= 1 || height <= 1) return
    view.setBounds({ x: 0, y: 0, width, height })
  }
  // Rebuild the native menu only while in the tray and at minute boundaries.
  let deadline = 0
  let alarmTime = 0,
    ringing = false
  let trayTick
  function refreshTray() {
    clearTimeout(trayTick)
    if (!tray || tray.isDestroyed() || wc.isDestroyed()) return
    const ms = deadline - Date.now()
    const timerItems = []
    let hint = 'Mimi'
    if (ms > 0) {
      const remaining = tr('残り時間') + ' ' + Math.ceil(ms / 60000) + ' ' + tr('分')
      hint += ' · ' + remaining
      timerItems.push(
        { type: 'separator' },
        { label: tr('スリープタイマー') + ' · ' + remaining, enabled: false },
        { label: tr('タイマーを解除'), click: () => wc.send('mimi-command', 'sleep-cancel') },
      )
      trayTick = setTimeout(refreshTray, ((ms - 1) % 60000) + 1)
    }
    if (alarmTime) {
      const when = new Date(alarmTime)
      const time = [when.getHours(), when.getMinutes()].map((n) => String(n).padStart(2, '0')).join(':')
      const name = tr('目覚まし') + ' · ' + time
      hint += ' · ' + name
      timerItems.push(
        { type: 'separator' },
        { label: name, enabled: false },
        {
          label: ringing ? tr('目覚ましを止める') : tr('目覚ましを解除'),
          click: () => wc.send('mimi-command', 'alarm-stop'),
        },
      )
    }
    tray.setToolTip(hint)
    tray.setContextMenu(
      Menu.buildFromTemplate([
        { label: tr('Mimi を表示'), click: reveal },
        { label: tr('一括再生・一時停止'), click: () => wc.send('mimi-command', 'group') },
        ...timerItems,
        { type: 'separator' },
        { label: tr('終了する'), click: quit },
      ]),
    )
  }
  function sleepDeadline(value) {
    if (!Number.isSafeInteger(value) || value < 0) return
    deadline = value
    refreshTray()
  }
  function alarmState(value, active) {
    if (!Number.isSafeInteger(value) || value < 0 || value > 8640000000000000) return
    alarmTime = value
    ringing = active === true
    if (ringing) reveal()
    else refreshTray()
  }
  function wake() {
    if (!wc.isDestroyed()) wc.send('mimi-command', 'wake')
    refreshTray()
  }
  powerMonitor.on('resume', wake)
  wc.once('destroyed', () => {
    clearTimeout(trayTick)
    powerMonitor.removeListener('resume', wake)
  })
  wc.on('did-start-loading', () => {
    sleepDeadline(0)
    alarmState(0, false)
  })
  function reveal() {
    if (current.isMinimized()) current.restore()
    current.show()
    fit()
    current.focus()
    wc.focus()
    clearTimeout(trayTick)
    tray?.destroy()
    tray = null
  }
  function minimize() {
    if (!trayEnabled || current !== normal || exiting) return
    try {
      if (!tray) {
        tray = new Tray(icon)
        refreshTray()
        tray.on('click', reveal)
      }
      normal.hide()
    } catch {
      tray?.destroy()
      tray = null
    }
  }
  async function quit() {
    if (exiting) return
    exiting = true
    let timer
    try {
      if (!wc.isDestroyed() && !wc.isCrashed()) {
        const flush = wc.executeJavaScript('window.mimiSaveForExit?.()')
        await Promise.race([
          flush,
          new Promise((_, reject) => {
            timer = setTimeout(() => reject(Error('timeout')), 5000)
          }),
        ])
      }
      await Promise.all([profile.pending, profile.library.pending])
    } catch {
      const response = dialog.showMessageBoxSync({
        type: 'warning',
        message: tr('終了時の状態を保存できませんでした。'),
        buttons: [tr('戻る'), tr('保存せず終了')],
        defaultId: 0,
        cancelId: 0,
      })
      if (response === 0) {
        exiting = false
        reveal()
        return
      }
    } finally {
      clearTimeout(timer)
    }
    tray?.destroy()
    exitAllowed = true
    if (!wc.isDestroyed()) wc.close()
    if (small && !small.isDestroyed()) small.destroy()
    if (!normal.isDestroyed()) normal.destroy()
    app.quit()
  }
  app.on('before-quit', (e) => {
    if (!exitAllowed) {
      e.preventDefault()
      quit()
    }
  })
  function attach(w) {
    w.removeMenu()
    w.on('resize', () => {
      if (w === current) fit()
    })
    let retry
    function recover() {
      if (w !== current || w.isDestroyed() || w.isMinimized() || wc.isDestroyed()) return
      fit()
      wc.invalidate()
    }
    function restored() {
      if (w !== current) return
      recover()
      // The final client size can arrive after restore without another resize.
      clearTimeout(retry)
      retry = setTimeout(recover, 120)
    }
    w.on('restore', restored)
    w.on('show', restored)
    w.on('focus', recover)
    w.once('closed', () => clearTimeout(retry))
    w.on('close', (e) => {
      if (!exitAllowed) {
        e.preventDefault()
        quit()
      }
    })
  }
  attach(normal)
  normal.contentView.addChildView(view)
  normal.on('minimize', minimize)
  fit()
  wc.once('did-finish-load', reveal)
  const memory = new WidthMemory()
  const sizeable = () => !normal.isMaximized() && !normal.isFullScreen() && !normal.isMinimized()
  function layout(n, mode, saved, measured) {
    const w = normal.getContentSize()[0]
    const target = memory.switchTo(n, mode, w, saved, sizeable(), measured)
    if (!target) return
    const bounds = normal.getBounds(),
      work = screen.getDisplayMatching(bounds).workArea
    const next = placement(bounds, work, target, bounds.width - w)
    if (next.x !== bounds.x || next.width !== bounds.width) normal.setBounds(next)
    memory.applied = normal.getContentSize()[0]
    fit()
  }
  function widthState() {
    if (!normal.isDestroyed() && sizeable()) memory.sample(normal.getContentSize()[0])
    return memory.state
  }
  function mini(rows, preferred) {
    if (Boolean(rows) === Boolean(small)) return
    const old = current
    if (rows) {
      const source = normal.getBounds()
      const area = screen.getDisplayMatching(source).workArea
      const width = Math.min(
          area.width,
          Math.round(Math.max(380, Math.min(800, Number(preferred) || 460))),
        ),
        height = 30 * Math.min(3, Math.max(1, Math.round(rows)))
      const clamp = (x, start, limit) => Math.round(Math.max(start, Math.min(x, start + limit)))
      small = new BaseWindow({
        title: 'Mimi mini',
        icon,
        width,
        height,
        useContentSize: true,
        x: clamp(miniPosition?.x ?? source.x, area.x, area.width - width),
        y: clamp(miniPosition?.y ?? source.y, area.y, area.height - height),
        minHeight: 1,
        frame: false,
        thickFrame: false,
        show: false,
        resizable: false,
        maximizable: false,
        fullscreenable: false,
        alwaysOnTop: true,
        backgroundColor: '#191a22',
      })
      small.setContentSize(width, height)
      attach(small)
      current = small
    } else {
      miniPosition = small.getBounds()
      current = normal
    }
    old.contentView.removeChildView(view)
    current.contentView.addChildView(view)
    fit()
    old.hide()
    reveal()
    if (rows) {
      small.setAlwaysOnTop(true)
    } else {
      small.destroy()
      small = null
    }
  }
  return {
    wc,
    mini,
    layout,
    widthState,
    sleepDeadline,
    alarmState,
    quit,
    reveal,
    owner: () => current,
    theme: (value) => {
      nativeTheme.themeSource = ['dark', 'light', 'system'].includes(value) ? value : 'dark'
    },
    setPreferences: (prefs) => {
      trayEnabled = prefs?.tray === true
    },
  }
}
module.exports = { createWindows }
