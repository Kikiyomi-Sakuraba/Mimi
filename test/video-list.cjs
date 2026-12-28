const { app } = require('electron')
const assert = require('node:assert/strict')
app.setPath('userData', require('fs').mkdtempSync('/tmp/mimi-video-list-'))
app.on('web-contents-created', (_, wc) =>
  wc.once('did-finish-load', async () => {
    try {
      await new Promise((r) => setTimeout(r, 700))
      const js = (s) => wc.executeJavaScript(s, true)
      const result = await js(`(()=>{
 const $=s=>document.querySelector(s)
 const data=new DataTransfer()
 data.setData('text/html','<a href="/watch?v=abcdefghijk&t=42">A</a><a href="https://youtu.be/abcdefghijk">B</a><a href="/watch/sm123">C</a>')
 $('.webAdd').click()
 $('textarea').dispatchEvent(new ClipboardEvent('paste',{clipboardData:data,bubbles:true,cancelable:true}))
 const links=$('textarea').value.trim().split('\\n')
 $('form.itemForm .primary').click()
 const list=$('.rows')
 const first=list.children.length
 const before=list.querySelectorAll('.segment').length
 $('#settings').click()
 $('[data-tab=audio]').click()
 $('#urlStart').click()
 $('dialog .x').click()
 $('article').dispatchEvent(new DragEvent('drop',{dataTransfer:data,bubbles:true,cancelable:true}))
 return [links,first,before,list.children.length,list.querySelector('.segment')?.textContent]
 })()`)
      console.log(result)
      assert.equal(result[0].length, 2)
      assert.deepEqual(result.slice(1, 4), [2, 0, 4])
      assert.match(result[4], /0:42/)
      app.exit(0)
    } catch (e) {
      console.error(e)
      app.exit(1)
    }
  }),
)
require('../desktop/main.cjs')
