const fs = require('node:fs')
const path = require('node:path')
const assert = require('node:assert/strict')

module.exports = async ({ c, js, root, wait, coords, drop, bg }) => {
  const dest = 'article .title'
  const rows = () =>
    js('Array.from(document.querySelectorAll("article:first-child .row .grow.cut"),r=>r.textContent)')
  const drag = async (items, mask, files = []) => {
    const pos = await coords(dest)
    const data = {
      items: Object.entries(items).map(([mimeType, data]) => ({ mimeType, data })),
      dragOperationsMask: mask,
      files,
    }
    for (const type of ['dragEnter', 'dragOver', 'drop'])
      await c.debugger.sendCommand('Input.dispatchDragEvent', { type, ...pos, data })
    await wait(180)
  }
  await js('document.querySelector("#settings").click();document.querySelector("[data-tab=audio]").click()')
  assert.equal(await js('document.querySelector("#urlStart").checked'), false)
  await js('document.querySelector("#urlStart").click();document.querySelector("dialog .x").click()')
  await wait(150)
  const yt = 'https://youtu.be/abcdefghijk?t=1m2s'
  await drag({ 'text/uri-list': yt, 'text/plain': yt }, 2)
  assert.deepEqual(await rows(), ['YouTube · abcdefghijk1:02 〜 最後'])
  const tooltip = () => js('document.querySelector(".mix label input").title')
  assert.match(await tooltip(), /52%$/)
  await js('const master=document.querySelector(".master input");master.value=50;master.oninput()')
  assert.match(await tooltip(), /32.5%$/)
  await js('const pane=document.querySelector(".mix label input");pane.value=40;pane.oninput()')
  assert.match(await tooltip(), /20%$/)
  await drag(
    {
      'text/uri-list': 'https://example.org/image.png',
      'text/plain': '動画',
      'text/html':
        '<a href="https://www.nicovideo.jp/watch/sm123?from=8&amp;end=30"><img src="https://example.org/image.png"></a>',
    },
    1,
    [bg],
  )
  assert.equal((await rows())[1], 'ニコニコ · sm1230:08 〜 0:30')
  assert.equal(await js('document.body.classList.contains("wall")'), false)
  const link = path.join(root, '動画.url')
  fs.writeFileSync(link, '\ufeff[InternetShortcut]\r\nURL=https://nico.ms/sm456\r\n', 'utf16le')
  await drop(dest, [link])
  assert.equal((await rows())[2], 'ニコニコ · sm456')
  await js(
    "window.sendDrop=(items,filename)=>{const dt=new DataTransfer();for(const [k,v] of Object.entries(items))dt.setData(k,v);if(filename)dt.items.add(new File(['[InternetShortcut]\\nURL=https://nico.ms/sm88'],filename));document.querySelector('article .row').dispatchEvent(new DragEvent('drop',{dataTransfer:dt,bubbles:true,cancelable:true}))};void 0",
  )
  await js(
    "sendDrop({'text/plain':'動画の名前','text/x-moz-url':'https://nico.ms/sm7\\r\\n動画\\r\\nhttps://nico.ms/sm8\\r\\n動画'})",
  )
  await js("sendDrop({'text/x-moz-url-data':'https://nico.ms/sm9'},'動画.url')")
  await js(
    "sendDrop({'text/uri-list':'# https://nico.ms/sm1\\r\\nhttps://nico.ms/sm10\\r\\nhttps://nico.ms/sm11'})",
  )
  await js(
    "sendDrop({'text/html':'<a href=\"https://www.youtube.com.example.net/watch?v=abcdefghijk\">動画</a>'})",
  )
  assert.deepEqual(
    (await rows()).slice(3),
    [7, 8, 9, 10, 11].map((n) => 'ニコニコ · sm' + n),
  )
  assert.match(await js('document.querySelector("#msg").textContent'), /Ctrl/)
  const url = 'https://www.bilibili.com/ja/video/BV1xx411c7mD/?p=2&t=62'
  await drag({ 'text/uri-list': url, 'text/plain': url }, 2)
  assert.equal((await rows()).at(-1), 'Bilibili · BV1xx411c7mD P21:02 〜 最後')
  console.log(
    'PASS Bilibili /ja/ drag, link-only, thumbnail, HTML fallback, shortcuts, Mozilla, multiple URLs, unsupported links and volume hints',
  )
}
