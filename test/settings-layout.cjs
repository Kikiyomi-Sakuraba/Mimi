const { app } = require('electron')
const fs = require('node:fs')
const assert = require('node:assert/strict')
const dir = fs.mkdtempSync('/tmp/mimi-layout-')
app.setPath('userData', dir)
fs.mkdirSync(dir + '/Data')
fs.writeFileSync(
  dir + '/Data/settings.v1.json',
  JSON.stringify({ version: 1, prefs: { language: 'en' } }),
)
fs.writeFileSync(
  dir + '/Data/session.v1.json',
  JSON.stringify({
    version: 1,
    mix: [{ length: 2 }],
    q: [
      { sample: true, art: 0, name: '夜の雨音', sec: 36 },
      { sample: true, art: 1, name: '遠くの波音', sec: 40, alias: '自分の名前' },
    ],
  }),
)
app.on('web-contents-created', (_, wc) =>
  wc.once('did-finish-load', async () => {
    try {
      await new Promise((r) => setTimeout(r, 900))
      const js = (s) => wc.executeJavaScript(s, true)
      const rows = await js('document.querySelector(".rows").innerText')
      console.log(rows)
      assert.match(rows, /Night rain/)
      assert.match(rows, /自分の名前/)
      await js('document.querySelector("#settings").click()')
      for (const [tab, id] of [
        ['basic', 'sink'],
        ['look', 'miniWidth'],
        ['audio', 'firefox'],
      ]) {
        assert(
          await js(
            `document.querySelector("[data-tab=${tab}]").click();document.querySelector("#${id}").offsetWidth>0`,
          ),
          id,
        )
      }
      console.log('OK')
      app.exit(0)
    } catch (e) {
      console.error(e)
      app.exit(1)
    }
  }),
)
require('../desktop/main.cjs')
