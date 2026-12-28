const { app, BaseWindow, dialog } = require('electron')
const os = require('node:os'),
  fs = require('node:fs'),
  path = require('node:path'),
  assert = require('node:assert/strict')
const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'mimi-custom-'))
app.setPath('userData', dir)
dialog.showErrorBox = (t, e) => {
  console.error(t, e)
  app.exit(1)
}
dialog.showOpenDialog = async () => ({
  filePaths: [process.env.MIMI_BACKGROUND || path.join(__dirname, '../desktop/mimi.png')],
})
const wait = (ms) => new Promise((r) => setTimeout(r, ms))
app.on('web-contents-created', (_, wc) => {
  wc.on('console-message', (e) => console.log('web', e.message.slice(0, 120)))
  const js = (s) => wc.executeJavaScript(s, true)
  const until = async (s) => {
    for (let i = 0; i < 100; i++) {
      if (await js(s)) return
      await wait(90)
    }
    throw Error('timeout ' + s)
  }
  const click = async (s) => {
    await js('document.querySelector(' + JSON.stringify(s) + ').click()')
    await wait(100)
  }
  const change = (s, v) =>
    js(
      '(()=>{const e=document.querySelector(' +
        JSON.stringify(s) +
        ');e.value=' +
        JSON.stringify(v) +
        ';e.dispatchEvent(new Event("input"));e.dispatchEvent(new Event("change"))})()',
    )
  const shot = async (name) => {
    await wait(150)
    fs.writeFileSync('/tmp/31-' + name + '.png', (await wc.capturePage()).toPNG())
  }
  wc.once('did-finish-load', async () => {
    try {
      await until('!!document.querySelector(".play")')
      const win = BaseWindow.getAllWindows()[0]
      const count = async (n) => {
        await click('nav button:nth-child(' + n + ')')
        await wait(140)
        console.log('panes', n, win.getContentSize())
      }
      await count(1)
      win.setContentSize(510, 835)
      await wait(250)
      await click('#settings')
      await change('#widthMode', 'pane')
      await click('dialog .x')
      await count(2)
      assert.ok(Math.abs(1030 - win.getContentSize()[0]) < 3)
      await count(3)
      assert.equal(win.getContentSize()[0], 1440)
      await count(1)
      assert.equal(win.getContentSize()[0], 510)
      await click('#settings')
      await change('#widthMode', 'remember')
      await click('dialog .x')
      await count(2)
      win.setContentSize(960, 835)
      await wait(200)
      await count(3)
      await count(2)
      assert.equal(win.getContentSize()[0], 960)
      await count(3)
      await click('#settings')
      await change('#miniWidth', 500)
      await click('[data-tab=look]')
      // Use dark mode so color contrast correction for light themes does not alter the swatch.
      await click('[data-theme=dark]')
      await change('.colorRow input[type=color]', '#82caff')
      await change('[data-i="2"] input[type=color]', '#ff92b4')
      await shot('look')
      await click('[data-tab=wall]')
      await click('#pickImage')
      await until('document.body.classList.contains("wall")')
      assert.equal(await js('document.querySelector("#opacity").value'), '50')
      assert.ok(fs.statSync(path.join(dir, 'Data', 'background.webp')).size)
      await change('#opacity', 64)
      await change('#glass', 64)
      await change('#blur', 6)
      assert.equal(await js('document.querySelector("#opacity+output").textContent'), '64%')
      await wait(350)
      await shot('background')
      await click('dialog .x')
      await shot('wall')
      await js('window.mimiSaveForExit()')
      await new Promise((r) => {
        wc.once('did-finish-load', r)
        wc.reload()
      })
      await until(
        'document.body.classList.contains("wall")&&document.querySelectorAll("article").length===3',
      )
      assert.equal(
        await js('getComputedStyle(document.querySelector("article")).getPropertyValue("--a").trim()'),
        '#82caff',
      )
      assert.equal(await js('getComputedStyle(document.body).getPropertyValue("--opacity")'), '0.64')
      await click('#mini')
      await until('!!document.querySelector(".mini")')
      assert.equal(await js('innerWidth'), 500)
      await js('document.querySelector(".miniVol").dispatchEvent(new WheelEvent("wheel",{deltaY:-120}))')
      assert.equal(await js('document.querySelector(".miniVol output").textContent'), '66')
      await click('.miniVol')
      await until('!!document.querySelector(".volBox:not([hidden])")')
      await shot('volume')
      await change('.volBox input', 42)
      const lengths = await js(
        '[...document.querySelectorAll(".mini progress")].map(e=>[e.getBoundingClientRect().left,e.getBoundingClientRect().right])',
      )
      assert.deepEqual(lengths[0], lengths[2])
      assert.ok(await js('document.querySelector(".volBox").hidden'))
      await js('document.querySelectorAll(".mini .time")[1].textContent="1:11:20 / 3:30:05"')
      assert.deepEqual(
        await js(
          '[...document.querySelectorAll(".mini progress")].map(e=>[e.getBoundingClientRect().left,e.getBoundingClientRect().right])',
        ),
        lengths,
      )
      await click('.miniBar .expand')
      await until('!document.querySelector(".mini")')
      assert.equal(await js('document.querySelector(".mix output").textContent'), '42')
      await click('#settings')
      await click('[data-tab=wall]')
      await click('#clearImage')
      await until('!document.body.classList.contains("wall")')
      assert.ok(!fs.existsSync(path.join(dir, 'Data', 'background.webp')))
      console.log('CUSTOMIZE PASSED')
      app.exit(0)
    } catch (e) {
      console.error(e)
      app.exit(1)
    }
  })
})
require('../desktop/main.cjs')
