const { app, shell } = require('electron')
const opened = []
const files = []
shell.openExternal = async (url) => {
  opened.push(url)
}
shell.openPath = async (path) => {
  files.push(require('node:path').basename(path))
  return ''
}
const assert = require('node:assert/strict')
app.setPath('userData', require('fs').mkdtempSync('/tmp/mimi-about-'))
let requests = 0
global.fetch = async (url) => {
  assert.match(url, /^https:\/\/api.github.com\/repos\/Kikiyomi-Sakuraba\/Mimi\/releases/)
  requests++
  return { ok: true, json: async () => [{ tag_name: 'v9.9.9', prerelease: true, body: '<b>Test</b>' }] }
}
app.on('web-contents-created', (_, wc) =>
  wc.once('did-finish-load', async () => {
    const js = (s) => wc.executeJavaScript(s, true)
    const wait = () => new Promise((r) => setTimeout(r, 500))
    try {
      await wait()
      await js('document.querySelector("#settings").click();document.querySelector(".aboutLink").click()')
      await wait()
      assert(await js('document.querySelector("[data-page=info]").offsetHeight>0'))
      assert(
        (await js('document.querySelector(".aboutLink").getAttribute("aria-label")')).includes(
          require('../package.json').version,
        ),
      )
      await js('document.querySelectorAll("[data-page=info] [data-open]").forEach(b=>b.click())')
      await wait()
      assert.deepEqual(files.sort(), [
        'BROWSER.txt',
        'CHANGELOG.md',
        'LICENSE',
        'NOTICE.txt',
        'README.txt',
      ])
      assert.equal(opened.length, 7)
      assert.equal(await js('document.querySelector("[data-page=info] h4").textContent.trim()'),
        'Mimi　' + require('../package.json').version)
      assert(opened.includes('https://github.com/Kikiyomi-Sakuraba/Mimi'))
      assert(opened.includes('https://github.com/Kikiyomi-Sakuraba/Mimi/issues'))
      assert(opened.includes('https://github.com/Kikiyomi-Sakuraba/Mimi/releases'))
      assert.equal(requests, 0)
      await js('document.querySelector("#preCheck").click()')
      await wait()
      await js('document.querySelector(".check").click()')
      await wait()
      assert.match(
        await js('document.querySelector(".releaseText").textContent'),
        /9.9.9.*\n<b>Test<\/b>/,
      )
      await js('document.querySelector("#autoCheck").click()')
      await wait()
      await js('window.mimi.about("check",true)')
      assert.equal(requests, 1)
      console.log('PASS About')
      app.exit(0)
    } catch (e) {
      console.error(e)
      app.exit(1)
    }
  }),
)
require('../desktop/main.cjs')
