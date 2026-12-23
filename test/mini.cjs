const { app } = require('electron')
const fs = require('node:fs'),
  os = require('node:os'),
  path = require('node:path'),
  assert = require('node:assert/strict')
app.setPath('userData', fs.mkdtempSync(path.join(os.tmpdir(), 'mimi-clicks-')))
const wait = (n) => new Promise((r) => setTimeout(r, n))
app.on('web-contents-created', (_, c) => {
  const js = (s) => c.executeJavaScript(s, true)
  const click = async (selector, f = 0.5) => {
    const [x, y] = await js(
      `(()=>{const r=document.querySelector("${selector}").getBoundingClientRect();return [Math.round(r.left+r.width*${f}),Math.floor(r.top+r.height*.6)]})()`,
    )
    for (const type of ['mouseMove', 'mouseDown', 'mouseUp'])
      c.sendInputEvent({ type, x, y, button: 'left', clickCount: 1 })
    await wait(200)
  }
  c.once('did-finish-load', async () => {
    try {
      await wait(900)
      await click('nav button:last-child')
      await wait(700)
      await click('#mini')
      await wait(500)
      assert.equal(await js('innerWidth'), 460)
      for (let i = 1; i <= 3; i++) await click('.mini:nth-of-type(' + (i + 1) + ') .seekStrip', 0.2 * i)
      console.log(await js('[...document.querySelectorAll("progress")].map(p=>p.value)'))
      assert.ok(await js('document.querySelector("progress").value>.17'))
      c.sendInputEvent({ type: 'mouseMove', x: 1, y: 2 })
      await wait(250)
      fs.writeFileSync('/tmp/mini31-dark.png', (await c.capturePage()).toPNG())
      await click('.miniVol')
      assert.equal(await js('document.querySelector(".volBox").hidden'), false)
      await click('.volBox input', 0.31)
      const level = Number(await js('document.querySelector(".miniVol output").innerText'))
      assert.ok(level > 24 && level < 37)
      await click('.expand')
      assert.equal(await js('document.querySelector(".mix output").innerText'), String(level))
      console.log('MINI POINTER PASS')
      app.exit(0)
    } catch (e) {
      console.log(e)
      app.exit(1)
    }
  })
})
require('../desktop/main.cjs')
