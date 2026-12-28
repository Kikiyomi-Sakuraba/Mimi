const { app, dialog, shell } = require('electron')
const assert = require('node:assert/strict')
const fs = require('node:fs')
const path = require('node:path')

const root = fs.mkdtempSync(path.join(require('node:os').tmpdir(), 'mimi-portable-ui-'))
const machine = path.join(root, 'AppData')
const bin = path.join(root, 'Mimi & 旅行')
const data = path.join(bin, 'Data')
const standard = path.join(machine, 'Data')
for (const dir of [data, standard]) fs.mkdirSync(dir, { recursive: true })
app.setPath('userData', machine)
app.getAppPath = () => bin
fs.writeFileSync(path.join(bin, 'portable.ini'), '')
const file = 'settings.v1.json'
const old = JSON.stringify({ version: 1, prefs: { language: 'ja' }, eq: {} })
fs.writeFileSync(path.join(standard, file), old)
fs.writeFileSync(path.join(data, file), JSON.stringify({ version: 1, prefs: { language: 'en' }, eq: {} }))

// A deliberately invalid pairing exercises the error path without a browser connection.
const pair = 'firefox-pair.v1'
fs.writeFileSync(path.join(machine, pair), 'invalid')
fs.writeFileSync(path.join(bin, pair), 'must not be used')
let opened
shell.openPath = async (dir) => {
  opened = dir
  return ''
}
dialog.showErrorBox = (...args) => {
  console.error(args)
  app.exit(1)
}
const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms))
app.on('web-contents-created', (_, wc) =>
  wc.once('did-finish-load', async () => {
    const js = (s) => wc.executeJavaScript(s, true)
    try {
      for (let i = 0; i < 60 && !(await js('!!window.mimiSaveForExit')); i++) await wait(80)
      assert.equal(app.getPath('userData'), machine)
      assert.deepEqual(await js('window.mimi.storage()'), { dir: data, portable: true })
      assert.equal(await js('document.documentElement.lang'), 'en')
      await js(
        'document.querySelector("#settings").click();document.querySelector("[data-tab=data]").click()',
      )
      assert.equal(await js('document.querySelector(".location").textContent'), data)
      assert.match(
        await js('document.querySelector("[data-page=data]").innerText'),
        /Portable mode[\s\S]*portable\.ini/,
      )
      await js('document.querySelector(".openData").click()')
      await wait(150)
      assert.equal(opened, data)
      await js('document.querySelector("[data-tab=audio]").click()')
      assert.equal(await js('document.querySelector("#firefox").dataset.connection'), 'conflict')
      assert(await js('window.mimi.unpair()'))
      assert(!fs.existsSync(path.join(machine, pair)))
      assert.equal(fs.readFileSync(path.join(bin, pair), 'utf8'), 'must not be used')
      await js('document.querySelector("#urlStart").click();window.mimiSaveForExit()')
      await js('window.mimi.about("save", {auto:false,preview:true})')
      assert.equal(JSON.parse(fs.readFileSync(path.join(data, file))).prefs.urlStart, true)
      assert(fs.existsSync(path.join(data, 'session.v1.json')))
      assert(fs.existsSync(path.join(data, 'updates.json')))
      assert.deepEqual(fs.readdirSync(standard), [file])
      assert.equal(fs.readFileSync(path.join(standard, file), 'utf8'), old)
      console.log('PASS portable profile, settings, local pairing and update preferences')
      app.exit(0)
    } catch (e) {
      console.error(e)
      app.exit(1)
    }
  }),
)
require('../desktop/main.cjs')
