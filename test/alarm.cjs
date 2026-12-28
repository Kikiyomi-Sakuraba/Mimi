const { app, dialog, powerMonitor, BaseWindow } = require('electron')
const fs = require('node:fs')
const path = require('node:path')
const assert = require('node:assert/strict')
const root = fs.mkdtempSync(path.join(require('node:os').tmpdir(), 'mimi-alarm-'))
app.setPath('userData', root)
const file = path.join(root, '星明かり.wav')
const data = path.join(root, 'Data')
const settings = path.join(data, 'settings.v1.json')
fs.mkdirSync(data)
fs.writeFileSync(
  settings,
  JSON.stringify({
    version: 1,
    prefs: { language: 'ja', alarm: { times: ['06:19', '10:23', '08:11'], delays: [17, 60, 30] } },
    eq: {},
  }),
)
// A quiet 1 s test signal.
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
for (let i = 0; i < 8000; i++)
  wav.writeInt16LE(Math.round(500 * Math.sin((i * 2 * Math.PI * 440) / 8000)), 44 + i * 2)
fs.writeFileSync(file, wav)
dialog.showOpenDialog = async () => ({ filePaths: [file] })
const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms))
app.on('web-contents-created', (_, wc) =>
  wc.once('did-finish-load', async () => {
    const js = (code) => wc.executeJavaScript(code, true)
    const click = (sel) => js(`q('${sel}').click()`)
    const until = async (expr) => {
      for (let i = 0; i < 90; i++) {
        if (await js(expr)) return
        await wait(75)
      }
      throw Error('timeout: ' + expr)
    }
    const wake = async (ms) => {
      await js('window.now+=' + ms)
      powerMonitor.emit('resume')
      await wait(200)
    }
    async function init() {
      await js(
        `window.q=s=>document.querySelector(s);window.now=Date.now();Date.now=()=>window.now;void 0`,
      )
      await until('!q("header").inert && !!q("article")')
      await js(`window.alarms=[];window.media=[]
      window.levels=[];window.buses=[]
      const gain=AudioContext.prototype.createGain
      AudioContext.prototype.createGain=function(){
        const bus=gain.call(this), fade=bus.gain.linearRampToValueAtTime
        buses.push(bus)
        bus.gain.linearRampToValueAtTime=(v,t)=>{
          levels.push([v,Math.round((t-this.currentTime)*10)/10])
          return fade.call(bus.gain,v,t)
        }
        return bus
      }
      const create=AudioContext.prototype.createBufferSource
      AudioContext.prototype.createBufferSource=function(){ const b=create.call(this);alarms.push(b);return b }
      const audio=AudioContext.prototype.createMediaElementSource
      AudioContext.prototype.createMediaElementSource=function(el){media.push(el);return audio.call(this,el)};void 0`)
    }
    try {
      await init()
      BaseWindow.getAllWindows()[0].setContentSize(800, 740)
      await click('#alarm')
      assert.equal(await js('q("#alarmVolume").max'), '50')
      assert(await js('q("#alarmFade").checked && q("#alarmSeconds").value==="60"'))
      assert(await js('!q("#alarmTime") && !q("#alarmDelay") && q(".alarmChoices").children.length===5'))
      assert.equal(await js('q(".alarmChoices [aria-pressed=true]").value'), '06:19')
      await click('.alarmChoices button:nth-child(2)')
      assert.equal(await js('q(".alarmChoices [aria-pressed=true]").value'), '10:23')
      await js(
        'q(".alarmChoices [aria-pressed=true]").dispatchEvent(new KeyboardEvent("keydown",{key:"F2"}))',
      )
      assert.equal(await js('document.activeElement.id'), 'alarmTime')
      await js('q("#alarmTime").value="24:00"')
      assert(await js('!q("#alarmEditor").checkValidity()'))
      await js('q("#alarmRange").value=1439;q("#alarmRange").oninput()')
      assert.equal(await js('q("#alarmTime").value'), '23:59')
      await js('q("#alarmTime").value="00:00";q("#alarmTime").oninput()')
      assert.equal(await js('q("#alarmRange").value'), '0')
      await click('#alarmEditor .primary')
      assert(await js('!q("#alarm").classList.contains("timed")'))
      await js('q("#alarmSeconds").value=301')
      assert(await js('!q("#alarmForm").checkValidity()'))
      await js('q("#alarmSeconds").value=83')
      await js('window.confirm=()=>false;void 0')
      await click('.alarmLimit')
      assert.equal(await js('q("#alarmVolume").max'), '50')
      await js('window.confirm=()=>true;void 0')
      await click('.alarmLimit')
      assert.equal(await js('q("#alarmVolume").max'), '100')
      await js('q("#alarmVolume").value=75;q("#alarmVolume").oninput()')
      await click('.pickAlarm')
      await until('q(".pickAlarm span").textContent==="星明かり.wav"')
      await click('.previewAlarm')
      await until('media[0]?.currentTime>0')
      assert(await js('levels.some(([v,t])=>v===0.75 && t===0.5)'))
      await click('.previewAlarm')
      assert(await js('media[0].paused'))
      await click('[data-mode="delay"]')
      assert.equal(await js('q(".alarmChoices [aria-pressed=true]").value'), '17')
      await click('.alarmEditPreset')
      await js('q("#alarmRange").value=720;q("#alarmRange").oninput()')
      assert.equal(await js('q("#alarmDelay").value'), '720')
      await js('q("dialog").dispatchEvent(new Event("cancel",{cancelable:true}))')
      assert(await js('!q("#alarmEditor") && q(".alarmChoices button").value==="17"'))
      await js('q(".alarmChoices button").dispatchEvent(new MouseEvent("dblclick"))')
      await js('q("#alarmDelay").value=721')
      assert(await js('!q("#alarmEditor").checkValidity()'))
      await js('q("#alarmDelay").value=1;q("#alarmDelay").oninput()')
      assert.equal(await js('q("#alarmRange").value'), '1')
      await click('#alarmEditor .primary')
      await js('window.mimiSaveForExit()')
      const beforeSet = JSON.parse(fs.readFileSync(settings)).prefs.alarm
      assert.deepEqual(beforeSet.times, ['06:19', '00:00', '08:11', '08:30', '09:00'])
      assert.deepEqual(beforeSet.delays, [1, 60, 30, 120, 180])
      assert.equal(beforeSet.seconds, undefined)
      await click('#alarmForm .primary')
      await js('window.mimiSaveForExit()')
      const prefs = JSON.parse(fs.readFileSync(settings)).prefs
      assert.equal(prefs.alarmPath, file)
      assert.equal(prefs.alarm.volume, 50)
      assert.equal(prefs.alarm.deadline, undefined)
      assert.equal(prefs.alarm.seconds, 83)
      await click('#alarm')
      // Saving a preset by itself must leave the already armed one-minute alarm untouched.
      await click('.alarmChoices button:last-child')
      await click('.alarmEditPreset')
      await js('q("#alarmDelay").value=240;q("#alarmDelay").oninput()')
      await click('#alarmEditor .primary')
      await click('dialog .x')
      await click('#mini')
      await until('!!q(".miniAlarm") && q(".miniAlarm").offsetWidth>0')
      await wake(61000)
      await until('!!q("dialog.alarmRing[open]") && media[1]?.currentTime>0')
      assert(await js('!document.body.classList.contains("compact")'))
      assert.equal(await js('levels.filter(([v,t])=>v===0.75 && t===83).length'), 1)
      await click('.snooze')
      assert(await js('media[1].paused && !q(".alarmRing") && q("#alarm").classList.contains("timed")'))
      fs.renameSync(file, file + '.unavailable')
      await wake(299000)
      assert(await js('!q(".alarmRing")'))
      await wake(2000)
      await until('q(".alarmRing .alarmMessage")?.textContent.includes("内蔵音") && alarms.length===1')
      assert.equal(await js('levels.filter(([v,t])=>v===0.75 && t===83).length'), 2)
      await click('.stopAlarm')
      assert(await js('!q(".alarmRing") && !q("#alarm").classList.contains("timed")'))
      await click('#alarm')
      await click('#alarmForm .primary')
      await js('window.mimiSaveForExit()')
      await new Promise((resolve) => {
        wc.once('did-finish-load', resolve)
        wc.reload()
      })
      await init()
      assert(await js('!q("#alarm").classList.contains("timed")'))
      await click('#alarm')
      assert.equal(await js('q(".pickAlarm span").textContent'), '星明かり.wav')
      assert.equal(await js('q("#alarmVolume").max'), '50')
      assert.equal(await js('q(".alarmChoices [aria-pressed=true]").value'), '240')
      assert.equal(await js('q("#alarmSeconds").value'), '83')
      await click('#alarmFade')
      assert(await js('q("#alarmSeconds").disabled'))
      await click('.resetAlarm')
      await click('[data-mode="time"]')
      assert.equal(await js('q(".alarmChoices [aria-pressed=true]").value'), '00:00')
      await click('.alarmChoices button')
      await click('#alarmForm .primary')
      await click('#settings')
      await wake(86400000)
      await until('!!q("dialog.alarmRing[open]") && alarms.length===1')
      assert(await js('!levels.some(([v])=>v===0.5)'))
      await until('buses.at(-1)?.gain.value===0.5')
      await click('.stopAlarm')
      assert(await js('q("dialog.preferences").open'))
      await click('dialog .x')
      await click('#alarm')
      await click('#alarmForm .primary')
      wc.send('mimi-command', 'alarm-stop')
      await until('!q("#alarm").classList.contains("timed")')
      console.log(
        'PASS 5+5 alarm presets, fade, local source, snooze, fallback, preview, volume cap, restore, wake & mini',
      )
      app.exit(0)
    } catch (e) {
      console.error(e)
      console.log(await js('document.querySelector("dialog[open]")?.innerText'))
      app.exit(1)
    }
  }),
)
require('../desktop/main.cjs')
