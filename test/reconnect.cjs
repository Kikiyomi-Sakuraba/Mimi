const { app, dialog } = require('electron')
const path = require('node:path')
const fs = require('node:fs')
const assert = require('node:assert/strict')
const root = process.env.MIMI_PAIR_TEST
if (
  !root ||
  !path.isAbsolute(root) ||
  (fs.readdirSync(root).length && !fs.existsSync(path.join(root, 'mimi-test-profile')))
)
  throw Error('Set MIMI_PAIR_TEST to an empty temporary directory')
fs.writeFileSync(path.join(root, 'mimi-test-profile'), 'test')
app.setPath('userData', root)
const code = path.join(root, 'code')
const again = fs.existsSync(code)
dialog.showErrorBox = (_, e) => {
  console.error(e)
  app.exit(1)
}
app.on('web-contents-created', (_, c) => {
  c.once('did-finish-load', async () => {
    const js = (expr) => c.executeJavaScript(expr, true)
    async function until(expr) {
      for (let i = 0; i < 250; i++) {
        if (await js(expr)) return
        await new Promise((resolve) => setTimeout(resolve, 100))
      }
      throw Error('timeout ' + expr)
    }
    try {
      await until('document.querySelector("article")!==null&&!document.querySelector("header").inert')
      await js(
        'document.querySelector("#settings").click();document.querySelector("[data-tab=audio]").click()',
      )
      if (!again) {
        await js('document.querySelector("#firefox button").click()')
        await until('!!document.querySelector("#firefox input[readonly]")')
        fs.writeFileSync(code, await js('document.querySelector("#firefox input[readonly]").value'), {
          mode: 0o600,
        })
      }
      await until('document.querySelector("#firefox").textContent.includes("接続済み")')
      assert(fs.existsSync(path.join(root, 'firefox-pair.v1')))
      console.log(again ? 'RECONNECTED' : 'PAIRED')
      if (again) {
        await js('window.mimi.unpair()')
        await until('document.querySelector("#firefox").textContent.includes("未接続")')
        assert(!fs.existsSync(path.join(root, 'firefox-pair.v1')))
        console.log('UNPAIRED')
      }
      await new Promise((resolve) => setTimeout(resolve, 1000))
      app.exit()
    } catch (err) {
      console.error(err, await js('document.querySelector("#firefox")?.innerText'))
      app.exit(1)
    }
  })
})
require('../desktop/main.cjs')
