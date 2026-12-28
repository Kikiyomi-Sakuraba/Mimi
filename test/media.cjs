const { app, dialog } = require('electron')
const fs = require('node:fs'),
  path = require('node:path'),
  os = require('node:os'),
  assert = require('node:assert/strict')
const root = fs.mkdtempSync(path.join(os.tmpdir(), 'mimi32-'))
app.setPath('userData', root)
const wait = (ms) => new Promise((r) => setTimeout(r, ms))
const fixture = (name) => path.join(process.env.MIMI_FIXTURES, name)
const bg = path.join(__dirname, '../desktop/mimi.png')
dialog.showErrorBox = (t, e) => {
  console.log(t, e)
  app.exit(1)
}
dialog.showOpenDialog = async (_window, o) => {
  assert.ok(o.filters[0].extensions.includes('mp4'))
  return { filePaths: [fixture('noaudio.mp4')] }
}
app.on('web-contents-created', (_, c) => {
  const js = (s) => c.executeJavaScript(s, true)
  c.on('console-message', (e) => console.log('web', e.message.slice(0, 140)))
  async function until(expr) {
    for (let i = 0; i < 115; i++) {
      if (await js(expr)) return
      await wait(80)
    }
    throw Error('timeout ' + expr)
  }
  async function coords(sel) {
    return js(
      `(()=>{let r=document.querySelector(${JSON.stringify(sel)}).getBoundingClientRect();return {x:Math.floor(r.x+r.width/2),y:Math.floor(r.y+r.height/2)}})()`,
    )
  }
  async function click(sel, modifiers = []) {
    const pos = await coords(sel)
    for (const type of ['mouseMove', 'mouseDown', 'mouseUp'])
      c.sendInputEvent({ type, ...pos, modifiers, button: 'left', clickCount: 1 })
    await wait(180)
  }
  async function playRow(sel) {
    await js(`document.querySelector(${JSON.stringify(sel)}).scrollIntoView({block:"nearest"})`)
    const pos = await coords(sel)
    for (const clickCount of [1, 2])
      for (const type of ['mouseDown', 'mouseUp'])
        c.sendInputEvent({ type, ...pos, button: 'left', clickCount })
    await wait(180)
  }
  async function drop(sel, files) {
    const pos = await coords(sel)
    const data = { items: [], files, dragOperationsMask: 1 }
    for (const type of ['dragEnter', 'dragOver', 'drop'])
      await c.debugger.sendCommand('Input.dispatchDragEvent', { type, ...pos, data })
    await wait(200)
  }
  function reload() {
    return new Promise((r) => {
      c.once('did-finish-load', r)
      c.reload()
    })
  }
  c.once('did-finish-load', async () => {
    try {
      c.debugger.attach('1.3')
      await c.debugger.sendCommand('Page.enable')
      await c.debugger.sendCommand('Page.addScriptToEvaluateOnNewDocument', {
        source: `
    window.players=[]
    const connect=AudioContext.prototype.createMediaElementSource
    AudioContext.prototype.createMediaElementSource=function(a){
     const source=connect.call(this,a), meter=this.createAnalyser()
     source.connect(meter);players.push({a,meter})
     return source
    }
    window.peak=()=>{const buf=new Float32Array(2048);players[0].meter.getFloatTimeDomainData(buf);return Math.max(...buf)}
   `,
      })
      await reload()
      await until('players.length===2&&players[0].a.duration>0')
      await click('nav button:last-child')
      await drop('article .title', [bg])
      await until('document.body.classList.contains("wall")')
      assert.equal(await js('document.querySelectorAll("article:first-child .row").length'), 4)
      await click('#settings')
      await click('[data-tab=wall]')
      await click('#clearImage')
      await until('!document.body.classList.contains("wall")')
      await drop('.photoSample', [bg])
      await until('document.body.classList.contains("wall")')
      assert.ok(fs.statSync(path.join(root, 'Data', 'background.webp')).size)
      await click('#clearImage')
      await click('dialog .x')
      console.log('Image D&D in player and settings OK')
      const files = ['動画.mp4', '動画.mov', '動画.m4v', '動画.mkv', '動画.webm', '一章.flac']
      await drop('article .title', [...files.map(fixture), bg])
      await until('document.querySelectorAll("article:first-child .row").length===6')
      assert(!(await js('document.body.classList.contains("wall")')))
      for (const [i, name] of files.entries()) {
        await playRow('article:first-child .row:nth-child(' + (i + 1) + ') .cut')
        await until('players[0].a.currentTime>.18&&!players[0].a.paused&&peak()>.04')
        await until('document.querySelector(".title small").textContent.includes("48 kHz")')
        const data = await js(
          '[document.querySelector(".title b").textContent,players[0].a.videoTracks.selectedIndex,peak()]',
        )
        console.log('audio', data)
        assert.equal(data[0], name)
        assert.equal(data[1], -1)
      }
      await playRow('article:first-child .row:first-child .cut')
      await until('players[0].a.currentTime>.1&&peak()>.04')
      await click('.play')
      await js('players[0].a.currentTime=4')
      await until('document.querySelector(".clock").textContent==="0:04 / 0:12"')
      await click('.clock')
      await until('document.querySelector(".clock").textContent==="-0:08 / 0:12"')
      assert.equal(await js('players[0].a.currentTime'), 4)
      await click('#mini')
      await until('!!document.querySelector(".mini .clock")')
      assert.equal(await js('document.querySelector(".mini .clock").textContent'), '-0:08 / 0:12')
      await click('.mini[data-channel="2"] .clock', ['shift'])
      await until(
        'Array.from(document.querySelectorAll(".mini .clock")).every(x=>x.textContent.startsWith("-"))',
      )
      await click('.mini[data-channel="1"] .clock')
      const modes = () =>
        js('[...document.querySelectorAll("article .clock")].map(e=>e.textContent.startsWith("-"))')
      assert.deepEqual(await modes(), [true, false, true])
      c.sendInputEvent({ type: 'mouseMove', x: 1, y: 1 })
      await wait(200)
      fs.writeFileSync('/tmp/m32mini.png', (await c.capturePage()).toPNG())
      await click('.expand')
      await until('!document.querySelector(".mini")')
      await js('window.mimiSaveForExit()')
      await reload()
      await until(
        'players.length===3&&players.every(p=>p.a.duration>0)&&document.querySelector(".clock").textContent==="-0:08 / 0:12"',
      )
      assert.deepEqual(await modes(), [true, false, true])
      assert.equal(await js('document.querySelector(".title b").textContent'), '動画.mp4')
      await click('article:last-child .plus')
      await until('document.querySelector("article:last-child .row").textContent.includes("音声なし")')
      assert.ok(await js('players[2].a.paused'))
      console.log('MOVIES, CLOCK, MINI, RESTORE AND SILENT VIDEO PASS')
      c.debugger.detach()
      app.exit()
    } catch (e) {
      console.log(e)
      console.log(await js('document.body.innerText.slice(0,650)'))
      app.exit(1)
    }
  })
})
require('../desktop/main.cjs')
