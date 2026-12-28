const { contextBridge, ipcRenderer, webUtils } = require('electron')
const call = (name, ...args) => ipcRenderer.invoke('mimi-' + name, ...args)
contextBridge.exposeInMainWorld('mimi', {
  windowsIntegration: process.platform === "win32" ? action => call("windowsIntegration",action) : undefined,
  onFiles: fn => {ipcRenderer.on("mimi-external",(_,items,failed)=>fn(items,failed));return call("filesReady")},
  language: process.argv.find((x) => x.startsWith('--mimi-language='))?.split('=')[1],
  repair: (action, data) => call('repair', action, data),
  alarmState: (time, ringing) => call('alarmState', time, ringing),
  queueSource: (action, value) => call('queueSource', action, value),
  pair: () => call('pair'),
  about: (action,arg) => call("about",action,arg),
  unpair: () => call('unpair'),
  command: (m) => call('command', m),
  onRemote: (fn) => {
    ipcRenderer.on('mimi-remote', (_, m) => fn(m))
  },
  drop: (files) => call('drop', files.map((file) => webUtils.getPathForFile(file)).filter(Boolean)),
  pick: (single) => call('pick', !!single),
  catalog: () => call('catalog'),
  edit: (action) => call('edit', action),
  start: (legacy) => call('start', legacy),
  persist: (data) => call('persist', data),
  chooseImage: () => call('chooseImage'),
  picture: () => call('picture'),
  setPicture: (bytes) => call('setPicture', bytes),
  storage: () => call('storage'),
  openData: () => call('openData'),
  theme: (value) => call('theme', value),
  close: () => call('close'),
  onCommand: (callback) => {
    ipcRenderer.on('mimi-command', (_, action) => callback(action))
  },

  open: (id) => call('open', id),
  save: (item) => call('save', item),
  remove: (id) => call('remove', id),
  mini: (rows, width) => call('mini', rows, width),
  layout: (n, mode, saved, measured) => call('layout', n, mode, saved, measured),
  sleepDeadline: (deadline) => call('sleepDeadline', deadline),
  widthState: () => call('widthState'),
})
