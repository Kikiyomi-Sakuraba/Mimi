const { app, dialog } = require('electron')
const assert = require('node:assert/strict')
const fs = require('node:fs')
const os = require('node:os')
const path = require('node:path')

const root = fs.mkdtempSync(path.join(os.tmpdir(), 'mimi-wave-'))
const song = path.join(root, 'track.flac')
fs.copyFileSync(path.join(process.env.MIMI_FIXTURES, '一章.flac'), song)
app.setPath('userData', root)
dialog.showOpenDialog = async () => ({ filePaths: [song] })
const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms))
app.on('web-contents-created', (_, wc) =>
  wc.once('did-finish-load', async () => {
    const js = (code) => wc.executeJavaScript(code, true)
    const until = async (expr) => {
      for (let i = 0; i < 150; i++) {
        if (await js(expr)) return
        await wait(50)
      }
      throw Error('timeout: ' + expr)
    }
    const reload = async () => {
      await js('window.mimiSaveForExit()')
      await new Promise((resolve) => {
        wc.once('did-finish-load', resolve)
        wc.reload()
      })
      await until(
        '!q("header").inert && document.querySelectorAll("article .title small").length===2 && [...document.querySelectorAll("article .title small")].every(n=>n.textContent.includes("kHz"))',
      )
    }
    try {
      await until('typeof window.mimiSaveForExit==="function"')
      wc.debugger.attach('1.3')
      await wc.debugger.sendCommand('Page.enable')
      await wc.debugger.sendCommand('Page.addScriptToEvaluateOnNewDocument', {
        source: `
      window.q=s=>document.querySelector(s)
      window.workers=0;window.demos=0
      const url=URL.createObjectURL.bind(URL)
      URL.createObjectURL=(blob)=>{
        if(blob.type==='audio/wav') demos++
        return url(blob)
      }
      window.Worker=class extends Worker {
        constructor(...args){super(...args);workers++}
      }
    `,
      })
      // Restoring demo tracks generates only the two selected samples, never a worker.
      await reload()
      assert.deepEqual(await js('[demos,workers]'), [2, 0])
      await js('document.querySelectorAll("article .plus").forEach(b=>b.click())')
      await until(
        '[...document.querySelectorAll(".title small")].every(n=>n.textContent.includes("48 kHz"))',
      )
      assert.equal(await js('workers'), 1)
      await js('q(".row .pencil").click();q("#alias").value="edited";q(".itemDialog .primary").click()')
      await js(
        'q(".row .pencil").click();q("#alias").value="copy";q("#begin").value="0:02";q(".duplicate").click()',
      )
      await js('q(".next").click()')
      await until(
        'q(".title b").textContent==="copy" && q(".title small").textContent.includes("48 kHz")',
      )
      await js('q(".play").click()')
      assert.equal(await js('workers'), 1)
      // Restore both panes and the edited duplicate. No throwaway WAVs.
      await reload()
      assert.deepEqual(await js('[demos,workers,q(".title b").textContent]'), [0, 1, 'copy'])
      await until('q(".wave").getAttribute("aria-valuenow")==="2"')
      await js(`window.resets=0
      new MutationObserver(r=>resets+=r.length).observe(q("canvas"),{attributes:true,attributeFilter:['width','height']})
      q(".wave").dispatchEvent(new KeyboardEvent("keydown",{key:"ArrowRight"}))`)
      await until('q(".wave").getAttribute("aria-valuenow")==="7"')
      assert.equal(await js('resets'), 0)
      // The same path with updated metadata must not reuse stale peaks.
      fs.utimesSync(song, new Date(), new Date(1000000000000))
      await js('q("article .plus").click()')
      await until('document.querySelectorAll("article:first-child .row").length===3')
      await js('q(".next").click()')
      await until('workers===2 && q(".title small").textContent.includes("48 kHz")')
      console.log('PASS demo lifecycle, restored and edited tracks, shared peaks and canvas reuse')
      app.exit(0)
    } catch (e) {
      console.error(e)
      app.exit(1)
    }
  }),
)
require('../desktop/main.cjs')
