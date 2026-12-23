const { contextBridge, ipcRenderer, webUtils } = require('electron')
const call = (name, ...args) => ipcRenderer.invoke('mimi-' + name, ...args)
contextBridge.exposeInMainWorld('mimi', {
  language: process.argv.find((x) => x.startsWith('--mimi-language='))?.split('=')[1],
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
  widthState: () => call('widthState'),
})
