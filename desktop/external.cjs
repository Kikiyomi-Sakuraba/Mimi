const path = require('node:path')
const { extensions, videoFile } = require('./media.cjs')
function paths(argv, cwd, dev) {
  return argv
    .slice(dev ? 2 : 1)
    .filter((x) => x && !x.startsWith('-') && !/^[a-z][a-z0-9+.-]+:/i.test(x))
    .map((x) => path.resolve(cwd, x))
}
function inbox(app) {
  const pending = paths(process.argv, process.cwd(), !!process.defaultApp)
  let deliver,
    timer,
    active = false
  function schedule() {
    clearTimeout(timer)
    if (deliver && pending.length)
      timer = setTimeout(async () => {
        if (active) return
        active = true
        try {
          await deliver(pending.splice(0))
        } finally {
          active = false
          schedule()
        }
      }, 420)
  }
  app.on('second-instance', (_, argv, cwd) => {
    pending.push(...paths(argv, cwd, process.defaultApp))
    schedule()
  })
  return (fn) => {
    deliver = fn
    schedule()
  }
}
async function windows(action) {
  const { app, shell } = require('electron')
  if (
    process.platform !== 'win32' ||
    !app.isPackaged ||
    path.basename(process.execPath).toLowerCase() !== 'mimi.exe'
  )
    throw Error('Windows only')
  if (action === 'defaults') return shell.openExternal('ms-settings:defaultapps')
  if (!['register', 'remove'].includes(action)) throw Error('Invalid action')
  const run = require('node:util').promisify(require('node:child_process').execFile)
  const types = extensions.filter((x) => !videoFile('x.' + x)).map((x) => "'." + x + "'")
  const script = `
 $ErrorActionPreference='Stop'
 $root=[Microsoft.Win32.Registry]::CurrentUser
 $base='Software\\Classes\\'
 $exe=$env:MIMI_PLAYER_EXE
 $id='Mimi.AsmrPlayer.Audio'
 $app='Applications\\Mimi.exe'
 $keys=@($app,$id)
 $types=@(${types.join(',')})
 $cmd='"'+$exe+'" -- "%1"'
 foreach($name in $keys){
  $key=$root.OpenSubKey($base+$name)
  if($key){
   $owner=$key.GetValue('MimiOwner')
   $key.Close()
   if(!$owner -and $name -eq $app){$keys=@($id);continue}
   if($owner -ne $exe){throw 'Registration belongs to another application'}
  }
 }
 if($env:MIMI_MODE -eq 'register'){
  foreach($name in $keys){
   $key=$root.CreateSubKey($base+$name)
   $key.SetValue('MimiOwner',$exe)
   $key.CreateSubKey('Application').SetValue('ApplicationName','Mimi')
   $key.SetValue('FriendlyAppName','Mimi')
   $key.SetValue('','Mimi')
   $key.CreateSubKey('DefaultIcon').SetValue('','"'+$exe+'",0')
   $key.CreateSubKey('shell\\open\\command').SetValue('',$cmd)
   $key.Close()
  }
  if($keys -contains $app){$supported=$root.CreateSubKey($base+$app+'\\SupportedTypes')}
  foreach($ext in $types){
   if($supported){$supported.SetValue($ext,'')}
   $root.CreateSubKey($base+$ext+'\\OpenWithProgids').SetValue($id,'')
  }
 }else{
  foreach($ext in $types){
   $key=$root.OpenSubKey($base+$ext+'\\OpenWithProgids',$true)
   if($key){$key.DeleteValue($id,$false);$key.Close()}
  }
  foreach($name in $keys){$root.DeleteSubKeyTree($base+$name,$false)}
 }
 `
  await run(
    path.join(process.env.SystemRoot, 'System32', 'WindowsPowerShell', 'v1.0', 'powershell.exe'),
    ['-NoProfile', '-NonInteractive', '-Command', script],
    { windowsHide: true, env: { ...process.env, MIMI_PLAYER_EXE: process.execPath, MIMI_MODE: action } },
  )
}
module.exports = { inbox, windows, paths }
