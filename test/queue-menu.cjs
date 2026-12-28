const { app, shell, clipboard } = require('electron')
const assert = require('node:assert/strict')
const fs = require('node:fs')
const path = require('node:path')
const dir = fs.mkdtempSync(path.join(require('node:os').tmpdir(), 'mimi-menu-'))
app.setPath('userData', dir)
const data = path.join(dir, 'Data')
fs.mkdirSync(data)
const file = path.join(dir, 'local.wav')
const missing = path.join(dir, 'missing.wav')
const web = 'https://www.youtube.com/watch?v=abcdefghijk'
const wav = Buffer.alloc(16044)
wav.write('RIFF')
wav.writeUInt32LE(wav.length - 8, 4)
wav.write('WAVEfmt ', 8)
for (const [v, i] of [
  [16, 16],
  [8000, 24],
  [16000, 28],
  [16000, 40],
])
  wav.writeUInt32LE(v, i)
for (const [v, i] of [
  [1, 20],
  [1, 22],
  [2, 32],
  [16, 34],
])
  wav.writeUInt16LE(v, i)
wav.write('data', 36)
fs.writeFileSync(file, wav)
fs.writeFileSync(
  path.join(data, 'session.v1.json'),
  JSON.stringify({
    version: 1,
    visible: 2,
    mix: [{ length: 3 }, { length: 0 }],
    q: [{ file }, { file: missing }, { web }],
  }),
)

// Capture IPC targets without touching the system clipboard, opening Explorer or browsing.
const actions = []
shell.openExternal = async (url) => {
  actions.push(url)
}
shell.showItemInFolder = (path) => {
  actions.push(path)
}
clipboard.writeText = (value) => {
  actions.push(value)
}
app.on('web-contents-created', (_, wc) =>
  wc.once('did-finish-load', async () => {
    try {
      const js = (code) => wc.executeJavaScript(code, true)
      await new Promise((r) => setTimeout(r, 650))
      const result = await js(`(async()=>{
 const $=s=>document.querySelector(s)
 const boxes=document.querySelectorAll('.rows')
 const row=i=>boxes[0].children[i]
 const menu=i=>row(i).dispatchEvent(new MouseEvent('contextmenu',{bubbles:true,cancelable:true}))
 const btn=k=>$('.queueMenu:popover-open [data-action="'+k+'"]')
 const counts=()=>Array.from(boxes,b=>b.children.length)
 row(0).click()
 row(1).dispatchEvent(new MouseEvent('click',{bubbles:true,shiftKey:true}))
 menu(1)
 const multi=(!btn('play')&&!btn('edit')&&!btn('relink')&&!btn('copyPath')&&!btn('openVideo'))
 btn('move').click()
 btn('pane1').click()
 const moved=counts()
 boxes[1].dispatchEvent(new KeyboardEvent('keydown',{code:'KeyZ',ctrlKey:true}))
 const restored=counts()
 menu(0)
 btn('reveal').click()
 menu(0)
 btn('copyPath').click()
 menu(1)
 const canLocate=!!btn('relink') && !btn('reveal') && !btn('play')
 btn('copyPath').click()
 menu(2)
 btn('openVideo').click()
 row(2).dispatchEvent(new KeyboardEvent('keydown',{key:'F10',shiftKey:true,bubbles:true}))
 btn('copyURL').click()
 const invalid=await Promise.all([['reveal','not-an-id'],['openVideo','file:///tmp/foo'],['copyURL','https://youtube.com.evil.invalid/watch?v=abcdefghijk'],['bad','x']].map(args=>window.mimi.queueSource(...args).then(()=>false,()=>true)))
 return {multi,canLocate,moved,restored,invalid}
 })()`)
      assert.deepEqual(result, {
        multi: true,
        canLocate: true,
        moved: [1, 2],
        restored: [3, 0],
        invalid: [true, true, true, true],
      })
      await new Promise((r) => setTimeout(r, 120))
      assert.deepEqual(actions.sort(), [file, file, missing, web, web].sort())
      console.log('Queue context menu and source IPC OK')
      app.exit(0)
    } catch (e) {
      console.error(e)
      app.exit(1)
    }
  }),
)
require('../desktop/main.cjs')
