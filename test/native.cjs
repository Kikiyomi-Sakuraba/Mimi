// Launch this entry with an Electron binary. MIMI_FIXTURES must point at the generated fixture folder.
const { app, dialog, BaseWindow } = require('electron')
const os = require('node:os'),
  path = require('node:path'),
  fs = require('node:fs')
const assert = require('node:assert/strict')
const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'mimi-native-'))
app.setPath('userData', dir)
const wait = (n) => new Promise((r) => setTimeout(r, n))
let names = ['一章.flac', '二章.mp3']
dialog.showOpenDialog = async () => ({
  filePaths: names.map((f) => path.join(process.env.MIMI_FIXTURES, f)),
})
dialog.showErrorBox = (name, err) => {
  console.log('ERROR', err)
  app.exit(1)
}
app.on('web-contents-created', (_e, c) => {
  const main = BaseWindow.getAllWindows()[0]
  c.on('console-message', (e) => console.log('web', e.message?.substring(0, 250)))
  c.on('did-fail-load', (_e, ...a) => console.log('fail', a))
  c.on('render-process-gone', (_e, d) => console.log('gone', d))
  const js = (source) => c.executeJavaScript(source, true)
  const until = async (source, length = 100) => {
    for (let i = 0; i < length; i++) {
      if (await js(source)) return
      await wait(100)
    }
    throw Error('timeout: ' + source)
  }
  let reloaded = false
  c.on('did-finish-load', async () => {
    if (reloaded) return
    try {
      await until('document.querySelectorAll("article").length===2')
      console.log(
        'start',
        await js('[location.href,typeof window.mimi,typeof AudioDecoder,!!navigator.mediaDevices]'),
      )
      await js('document.querySelector(".plus").click()')
      await wait(1400)
      console.log('picked', await js('document.querySelector("article").innerText.slice(0,350)'))
      await until('document.querySelector(".title small").textContent.includes("48 kHz")')
      await js('document.querySelector("#all").click()')
      await until('document.querySelector(".clock").innerText.includes("0:01")')
      await js('document.querySelector(".fwd").click()')
      await until('document.querySelector(".clock").innerText.includes("0:11")')
      await js('document.querySelector(".next").click()')
      await until(
        'document.querySelector(".title b").innerText.includes("mp3")&&document.querySelector(".title small").innerText.includes("Stereo")',
      )
      console.log('FLAC, MP3 and seek OK')
      await js('document.querySelector("#mini").click()')
      await wait(500)
      console.log(
        'mini',
        BaseWindow.getAllWindows().map((w) => [w.getContentSize(), w.isAlwaysOnTop(), w.isResizable()]),
        await js('document.querySelectorAll(".mini").length'),
      )
      assert.equal(await js('document.querySelectorAll(".mini").length'), 2)
      assert.equal(BaseWindow.getAllWindows().length, 2)
      console.log('moved to mini', await js('document.querySelector(".clock").textContent'))
      await js('document.querySelector(".expand").click()')
      await wait(500)
      await js('document.querySelector("section .save").click()')
      await until('!!document.querySelector(".saveform")')
      await js('document.querySelector(".saveform button").click()')
      await until('!document.querySelector("dialog").open')
      const file = path.join(dir, 'Data', 'playlists.v1.json')
      console.log('list', fs.statSync(file).size, JSON.parse(fs.readFileSync(file)).lists[0].q.length)
      assert.ok(fs.statSync(file).size < 1600)
      await js(
        'document.querySelector("#settings").click();document.querySelector("#resume").click();document.querySelector("dialog .x").click();window.mimiSaveForExit()',
      )
      reloaded = true
      await new Promise((res) => {
        c.once('did-finish-load', res)
        c.reload()
      })
      await until('!!document.querySelector(".folder")')
      await js('document.querySelector(".folder").click()')
      await until('!!document.querySelector(".choose")')
      await js('document.querySelector(".choose").click()')
      await until('document.querySelector(".title small").innerText.includes("48 kHz")')
      console.log('restored', await js('document.querySelector(".title b").innerText'))
      names = ['長.flac']
      await js('document.querySelectorAll("article .plus")[1].click()')
      await until('document.querySelectorAll(".clock")[1].innerText.includes("1:00:00")')
      await until('document.querySelectorAll(".title small")[1].innerText.includes("Stereo")')
      console.log('1h FLAC, progressive waveform OK')
      await js('document.querySelectorAll(".play")[1].click()')
      await until('document.querySelectorAll(".clock")[1].innerText.includes("0:01 /")')
      await until('!document.querySelectorAll(".waveNote")[1].innerText', 600)
      // Simulate a genuine OS file drag into the renderer (including path extraction via preload).
      c.debugger.attach('1.3')
      await c.debugger.sendCommand('Emulation.setDeviceMetricsOverride', {
        width: 1200,
        height: 900,
        deviceScaleFactor: 1,
        mobile: false,
      })
      const xy = await js(
        '(()=>{const r=document.querySelector("article").getBoundingClientRect();return {x:r.x+45,y:r.y+40}})()',
      )
      const data = {
        items: [],
        files: [path.join(process.env.MIMI_FIXTURES, '短.wav')],
        dragOperationsMask: 1,
      }
      for (const type of ['dragEnter', 'dragOver', 'drop']) {
        await c.debugger.sendCommand('Input.dispatchDragEvent', { type, ...xy, data })
      }
      await wait(300)
      console.log('drop', await js('document.querySelector("article .rows").innerText'))
      await until('document.querySelector("article .rows").textContent.includes("短.wav")')
      c.debugger.detach()
      await js('document.querySelector("#sets").click()')
      await until('!!document.querySelector("dialog form")')
      await js(
        'document.querySelector("dialog form input").value="test";document.querySelector("dialog .primary").click()',
      )
      await until('!document.querySelector("dialog").open')
      const saved = JSON.parse(fs.readFileSync(file)).lists[1]
      assert.equal(saved.mix.length, 2)
      assert.equal(saved.q.length, 4)
      console.log('PASS')
      app.exit(0)
    } catch (e) {
      console.log(e)
      app.exit(1)
    }
  })
})
require('../desktop/main.cjs')
