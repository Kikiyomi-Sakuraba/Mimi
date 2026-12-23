const { tr } = require('./i18n.cjs')
const { app, BaseWindow, WebContentsView, screen, Menu, Tray, nativeTheme, dialog } = require('electron')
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
    if (current.isDestroyed()) return
    const [width, height] = current.getContentSize()
    view.setBounds({ x: 0, y: 0, width: Math.max(1, width), height: Math.max(1, height) })
  }
  function reveal() {
    if (current.isMinimized()) current.restore()
    current.show()
    fit()
    current.focus()
    wc.focus()
    tray?.destroy()
    tray = null
  }
  function minimize() {
    if (!trayEnabled || current !== normal || exiting) return
    try {
      if (!tray) {
        tray = new Tray(icon)
        tray.setToolTip('Mimi')
        tray.setContextMenu(
          Menu.buildFromTemplate([
            { label: tr('Mimi を表示'), click: reveal },
            { label: tr('一括再生・一時停止'), click: () => wc.send('mimi-command', 'group') },
            { type: 'separator' },
            { label: tr('終了する'), click: quit },
          ]),
        )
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
