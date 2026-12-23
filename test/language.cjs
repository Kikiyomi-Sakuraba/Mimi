const { app } = require('electron')
const fs = require('node:fs')
const path = require('node:path')
const os = require('node:os')
const assert = require('node:assert/strict')
const root = fs.mkdtempSync(path.join(os.tmpdir(), 'mimi-language-'))
app.setPath('userData', root)
const file = path.join(root, 'Data', 'settings.v1.json')
fs.mkdirSync(path.dirname(file))
fs.writeFileSync(file, JSON.stringify({ version: 1, prefs: { language: 'en' }, eq: {} }))
app.on('web-contents-created', (_, wc) => {
  wc.once('did-finish-load', async () => {
    const js = (s) => wc.executeJavaScript(s, true)
    try {
      for (let i = 0; i < 100 && !(await js('document.querySelector("article .eq")!==null')); i++)
        await new Promise((r) => setTimeout(r, 100))
      assert.equal(await js('document.documentElement.lang'), 'en')
      assert.equal(await js('window.mimi.language'), 'en')
      assert.equal(await js('document.querySelector("#settings").title'), 'Settings')
      await js('document.querySelector("#settings").click()')
      assert.equal(await js('document.querySelector("#language").value'), 'en')
      assert(await js('document.querySelector("#firefox").textContent.includes("Get pairing code")'))
      await js(
        'document.querySelector("#language").value="ko";document.querySelector("#language").onchange();window.mimiSaveForExit()',
      )
      assert.equal(JSON.parse(fs.readFileSync(file)).prefs.language, 'ko')
      assert.equal(await js('document.documentElement.lang'), 'en')
      await js('document.querySelector("dialog").close();document.querySelector("#mini").click()')
      await new Promise((r) => setTimeout(r, 500))
      assert(await js('document.querySelector(".mini .play").getAttribute("aria-label")==="Play"'))
      console.log('PASS Electron language preference, browser panel, save, mini player')
      app.exit(0)
    } catch (e) {
      console.error(e)
      app.exit(1)
    }
  })
})
require('../desktop/main.cjs')
