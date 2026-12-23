import test from 'node:test'
import assert from 'node:assert/strict'
import vm from 'node:vm'
import { readFileSync, mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { companion } from '../desktop/companion.cjs'
import WS from '../dist/ws.cjs'
test('MV3 worker pairs with desktop and routes Bilibili to the player', { timeout: 10000 }, async (t) => {
  const origin = 'chrome-extension://' + 'a'.repeat(32)
  let listener, injected, tab, received
  const event = { addListener() {} }
  const chrome = {
    runtime: { getURL: (p) => origin + '/' + p, onMessage: { addListener: (f) => (listener = f) } },
    storage: {
      local: { get: async () => ({}), set: async () => {}, remove: async () => {} },
      onChanged: event,
    },
    alarms: { onAlarm: event, clear() {} },
    scripting: {
      executeScript: async (opts) => {
        injected = opts.target.tabId
      },
    },
    tabs: {
      onRemoved: event,
      get: async () => tab && { ...tab, url: tab.url.replace('/video/', '/ja/video/') },
      create: async (opts) => (tab = { id: 12, url: opts.url, autoDiscardable: false }),
      remove: async () => {},
      sendMessage: async (id, m) => {
        received = m
        return { state: 'playing', duration: 125, current: 10 }
      },
    },
  }
  const messages = []
  const api = companion((m) => messages.push(m), mkdtempSync(join(tmpdir(), 'mimi-ch-')))
  const wait = async (state) => {
    for (let i = 0; i < 150; i++) {
      const m = messages.find((x) => x.state === state)
      if (m) return m
      await new Promise((r) => setTimeout(r, 20))
    }
    throw Error(state)
  }
  vm.runInNewContext(readFileSync('chrome/background.js', 'utf8'), {
    chrome,
    URL,
    crypto,
    TextEncoder,
    setTimeout,
    clearTimeout,
    setInterval: () => 1,
    clearInterval: () => {},
    WebSocket: class extends WS {
      constructor(url) {
        super(url, { origin })
      }
    },
  })
  api.pair()
  t.after(() => api.forget())
  const { code } = await wait('waiting')
  const result = await new Promise((reply) => listener({ code }, { url: origin + '/popup.html' }, reply))
  assert.equal(result, '接続済み')
  assert.equal((await wait('ready')).browser, 'Chrome')
  const web = 'https://www.bilibili.com/video/BV1xx411c7mD/?p=2'
  const m = { pane: 0, id: 'test', web }
  api.send({ ...m, op: 'open', config: { clip: { start: 10 } } })
  await wait('playing')
  assert.equal(injected, 12)
  assert.equal(tab.url, web + '&t=10')
  assert.equal(received.web, web)
  api.send({ ...m, op: 'close' })
  await wait('closed')
})
