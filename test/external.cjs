const { app } = require('electron')
const fs = require('node:fs')
const assert = require('node:assert/strict')
const dir = fs.mkdtempSync('/tmp/mimi-open-')
app.setPath('userData', dir)
const wav = Buffer.alloc(160044)
wav.write('RIFF')
wav.writeUInt32LE(wav.length - 8, 4)
wav.write('WAVEfmt ', 8)
for (const [n, pos] of [
  [16, 16],
  [8000, 24],
  [16000, 28],
  [160000, 40],
])
  wav.writeUInt32LE(n, pos)
for (const [n, pos] of [
  [1, 20],
  [1, 22],
  [2, 32],
  [16, 34],
])
  wav.writeUInt16LE(n, pos)
wav.write('data', 36)
for (const name of ['雨 1', 'wind', 'sea']) fs.writeFileSync(dir + '/' + name + '.wav', wav)
process.argv.push(dir + '/雨 1.wav')
app.on('web-contents-created', (_, wc) =>
  wc.once('did-finish-load', async () => {
    const wait = () => new Promise((r) => setTimeout(r, 1800))
    const rows = () =>
      wc.executeJavaScript(
        'Array.from(document.querySelectorAll(".rows")[0].children,r=>[r.textContent,r.className])',
      )
    try {
      await wait()
      const a = await rows()
      console.log(a)
      assert.match(a[0][0], /雨 1/)
      for (const name of ['wind', 'sea'])
        app.emit('second-instance', {}, [process.execPath, __filename, '--', name + '.wav'], dir)
      await wait()
      const b = await rows()
      console.log(b)
      assert.equal(b.length, 3)
      assert.match(b[1][0], /wind/)
      assert.match(b[1][1], /sel/)
      assert.match(b[2][0], /sea/)
      await wc.executeJavaScript('document.querySelector("#settings").click()')
      assert.equal(await wc.executeJavaScript('document.querySelector("#openTarget").value'), 'first')
      app.exit(0)
    } catch (e) {
      console.error(e)
      app.exit(1)
    }
  }),
)
require('../desktop/main.cjs')
