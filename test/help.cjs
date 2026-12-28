const { app, BaseWindow, shell } = require('electron')
const { version } = require('../package.json')
const opened = []
shell.openExternal = async (url) => {
  opened.push(url)
}
const assert = require('node:assert/strict')
const fs = require('node:fs')
const path = require('node:path')
const root = fs.mkdtempSync(path.join(require('node:os').tmpdir(), 'mimi-help-'))
app.setPath('userData', root)
app.on('web-contents-created', (_, wc) =>
  wc.once('did-finish-load', async () => {
    const js = (s) => wc.executeJavaScript(s, true)
    const wait = (ms) => new Promise((r) => setTimeout(r, ms))
    const press = async (keyCode) => {
      for (const type of ['keyDown', 'keyUp']) wc.sendInputEvent({ type, keyCode })
      await wait(140)
    }
    try {
      await wait(500)
      BaseWindow.getAllWindows()[0].setContentSize(420, 480)
      await js('document.querySelector("#help").click()')
      assert(await js('document.querySelector("#helpPanel0").offsetWidth > 0'))
      assert.deepEqual(
        await js('Array.from(document.querySelectorAll("#helpPanel0 kbd"),k=>k.textContent)'),
        ['F1', 'Ctrl', 'O', 'Ctrl', ',', 'Ctrl', 'M', 'Space', 'F2', 'Esc'],
      )
      await press('F1')
      assert.equal(await js('document.querySelectorAll("dialog.helpGuide[open]").length'), 1)
      await press('Escape')
      await js(
        'document.querySelector("#settings").click();document.querySelector("[data-tab=look]").click()',
      )
      await press('F1')
      assert(await js('!!document.querySelector("dialog.helpGuide[open]")'))
      await press('Right')
      assert(await js('document.querySelector("#helpPanel1").offsetWidth>0'))
      await press('Right')
      assert(await js('document.querySelector("#helpPanel2").offsetWidth>0'))
      await press('Right')
      assert(await js('document.querySelector("#helpPanel3").offsetWidth>0'))
      await press('End')
      assert(await js('document.querySelector("#helpPanel4").offsetWidth>0'))
      assert((await js('document.querySelector("#helpPanel4").textContent')).includes(version))
      assert.deepEqual(
        await js(
          'Array.from(document.querySelectorAll("#helpPanel4 [data-open]"),b=>b.dataset.open).sort()',
        ),
        [
          'browser',
          'chrome',
          'credits',
          'firefox',
          'guide',
          'history',
          'issues',
          'license',
          'privacy',
          'releases',
          'repo',
          'site',
        ],
      )
      await js(
        'document.querySelector("#helpPanel4 [data-open=firefox]").click();document.querySelector("#helpPanel4 [data-open=chrome]").click()',
      )
      await wait(200)
      assert.equal(opened.length, 2)
      assert.match(opened[0], /^https:\/\/addons\.mozilla\.org\/firefox\/addon\/mimi-companion\//)
      assert.match(opened[1], /^https:\/\/chromewebstore\.google\.com\/detail\/mimi-companion\//)
      assert(
        await js(
          'Array.from(document.querySelectorAll(".helpGuide,.helpGuide [role=tabpanel],.helpGuide dl,.helpTabs,.helpTabs button")).every(e=>e.scrollWidth<=e.clientWidth)',
        ),
      )
      await press('Escape')
      assert(
        await js(
          '!document.querySelector("dialog.helpGuide[open]") && document.querySelector("[data-page=look]").offsetWidth>0',
        ),
      )
      await js('document.querySelector(".aboutLink").click();document.querySelector(".openHelp").click()')
      assert(await js('document.querySelector("#helpPanel0").offsetWidth>0'))
      await js(
        'document.querySelector(".helpGuide .x").click();document.querySelector("dialog.preferences .x").click()',
      )
      await js('document.querySelector("#mini").click()')
      await wait(500)
      assert(await js('document.body.classList.contains("compact")'))
      await press('F1')
      await wait(500)
      assert(
        await js(
          '!document.body.classList.contains("compact") && !!document.querySelector("dialog.helpGuide[open]")',
        ),
      )
      await press('Escape')
      assert(
        await js('!document.body.classList.contains("compact")&&!document.querySelector("dialog[open]")'),
      )
      console.log('PASS help, nested dialog, compact, keyboard, store links')
      app.exit(0)
    } catch (e) {
      console.error(e)
      app.exit(1)
    }
  }),
)
require('../desktop/main.cjs')
