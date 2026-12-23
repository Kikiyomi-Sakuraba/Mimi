import test from 'node:test'
import assert from 'node:assert/strict'
import vm from 'node:vm'
import { readFileSync } from 'node:fs'
const code = readFileSync(new URL('../firefox/background.js', import.meta.url), 'utf8')
test('Dedicated popups follow the pane and spare unrelated tabs', async () => {
  const created = [],
    removed = [],
    closed = [],
    reports = []
  let tab, win
  const tabs = {
    get: async () => tab,
    executeScript: async () => {},
    sendMessage: async () => ({ state: 'playing' }),
    remove: async (id) => closed.push(id),
  }
  const windows = {
    create: async (opt) => {
      created.push(opt)
      tab = { url: opt.url, id: created.length, windowId: created.length + 10, autoDiscardable: false }
      return (win = { ...opt, id: tab.windowId, tabs: [tab], state: 'normal', left: 50, top: 40 })
    },
    get: async () => win,
    remove: async (id) => removed.push(id),
  }
  const s = { socket: { readyState: 1, send: (m) => reports.push(JSON.parse(m).state) }, jobs: new Map() }
  const cmd = vm.runInNewContext(code.split('tabs.onRemoved.addListener')[0] + ';connection=s; command', {
    browser: { tabs, windows },
    s,
    URL,
    setInterval: () => 1,
    clearInterval: () => {},
  })
  const play = (id, pane = 0) =>
    cmd(s, {
      id,
      op: 'open',
      pane,
      separate: true,
      web: 'https://www.youtube.com/watch?v=abcdefghij' + id,
      config: {},
    })
  const stop = (id, pane = 0) => cmd(s, { id, op: 'close', pane })
  await play('1')
  assert.equal(created[0].type, 'popup')
  assert.equal(created[0].width, 500)
  win.width = 615
  await stop('1')
  await play('2')
  assert.equal(created[1].width, 615)
  await stop('2')
  await play('3', 1)
  assert.equal(created[2].width, 500)
  win.tabs.push({ id: 100 })
  await stop('3', 1)
  await play('4')
  tab.url = 'https://example.org/'
  await stop('4')
  assert.equal(reports.at(-1), 'lost')
  await play('5')
  tab.windowId = 300
  await stop('5')
  windows.create = async () => {
    throw Error('popup creation refused')
  }
  tabs.create = async (opts) => (tab = { id: 6, url: opts.url, windowId: 500, autoDiscardable: false })
  await play('6')
  assert.equal(reports.at(-1), 'playing')
  await stop('6')
  tabs.create = async () => {
    throw Error('cannot create tab')
  }
  await play('7')
  assert.equal(reports.at(-1), 'openFailed')
  assert.deepEqual(removed, [11, 12])
  assert.deepEqual(closed, [3, 5, 6])
})
