import { readFile, writeFile, mkdir, copyFile } from 'node:fs/promises'
await mkdir('chrome', { recursive: true })
const read = (name) => readFile('firefox/' + name, 'utf8')
const write = (name, body) => writeFile('chrome/' + name, body)
const ff = JSON.parse(await read('manifest.json'))
await write(
  'manifest.json',
  JSON.stringify(
    {
      manifest_version: 3,
      name: ff.name,
      icons: ff.icons,
      version: ff.version,
      description: ff.description,
      default_locale: ff.default_locale,
      minimum_chrome_version: '120',
      background: { service_worker: 'background.js' },
      action: ff.browser_action,
      permissions: ['storage', 'scripting', 'alarms'],
      host_permissions: ff.permissions.filter((p) => p.startsWith('https:')),
      content_security_policy: {
        extension_pages: ff.content_security_policy.replace("default-src 'self'", "script-src 'self'"),
      },
    },
    null,
    2,
  ),
)
const adapter =
  '(function(){const browser={i18n:chrome.i18n,windows:chrome.windows,storage:chrome.storage,tabs:chrome.tabs,runtime:{getURL:path=>chrome.runtime.getURL(path),sendMessage:m=>chrome.runtime.sendMessage(m),onMessage:{addListener:fn=>chrome.runtime.onMessage.addListener((m,s,reply)=>{Promise.resolve(fn(m,s)).then(reply,()=>reply(null));return true})}}};\n'
for (const name of ['background.js', 'player.js', 'popup.js']) {
  let source = await read(name)
  if (name === 'background.js') {
    source = source.replace(
      "await tabs.executeScript(job.tab, { file: 'player.js', runAt: 'document_start' })",
      "await chrome.scripting.executeScript({target:{tabId:job.tab},files:['player.js'],injectImmediately:true})",
    )
    if (source.includes('tabs.executeScript')) throw Error('Chrome injection adapter missing')
    source += String.raw`
 // A connected MV3 worker requires activity even before the first video.
 setInterval(()=>{if(connection?.ready&&connection.socket.readyState===1)connection.socket.send('{}')},20000)
 chrome.alarms.onAlarm.addListener(async alarm=>{await loaded;if(alarm.name==='reconnect'&&saved&&!connection)connect(saved,true)})
 async function syncAlarm(){
 if(saved)await chrome.alarms.create('reconnect',{periodInMinutes:0.5})
 else await chrome.alarms.clear('reconnect')
 }
 loaded.then(syncAlarm)
 chrome.storage.onChanged.addListener((changes,area)=>{if(area==='local'&&changes.pair)syncAlarm()})
 `
  }
  await write(name, adapter + source + '\n})();\n')
}
for (const name of ['popup.html', 'popup.css']) await copyFile('firefox/' + name, 'chrome/' + name)

for (const file of Object.values(ff.icons)) await copyFile('firefox/' + file, 'chrome/' + file)
