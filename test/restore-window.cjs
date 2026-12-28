const { app, BaseWindow } = require('electron')
const fs = require('node:fs')
const assert = require('node:assert/strict')
app.setPath('userData', fs.mkdtempSync('/tmp/mimi-restore-'))
const wait = (ms) => new Promise((r) => setTimeout(r, ms))
app.on('web-contents-created', (_, wc) =>
  wc.once('did-finish-load', async () => {
    try {
      await wait(450)
      const js = (s) => wc.executeJavaScript(s, true)
      const w = BaseWindow.getAllWindows()[0]
      const v = w.contentView.children[0]
      await js(
        'document.querySelector("#settings").click(); document.querySelector("[data-tab=look]").click()',
      )
      w.setPosition(40, 45)
      await wait(100)
      const size = w.getContentSize.bind(w)
      // Simulate transient zero client area before the native minimize event.
      w.getContentSize = () => [0, 0]
      w.emit('resize')
      w.getContentSize = size
      console.log('transient', v.getBounds())
      assert.deepEqual([v.getBounds().width, v.getBounds().height], size())
      for (let i = 0; i < 3; i++) {
        v.setBounds({ x: 0, y: 0, width: 1, height: 1 })
        w.emit('restore')
        await wait(220)
        assert.deepEqual([v.getBounds().width, v.getBounds().height], size())
        assert(
          await js(
            'document.querySelector("dialog").open && document.querySelector("#miniWidth").offsetWidth>0',
          ),
        )
      }
      const pos = await js(
        '(()=>{const b=document.querySelector("dialog .x").getBoundingClientRect();return {x:Math.round(b.x+b.width/2),y:Math.round(b.y+b.height/2)}})()',
      )
      for (const type of ['mouseDown', 'mouseUp'])
        wc.sendInputEvent({ ...pos, type, button: 'left', clickCount: 1 })
      await wait(200)
      assert(await js('!document.querySelector("dialog").open'))
      console.log('restore OK')
      app.exit(0)
    } catch (e) {
      console.error(e)
      app.exit(1)
    }
  }),
)
require('../desktop/main.cjs')
