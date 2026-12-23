const { app } = require('electron')
const assert = require('node:assert/strict')
app.setPath('userData', require('fs').mkdtempSync('/tmp/mimi-about-'))
let requests = 0
global.fetch = async (url) => {
  assert.match(url, /^https:\/\/api.github.com\/repos\/Kikiyomi-Sakuraba\/Mimi\/releases/)
  requests++
  return { ok: true, json: async () => [{ tag_name: 'v0.8.0', prerelease: true, body: '<b>Test</b>' }] }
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
      assert.equal(requests, 0)
      await js('document.querySelector("#preCheck").click()')
      await wait()
      await js('document.querySelector(".check").click()')
      await wait()
      assert.match(
        await js('document.querySelector(".releaseText").textContent'),
        /0.8.0.*\n<b>Test<\/b>/,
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
