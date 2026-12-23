const { tr } = require('./i18n.cjs')
const { app, dialog, ipcMain, protocol, session, shell } = require('electron')
const path = require('node:path')
const fs = require('node:fs/promises')
const { Profile } = require('./profile.cjs')
const { createWindows } = require('./windows.cjs')
const { mediaResponse } = require('./files.cjs')
const home = 'mimi://local/index.html'
const CSP =
  "default-src 'none'; script-src 'self'; worker-src blob:; connect-src 'self'; style-src 'self' 'unsafe-inline'; media-src 'self' blob:; img-src 'self' data: blob:; object-src 'none'; base-uri 'none'; form-action 'none'"
const { extensions } = require('./media.cjs')
app.setName('Mimi')
// Expose track selection so video streams can be deselected as soon as metadata arrives.
app.commandLine.appendSwitch('enable-blink-features', 'AudioVideoTracks')
app.commandLine.appendSwitch('disable-background-networking')
if (process.platform === 'win32') app.setAppUserModelId('Mimi.AsmrPlayer')
protocol.registerSchemesAsPrivileged([
  {
    scheme: 'mimi',
    privileges: { standard: true, secure: true, stream: true, supportFetchAPI: true, corsEnabled: true },
  },
])
if (!app.requestSingleInstanceLock()) app.quit()
else {
  let windows
  app.on('second-instance', () => windows?.reveal())
  app.on('window-all-closed', () => app.quit())
  app
    .whenReady()
    .then(async () => {
      const profile = new Profile(app.getPath('userData'))
      await profile.init()
      const lib = profile.library
      const assets = new Map()
      for (const [name, type] of [
        ['index.html', 'text/html'],
        ['styles.css', 'text/css'],
        ['app.js', 'application/javascript'],
      ]) {
        const data = await fs.readFile(path.join(__dirname, '../dist', name))
        assets.set('/' + name, { type, data })
      }
      protocol.handle('mimi', (req) => {
        const url = new URL(req.url)
        if (url.host !== 'local') return new Response(null, { status: 403 })
        const asset = assets.get(url.pathname)
        if (asset)
          return new Response(asset.data, {
            headers: {
              'Content-Type': asset.type + '; charset=UTF-8',
              'Content-Security-Policy': CSP,
              'Cache-Control': 'no-store',
            },
          })
        if (url.pathname.startsWith('/cover/')) return lib.cover(url.pathname.slice(7))
        if (url.pathname.startsWith('/audio/'))
          return mediaResponse(req, lib.paths.get(url.pathname.slice(7)))
        return new Response(null, { status: 404 })
      })
      const ses = session.defaultSession
      ses.webRequest.onBeforeRequest(
        { urls: ['http://*/*', 'https://*/*', 'ws://*/*', 'wss://*/*'] },
        (_d, cb) => cb({ cancel: true }),
      )
      // Make output enumeration available to the local player. Never grant capture requests.
      ses.setPermissionCheckHandler(
        (wc, permission, origin) => origin.startsWith('mimi://local') && permission === 'media',
      )
      ses.setPermissionRequestHandler((_wc, _permission, answer) => answer(false))
      ses.on('will-download', (e) => e.preventDefault())
      let choice
      try {
        choice = JSON.parse(await fs.readFile(profile.options, 'utf8')).prefs?.language
      } catch {}
      profile.language = require('./i18n.cjs').setLanguage(choice, app.getLocale())
      windows = createWindows(profile)
      const wc = windows.wc
      const remote = require('./companion.cjs').companion(
        (m) => {
          if (!wc.isDestroyed()) wc.send('mimi-remote', m)
        },
        profile.root,
        require('electron').safeStorage,
      )
      const stopLink = () => {
        remote.close()
      }
      wc.on('destroyed', stopLink)
      wc.on('render-process-gone', stopLink)
      wc.on('did-start-loading', stopLink)
      const handlers = {
        ...require("./releases.cjs").releaseHandlers(profile.dir),
        pair: remote.pair,
        unpair: remote.forget,
        command: remote.send,
        drop: (paths) => lib.import(paths),
        pick: async (single) => {
          const choice = await dialog.showOpenDialog(windows.owner(), {
            title: tr('音声または動画を選択'),
            properties: single ? ['openFile'] : ['openFile', 'multiSelections'],
            filters: [
              {
                name: tr('音声・動画'),
                extensions,
              },
            ],
          })
          return choice.canceled ? [] : lib.import(choice.filePaths)
        },
        catalog: () => lib.catalog(),
        edit: (action) => lib.edit(action),
        chooseImage: async () => {
          const result = await dialog.showOpenDialog(windows.owner(), {
            title: tr('背景画像を選択'),
            properties: ['openFile'],
            filters: [{ name: tr('画像'), extensions: ['jpg', 'jpeg', 'png', 'webp', 'avif', 'bmp'] }],
          })
          if (result.canceled || !result.filePaths.length) return null
          const file = result.filePaths[0]
          if (
            !/\.(jpe?g|png|webp|avif|bmp)$/i.test(file) ||
            (await fs.stat(file)).size > 40 * 1024 * 1024
          )
            throw Error('Unsupported image')
          return new Uint8Array(await fs.readFile(file))
        },
        picture: () => profile.picture(),
        setPicture: (bytes) => profile.setPicture(bytes),
        openData: () => shell.openPath(profile.dir),
        theme: windows.theme,
        start: async (legacy) => {
          remote.resume()
          const data = await profile.start(legacy)
          windows.setPreferences(data.prefs)
          return data
        },
        persist: async (data) => {
          await profile.persist(data)
          windows.setPreferences(data.prefs)
        },
        close: () => {
          windows.quit()
        },
        open: (id) => lib.open(id),
        save: (item) => lib.change(item),
        remove: (id) => lib.change({ id }, true),
        mini: windows.mini,
        layout: windows.layout,
        widthState: windows.widthState,
      }
      for (const [name, fn] of Object.entries(handlers)) {
        ipcMain.handle('mimi-' + name, (e, ...args) => {
          if (e.sender !== wc || e.senderFrame !== wc.mainFrame || e.senderFrame.url !== home)
            throw Error('untrusted sender')
          return fn(...args)
        })
      }
      wc.setWindowOpenHandler(() => ({ action: 'deny' }))
      wc.on('will-navigate', (e) => e.preventDefault())
      await wc.loadURL(home)
    })
    .catch((err) => {
      dialog.showErrorBox('Mimi', String(err))
      app.exit(1)
    })
}
