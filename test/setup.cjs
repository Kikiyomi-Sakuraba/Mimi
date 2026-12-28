const { app, BaseWindow, shell } = require('electron')
const assert = require('node:assert/strict')
const fs = require('node:fs')
const path = require('node:path')
app.setPath('userData', fs.mkdtempSync(path.join(require('node:os').tmpdir(), 'mimi-setup-')))
const opened = []
shell.openExternal = async (url) => {
  opened.push(url)
}
shell.openPath = async (file) => {
  opened.push(path.basename(file))
  return ''
}
const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms))

app.on('web-contents-created', (_, wc) =>
  wc.once('did-finish-load', async () => {
    const js = (script) => wc.executeJavaScript(script, true)
    const until = async (script) => {
      for (let i = 0; i < 60; i++) {
        if (await js(script)) return
        await wait(100)
      }
      assert.fail(script)
    }
    try {
      await wait(700)
      await js(
        'document.querySelector("#settings").click();document.querySelector("[data-tab=audio]").click()',
      )
      await until('document.querySelector("#firefox")?.dataset.connection === "offline"')
      assert.equal(opened.length, 0)
      assert.equal(await js('document.querySelectorAll("#firefox .companionStep").length'), 2)
      assert(await js('document.querySelector("#firefox button").matches(".pairAction")'))
      await js('document.querySelector("#firefox [data-guide=firefox]").click()')
      await js(
        'document.querySelector("#firefox [data-guide=chrome]").dispatchEvent(new KeyboardEvent("keydown", { key: "Enter" }))',
      )
      await js('document.querySelector("#firefox [data-guide=releases]").click()')
      await js('document.querySelector("#firefox [data-guide=browser]").click()')
      await wait(150)
      assert.deepEqual(opened, [
        'https://addons.mozilla.org/firefox/addon/mimi-companion/',
        'https://chromewebstore.google.com/detail/mimi-companion/mmhfmoblkiahndlcaedelicofjcpdlbn',
        'https://github.com/Kikiyomi-Sakuraba/Mimi/releases',
        'BROWSER.txt',
      ])
      await js('document.querySelector("#firefox .autoplayHelp summary").click()')
      assert.match(
        await js('document.querySelector("#firefox .autoplayHelp").innerText'),
        /Firefox[\s\S]*Chrome/,
      )
      await js('document.querySelector("#firefox .pairAction").click()')
      await until('!!document.querySelector("#firefox input[readonly]")?.value')
      assert(await js('document.querySelector("#firefox .autoplayHelp").open'))
      assert(await js('!!document.querySelector("#firefox .copy")'))
      BaseWindow.getAllWindows()[0].setContentSize(420, 540)
      await wait(350)
      assert(
        await js(
          '["#firefox", ".prefContent"].every(sel => { const el = document.querySelector(sel); return el.scrollWidth <= el.clientWidth + 1 })',
        ),
      )
      await js('document.querySelector("#firefox .pairAction").click()')
      await until('document.querySelector("#firefox").dataset.connection === "offline"')
      assert(await js('!document.querySelector("#firefox input[readonly]")'))
      console.log('PASS Companion setup')
      app.exit(0)
    } catch (err) {
      console.error(err)
      app.exit(1)
    }
  }),
)
require('../desktop/main.cjs')
