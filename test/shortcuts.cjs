const { app, dialog } = require('electron')
const assert = require('node:assert/strict')
const fs = require('node:fs')
const path = require('node:path')
const root = fs.mkdtempSync(path.join(require('node:os').tmpdir(), 'mimi-keys-'))
app.setPath('userData', root)
let dialogs = 0
dialog.showOpenDialog = async () => {
  dialogs++
  return { canceled: true, filePaths: [] }
}
const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms))
app.on('web-contents-created', (_, wc) =>
  wc.once('did-finish-load', async () => {
    const js = (code) => wc.executeJavaScript(code, true)
    const press = async (keyCode, modifiers = ['control']) => {
      for (const type of ['keyDown', 'keyUp']) wc.sendInputEvent({ type, keyCode, modifiers })
      await wait(150)
    }
    try {
      await wait(500)
      await js(`window.q=s=>document.querySelector(s)
        window.targets=[]
        document.querySelectorAll('article .plus').forEach((b,i)=>b.addEventListener('click',()=>targets.push(i)))
        q('article:nth-child(2) .plus').focus()`)
      await press('O')
      assert.deepEqual(await js('targets'), [1])
      assert.equal(dialogs, 1)
      await js('q("nav button").click()')
      await press('O')
      assert.deepEqual(await js('targets'), [1, 0])
      assert.equal(dialogs, 2)
      await press(',')
      assert(await js('!!q("dialog[open] #urlStart")'))
      await press('M')
      await press('O')
      assert(await js('q("#compact").hidden && !!q("dialog[open]")'))
      assert.equal(dialogs, 2)
      await press('Escape', [])
      await js(`const input=document.createElement('input')
        document.body.append(input)
        input.focus()`)
      await press('M')
      await press(',')
      await press('O')
      await js(`input.remove()
        for (const extra of [{repeat:true},{isComposing:true},{altKey:true},{shiftKey:true}])
          document.body.dispatchEvent(new KeyboardEvent('keydown', {bubbles:true,key:'o',ctrlKey:true,...extra}))`)
      assert(await js('q("#compact").hidden && !q("dialog[open]")'))
      assert.equal(dialogs, 2)
      await press('M')
      assert(await js('!q("#compact").hidden'))
      await press('O')
      assert.equal(dialogs, 2)
      await press('M')
      assert(await js('q("#compact").hidden'))
      console.log('PASS shortcuts, pane targets, dialogs, text input, mini player')
      app.exit(0)
    } catch (e) {
      console.error(e)
      app.exit(1)
    }
  }),
)
require('../desktop/main.cjs')
