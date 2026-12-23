const { app, dialog, BaseWindow, shell } = require('electron')
const os = require('node:os'),
  path = require('node:path'),
  fs = require('node:fs'),
  assert = require('node:assert/strict')
const dir = process.env.MIMI_TEST_PROFILE || fs.mkdtempSync(path.join(os.tmpdir(), 'mimi-session-'))
const flag = path.join(dir, 'plays')
const first = !fs.existsSync(flag)
console.log({ first, dir })
app.setPath('userData', dir)
const wait = (n) => new Promise((r) => setTimeout(r, n))
const song = path.join(process.env.MIMI_FIXTURES, '一章.flac')
const legacy = path.join(dir, 'playlists.v1.json')
if (first)
  fs.writeFileSync(
    legacy,
    JSON.stringify({
      version: 1,
      lists: [{ name: '古い作品', id: 'v2', folder: '以前', q: [{ file: song, art: 1 }] }],
    }),
  )
let openedPath
shell.openPath = async (directory) => {
  openedPath = directory
  return ''
}
dialog.showOpenDialog = async () => ({ filePaths: [song] })
dialog.showErrorBox = (name, err) => {
  console.log('ERROR', err)
  app.exit(1)
}
dialog.showMessageBoxSync = (o) => {
  console.log('Unexpected warning', o)
  app.exit(1)
}
app.on('web-contents-created', (_e, c) => {
  c.on('console-message', (e) => console.log('web', e.message))
  const js = (s) => c.executeJavaScript(s, true)
  const until = async (s) => {
    for (let i = 0; i < 100; i++) {
      if (await js(s)) return
      await wait(80)
    }
    throw Error('timeout ' + s)
  }
  c.once('did-finish-load', async () => {
    try {
      await until('!!document.querySelector(".play")')
      const normal = BaseWindow.getAllWindows()[0]
      console.log('normal', normal.getContentSize())
      if (first) {
        await js('document.querySelector(".folder").click()')
        await until('!!document.querySelector(".choose")')
        await js(
          'document.querySelector("dialog .pencil").click();document.querySelector(".editLayer input").value="移行済み";document.querySelector(".editLayer .primary").click()',
        )
        await until('document.querySelector(".choose").innerText.includes("移行済み")')
        await js('document.querySelector(".choose").click()')
        await until('document.querySelector(".title small").textContent.includes("48 kHz")')
        assert.equal(JSON.parse(fs.readFileSync(legacy)).lists[0].name, '古い作品')
        await js(
          'document.querySelector(".eqfooter input").click();document.querySelector("#settings").click()',
        )
        await js(
          'document.querySelector("[data-tab=data]").click();document.querySelector(".openData").click()',
        )
        await wait(350)
        assert.equal(openedPath, path.join(dir, 'Data'))
        await js('document.querySelector("[data-tab=audio]").click()')
        await wait(200)
        fs.writeFileSync('/tmp/mimi-output-desktop.png', (await c.capturePage()).toPNG())
        await js('document.querySelector("[data-tab=basic]").click()')
        await wait(200)
        fs.writeFileSync('/tmp/mimi-settings-desktop.png', (await c.capturePage()).toPNG())
        await js(
          'document.querySelector("[data-theme=light]").click();document.querySelector("dialog .x").click();document.querySelector(".play").click()',
        )
        await until('document.querySelector(".clock").textContent.includes("0:01")')
        for (let n = 1; n <= 3; n++) {
          await js(
            'document.querySelectorAll("nav button")[' +
              (n - 1) +
              '].click();document.querySelector("#mini").click()',
          )
          await until('document.querySelectorAll(".mini").length===' + n)
          await wait(200)
          const mini = BaseWindow.getAllWindows().find((w) => w !== normal)
          console.log(
            'mini',
            mini.getContentSize(),
            mini.isResizable(),
            mini.isAlwaysOnTop(),
            await js(
              '[innerWidth,innerHeight,document.body.scrollHeight,document.querySelectorAll(".mini")[' +
                (n - 1) +
                '].getBoundingClientRect().bottom]',
            ),
          )
          assert.deepEqual(mini.getContentSize(), [460, n * 30])
          assert.equal(mini.isResizable(), false)
          assert.equal(await js('document.querySelector("#msg").hidden'), true)
          assert.equal(
            await js(
              'document.querySelectorAll(".mini")[' +
                (n - 1) +
                '].getBoundingClientRect().bottom<=innerHeight',
            ),
            true,
          )
          assert.equal(await js('document.querySelector(".play").title'), '一時停止')
          if (n < 3) {
            await js('document.querySelector(".expand").click()')
            await until('!document.querySelector(".mini")')
          } else {
            fs.writeFileSync('/tmp/mimi-mini.png', (await c.capturePage()).toPNG())
            fs.writeFileSync(flag, '1')
            await js('document.querySelector(".miniBar .x").click()')
          }
        }
      } else {
        await until('document.querySelector(".title small").textContent.includes("48 kHz")')
        await wait(500)
        console.log(
          'restored',
          await js(
            '[document.documentElement.dataset.mode,document.querySelector(".title b").innerText,document.querySelector(".clock").innerText]',
          ),
        )
        assert.equal(await js('document.querySelector(".play").title'), '再生')
        assert.equal(await js('document.querySelector(".eqfooter input").checked'), true)
        assert.equal(await js('document.querySelectorAll("article").length'), 3)
        assert.equal(await js('document.documentElement.dataset.mode'), 'light')
        assert.ok(await js('document.querySelector(".clock").innerText.slice(0,4)!=="0:00"'))
        console.log('SESSION PASSED')
        normal.close()
      }
    } catch (e) {
      console.log(e)
      app.exit(1)
    }
  })
})
require('../desktop/main.cjs')
