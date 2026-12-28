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
    for (let i = 0; i < 380; i++) {
      if (await js(expr)) return
      await wait(80)
    }
    throw Error('timeout ' + expr)
  }
  async function coords(sel) {
    return js(
      `(()=>{let r=document.querySelector("${sel}").getBoundingClientRect();return {x:Math.floor(r.x+r.width/2),y:Math.floor(r.y+r.height/2)}})()`,
    )
  }
  async function click(sel, modifiers = []) {
    const pos = await coords(sel)
    for (const type of ['mouseMove', 'mouseDown', 'mouseUp'])
      c.sendInputEvent({ type, ...pos, modifiers, button: 'left', clickCount: 1 })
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
      if (process.env.MIMI_DROP_TEST) {
        await require('./links.cjs')({ c, js, root, wait, coords, drop, bg })
        return app.exit()
      }
      const shot = async (name) =>
        fs.writeFileSync('/tmp/m41' + name + '.png', (await c.capturePage()).toPNG())
      const input = (s, v) =>
        js('document.querySelector(' + JSON.stringify(s) + ').value=' + JSON.stringify(v))
      const song = path.join(root, '一章.flac')
      fs.copyFileSync(fixture('一章.flac'), song)
      fs.copyFileSync(bg, path.join(root, 'cover.png'))
      await drop('article .title', [song])
      await until('document.querySelectorAll("article:first-child .fileIcon img.loaded").length===2')
      await js(
        'document.querySelector("#settings").click();document.querySelector("[data-tab=look]").click();document.querySelector("#localArt").click()',
      )
      assert.equal(await js('document.querySelectorAll("article:first-child .fileIcon img").length'), 0)
      await js('document.querySelector("#localArt").click();document.querySelector("dialog .x").click()')
      await until('document.querySelectorAll("article:first-child .fileIcon img.loaded").length===2')
      await until('players[0].a.duration>0')
      await click('.row .pencil')
      await input('#alias', '静かな導入')
      await input('#begin', '0:02')
      await js(
        "document.querySelector('#finish').value='end';document.querySelector('#finish').onchange()",
      )
      await input('#endAt', '0:04')
      await js("document.querySelector('#endAt').dispatchEvent(new Event('input'))")
      await click('#fadeIn')
      await click('#fadeOut')
      await wait(500)
      await shot('editor')
      await click('form .primary')
      await until('players[0].a.currentTime===2')
      await click('.row .pencil')
      await input('#alias', '最後の余韻')
      await input('#begin', '0:07')
      await js(
        "document.querySelector('#finish').value='tail';document.querySelector('#finish').onchange()",
      )
      await input('#endAt', '2')
      await click('form .duplicate')
      await click('#settings')
      await click('[data-tab=audio]')
      await js('document.querySelector("#urlStart").scrollIntoView({ block: "center" })')
      await click('#urlStart')
      assert(await js('document.querySelector("#urlStart").checked'))
      await click('dialog .x')
      await click('.webAdd')
      await input(
        'textarea',
        process.env.MIMI_BILI
          ? 'https://www.bilibili.com/ja/video/BV1xx411c7mD/?p=2&t=2&end=10'
          : process.env.MIMI_NICO
            ? 'https://nico.ms/sm12345?from=2&end=10'
            : 'https://youtu.be/abcdefghijk?si=tracking&t=2&end=10',
      )
      await click('form .primary')
      await until('document.querySelectorAll("article:first-child .row").length===3')
      await click('.rows .row:nth-child(3) .pencil')
      await click('#fadeIn')
      await click('#fadeOut')
      await click('form .primary')
      await js(
        `const rows=document.querySelectorAll("article:first-child .row");const dt=new DataTransfer();rows[2].dispatchEvent(new DragEvent("dragstart",{dataTransfer:dt,bubbles:true}));rows[1].dispatchEvent(new DragEvent("drop",{dataTransfer:dt,bubbles:true}))`,
      )
      await js('window.mimiSaveForExit()')
      await reload()
      await until('players.length===2&&players[0].a.currentTime===2')
      await until('!!document.querySelector(".title .fileIcon img.loaded")')
      console.log('LOCAL COVER, TOGGLE, RESTORE PASS')
      assert.equal(await js('document.querySelector(".title b").textContent'), '静かな導入')
      await js(
        "document.querySelector('.mono').click();let panBar=document.querySelector('.rail input');panBar.value=100;panBar.oninput()",
      )
      await click('#settings')
      await click('[data-tab=audio]')
      await js(
        'document.querySelector("#firefox button").click()',
      )
      await until('!!document.querySelector("#firefox input[readonly]")')
      const code = await js('document.querySelector("#firefox input[readonly]").value')
      const [port, key] = code.split('-')
      const timerVolumes = []
      if (process.env.MIMI_FF_TEST) {
        await js('window.mimi.onRemote(m=>console.log(JSON.stringify(m)))')
        fs.writeFileSync(process.env.MIMI_FF_TEST, code)
      } else {
        const WS = require('../dist/ws.cjs')
        const socket = new WS('ws://127.0.0.1:' + port + '/mimi', { origin: 'moz-extension://abcde' })
        const hello = require('node:crypto').randomBytes(18).toString('hex')
        socket.on('open', () => socket.send(JSON.stringify({ hello })))
        socket.on('message', (buf) => {
          const m = JSON.parse(buf.toString())
          if (m.nonce) {
            const mac = (role) =>
              require('node:crypto')
                .createHmac('sha256', key)
                .update(role + ':' + hello + ':' + m.nonce)
                .digest('hex')
            assert.equal(m.proof, mac('server'))
            return socket.send(JSON.stringify({ proof: mac('client') }))
          }
          const reply = (state, current = 3) =>
            socket.send(
              JSON.stringify({ ...m, state, current, duration: 21, title: '水辺の音 • テスト' }),
            )
          if (m.op === 'open') {
            assert.equal(m.web, 'https://www.youtube.com/watch?v=abcdefghijk')
            assert.deepEqual(m.config.clip, { start: 2, end: 10, tail: 0, fadeIn: 1, fadeOut: 1 })
            assert(m.config.mono && m.config.pan === 1 && m.separate)
            assert.equal(m.volume, 0.52)
            reply(process.env.MIMI_FF_BLOCKED ? 'blocked' : 'playing')
          }
          if (m.op === 'volume' && process.env.MIMI_FF_BLOCKED) assert.fail('mini changed volume')
          if (m.op === 'volume') timerVolumes.push(m.volume)
          if (m.op === 'pause') reply('paused')
          if (m.op === 'seek') reply('paused', m.time)
          if (m.op === 'play') {
            reply('playing', 9)
            setTimeout(() => reply('ended', 21), 650)
          }
          if (m.op === 'close') setTimeout(() => reply('closed'), 350)
        })
      }
      await until('document.querySelector("#firefox").textContent.includes("接続済み")')
      await click('dialog .x')
      await click('.loop')
      await js(`window.didLoop=false
        players[0].a.addEventListener('seeked',()=>{
          if(Math.abs(players[0].a.currentTime-2)<0.25)window.didLoop=true
        },{once:true})`)
      await click('.play')
      await until('window.didLoop && !players[0].a.paused')
      await click('.loop')
      await click('.loop')
      if (process.env.MIMI_FF_BLOCKED) {
        await until('document.querySelector(".webPanel b").textContent.includes("ブロック")')
        await until(
          'document.querySelector(".webPanel.blocked small").textContent.includes("音声と動画を許可")',
        )
        await wait(600)
        await shot('blocked')
        await click('nav button:last-child')
        await wait(300)
        await shot('blockedNarrow')
        await click('#mini')
        await until('document.querySelector(".mini .cut").textContent.includes("ブラウザーで再生を許可")')
        if (!process.env.MIMI_FF_TEST) {
          await click('.mini .play')
          await until('!document.querySelector(".webPanel.blocked")')
        }
        console.log('BLOCKED TEST OK')
        return app.exit()
      }
      await until('document.querySelector(".webPanel b").textContent==="再生中"')
      await wait(1250)
      assert(await js("document.querySelector('.webPanel input').value>=2"))
      await shot('playing')
      if (process.env.MIMI_POSTER_TEST) {
        assert(await js('!!document.querySelector(".webSource .title .fileIcon img.loaded")'))
        assert(await js('!!document.querySelector(".webSource .row.sel .fileIcon img.loaded")'))
        console.log('POSTER loaded in title and queue')
      }
      if (!process.env.MIMI_FF_TEST) {
        // A local pane and a mock Companion tab should fade and stop together.
        await js(`document.querySelectorAll("article .play")[1].click()
          window.realNow=Date.now
          window.now=Date.now()
          Date.now=()=>window.now
          document.querySelector("#sleep").click()
          document.querySelector(".sleepEditPreset").click()
          document.querySelector("#sleepMinutes").value=1
          document.querySelector("#sleepEditor .primary").click()
          document.querySelector("#sleepSetup .primary").click()
          window.now+=45000
          window.dispatchEvent(new Event("focus"))`)
        await until('!players[1].a.paused')
        await wait(300)
        assert(timerVolumes.includes(0.26))
        await js(`window.now+=15000
          window.dispatchEvent(new Event("focus"))
          Date.now=window.realNow;void 0`)
        await until('players[1].a.paused')
        await wait(300)
        assert.deepEqual(timerVolumes.slice(-2), [0, 0.52])
        assert.equal(await js('document.querySelector("#sleep span").textContent'), '')
        console.log('PASS sleep timer with simultaneous browser and local playback')
      } else await click('.play')
      await until('document.querySelector(".webPanel b").textContent==="一時停止"')
      await js(`const bar=document.querySelector('.webPanel input');bar.value=9;bar.oninput()`)
      await until('document.querySelector(".clock").textContent.startsWith("0:09")')
      await click('.play')
      await until('players[0].a.currentTime>=7&&!players[0].a.paused')
      await until('players[0].a.currentTime===7&&players[0].a.paused')
      await shot('final')
      console.log('PASS clip, duplicate, loop, restore, local > Firefox > local, pause, seek, end, tail')
      app.exit()
    } catch (e) {
      console.log(e)
      console.log(await js('document.body.innerText.slice(0,800)'))
      app.exit(1)
    }
  })
})
require('../desktop/main.cjs')
