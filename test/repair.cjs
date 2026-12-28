const { app, BaseWindow, dialog } = require('electron')
const fs = require('node:fs')
const path = require('node:path')
const assert = require('node:assert/strict')
const { mediaID } = require('../desktop/files.cjs')

const dir = fs.mkdtempSync(path.join(require('node:os').tmpdir(), 'mimi-repair-'))
const data = path.join(dir, 'Data')
const old = path.join(dir, 'old')
const moved = path.join(dir, 'new & 移動')
app.setPath('userData', dir)
for (const d of [data, old, moved]) fs.mkdirSync(d)
function wave(file) {
  const wav = Buffer.alloc(32044)
  wav.write('RIFF')
  wav.writeUInt32LE(wav.length - 8, 4)
  wav.write('WAVEfmt ', 8)
  for (const [n, pos] of [
    [16, 16],
    [8000, 24],
    [16000, 28],
    [32000, 40],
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
  fs.writeFileSync(file, wav)
  return { size: wav.length, mtime: fs.statSync(file).mtimeMs }
}
const oldFile = (name) => path.join(old, name + '.wav')
const dest = (name) => path.join(moved, name + '.wav')
const stamp = wave(dest('01'))
const eqKey = (file) => 'mimi.eq.v1/file/' + JSON.stringify([mediaID(file), stamp.size, stamp.mtime])
const preset = JSON.stringify({ on: true, gains: [3, 0, 0, 0, 0, 0, 0, 0, 0, 0] })
const song = {
  file: oldFile('01'),
  alias: 'Intro',
  clip: { start: 0.3, end: 1, tail: 0, fadeIn: 0.25 },
  ...stamp,
}
const second = { ...song, alias: 'Second', clip: { start: 1, end: 1.8, tail: 0, fadeOut: 0.1 } }
wave(dest('02'))
wave(dest('03'))
const unknown = { file: oldFile('02') }
const mismatch = { file: oldFile('03'), size: 100, mtime: 1 }
const absent = { file: oldFile('04') }
const unplugged = { file: oldFile('05') }
const savedOnly = { file: oldFile('06'), ...wave(dest('06')) }
const files = [song, unknown, mismatch, absent, unplugged, second]
function json(name, dataObject) {
  const file = path.join(data, name + '.v1.json')
  if (dataObject) fs.writeFileSync(file, JSON.stringify({ version: 1, ...dataObject }))
  return JSON.parse(fs.readFileSync(file))
}
json('settings', { prefs: { language: 'en' }, eq: { [eqKey(song.file)]: preset } })
json('session', { q: files, mix: [{ length: 5 }, { length: 1 }] })
const library = json('playlists', {
  lists: [
    { id: 'list1', name: 'Test', q: [song, savedOnly] },
    { id: 'set1', name: 'Test set', q: [second], mix: [{ length: 1 }] },
  ],
})
dialog.showOpenDialog = async (_, options) => ({
  canceled: false,
  filePaths: [options.properties.includes('openDirectory') ? moved : dest('01')],
})
app.on('web-contents-created', (_, wc) =>
  wc.once('did-finish-load', async () => {
    const js = (s) => wc.executeJavaScript(s, true)
    const click = (selector) => js('document.querySelector(' + JSON.stringify(selector) + ').click()')
    async function wait(s) {
      for (let i = 0; i < 100; i++) {
        if (await js(s)) return
        await new Promise((r) => setTimeout(r, 25))
      }
      throw Error(s + ' timed out ' + (await js('document.querySelector(".fileRepair")?.innerText')))
    }
    try {
      await wait('document.querySelectorAll(".rows .row").length===6')
      BaseWindow.getAllWindows()[0].setContentSize(420, 480)
      await js('document.querySelector(".row").dispatchEvent(new MouseEvent("dblclick",{bubbles:true}))')
      await wait('!!document.querySelector("#repairSingle")')
      assert.equal(await js('document.querySelector("#repairSaved").checked'), false)
      await click('.fileRepair .x')
      await wait('!document.querySelector(".fileRepair")')
      assert.deepEqual(json('playlists'), library)
      await click('#settings')
      await click('[data-tab=data]')
      await click('#repairScan')
      await wait('!!document.querySelector("#repairOldRoot")')
      wave(unplugged.file)
      await click('#repairCheck')
      await wait('document.querySelectorAll(".repairList > div").length===5')
      assert.match(
        await js('document.querySelector(".repairBody").innerText'),
        /Files back online|再接続した音源/,
      )
      await click('#repairBrowse')
      await wait('!!document.querySelector("#repairApply")')
      const checkSel = () =>
        js('Array.from(document.querySelectorAll("[data-row]"),e=>[e.checked,e.disabled])')
      assert.deepEqual(await checkSel(), [
        [true, false],
        [false, false],
        [false, true],
        [false, true],
        [false, true],
      ])
      assert.equal(await js('document.querySelector("#repairEQ").checked'), false)
      assert(
        await js(
          'Array.from(document.querySelectorAll(".repairBody,.repairList,.fileRepair")).every(e=>e.scrollWidth<=e.clientWidth)',
        ),
      )
      await click('#repairSaved')
      assert.match(await js('document.querySelector(".repairAffected ul").textContent'), /Test set/)
      await click('#repairEQ')
      await click('#repairAll')
      assert.deepEqual(await checkSel(), [
        [true, false],
        [true, false],
        [false, true],
        [false, true],
        [true, false],
      ])
      await click('#repairApply')
      await wait('!!document.querySelector("#repairClose")')
      assert.match(
        await js('document.querySelector(".repairBody").innerText'),
        /Files relinked|参照先を修正しました/,
      )
      assert.equal(json('settings').eq[eqKey(dest('01'))], preset)
      const q = json('session').q
      assert.deepEqual(
        q.map((t) => t.file),
        [dest('01'), dest('02'), mismatch.file, absent.file, unplugged.file, dest('01')],
      )
      assert.deepEqual(q[5].clip, second.clip)
      assert.equal(q[5].alias, second.alias)
      assert.equal(json('playlists').lists[0].q[1].file, dest('06'))
      assert.equal(json('playlists').lists[1].q[0].file, dest('01'))
      assert.equal(fs.readdirSync(path.join(data, 'Backups')).length, 1)
      await click('#repairClose')
      await wait('!document.querySelector(".fileRepair")')
      wave(mismatch.file)
      await click('#repairMove')
      await wait('!!document.querySelector("#repairCheck")')
      assert.match(await js('document.querySelector(".repairBody").innerText'), /Size or date differs/)
      assert.equal(await js('document.querySelectorAll(".repairList>div").length'), 2)
      await click('#repairBrowse')
      await wait('!!document.querySelector("#repairApply")')
      assert.equal(await js('document.querySelector("#repairApply").disabled'), true)
      console.log('PASS explicit preview, cancel, recheck, metadata conflicts, queue, library and EQ')
      app.exit(0)
    } catch (e) {
      console.error(e)
      app.exit(1)
    }
  }),
)
require('../desktop/main.cjs')
