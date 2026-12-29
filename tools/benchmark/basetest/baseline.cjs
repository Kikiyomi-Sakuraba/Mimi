// Load the stock Mimi application using a fresh empty three-pane session.
// As in Mimi's test/native.cjs, only substitute the native file dialog.
const {app, dialog, BaseWindow} = require('electron')
const fs = require('node:fs')
const path = require('node:path')
const sleep = ms => new Promise(r => setTimeout(r,ms))
const tmp = fs.mkdtempSync(path.join(__dirname,'tmp','trial-'))
app.setPath('userData',tmp)
fs.mkdirSync(path.join(tmp,'Data'))
fs.writeFileSync(path.join(tmp,'Data','session.v1.json'),JSON.stringify({
  version:1, q:[], visible:3, mix:[1,2,3].map(()=>({length:0,vol:35}))
}))
let file = 0
dialog.showOpenDialog = async () => ({filePaths:[path.join(__dirname, ++file+'.flac')]})
dialog.showErrorBox = (name,err) => {console.error(name,err); app.exit(1)}
app.on('web-contents-created', (_,wc) => {
  const js = s => wc.executeJavaScript(s,true)
  const waitFor = async s => {
    for (let i=0; i<300; i++) {
      if (await js(s)) return
      await sleep(100)
    }
    console.error(await js("document.body.innerText.slice(0,500)"))
    throw Error('Timeout '+s)
  }
  const states = '[...document.querySelectorAll("article .wave")].map(w=>+w.getAttribute("aria-valuenow"))'
  wc.once('did-finish-load', async () => {
    try {
      await waitFor('!document.querySelector("header").inert && document.querySelectorAll("article").length===3 && document.querySelectorAll(".row").length===0')
      const w = BaseWindow.getAllWindows()[0]
      w.setContentSize(1236,720)
      await waitFor('innerWidth===1236 && innerHeight===720 && document.visibilityState==="visible"')
      console.log('Electron',process.versions.electron,'PID',process.pid,w.getContentSize())
      await sleep(3000)
      console.log('SAMPLE idle')
      await sleep(10500)
      await js('document.querySelectorAll("article .plus").forEach(b=>b.click())')
      await waitFor('[...document.querySelectorAll("article .title small")].every(n=>n.textContent.includes("kHz")) && [...document.querySelectorAll(".waveNote")].every(n=>n.textContent==="")')
      console.log('Tracks',await js('[...document.querySelectorAll("article .title")].map(t=>t.innerText)'))
      await js('document.querySelector("#all").click()')
      await waitFor(states+'.every(n=>n>=3)')
      const start=await js(states)
      console.log('SAMPLE playback')
      await sleep(10500)
      const end=await js(states)
      console.log('Positions',start,end)
      if(start.length!==3 || !end.every((s,i)=>s-start[i]>=8 && s-start[i]<=12)) throw Error("Unexpected playback rate")
      app.exit(0)
    } catch(e) {console.error(e); app.exit(1)}
  })
})
require(path.resolve(process.env.MIMI_ROOT || '../baseline','desktop/main.cjs'))
