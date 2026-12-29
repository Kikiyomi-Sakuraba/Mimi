// Exercise the production socket worker with unchanged browser backgrounds.
// The simulated tabs never navigate and the browser key store lives in memory.
const fs = require('node:fs'),
  os = require('node:os'),
  vm = require('node:vm'),
  assert = require('node:assert/strict')
const { spawn, execFileSync } = require('node:child_process'),
  { createInterface } = require('node:readline')
const { once } = require('node:events'),
  { webcrypto } = require('node:crypto')
const { join, resolve } = require('node:path')
if (!process.argv[2]) throw Error('Usage: node tools/companion/check.cjs /path/to/Mimi-1.0.0')
const baseline = resolve(process.argv[2])
const WS = require(require.resolve('ws', { paths: [baseline] }))
const root = resolve(__dirname, '../..')
const dir = fs.mkdtempSync(join(os.tmpdir(), 'mimi-companion-test-'))
const path = join(dir, 'Mimi-Native', 'Companion', 'firefox-pair.v1')
let probe

function build() {
  // Build a separate binary using the current lockfile and Cargo cache.
  // This keeps test-only commands out of the player and its binary.
  fs.mkdirSync(join(dir, 'src'))
  fs.copyFileSync(join(__dirname, 'probe.rs'), join(dir, 'src', 'main.rs'))
  for (const name of ['companion.rs', 'companion'])
    fs.cpSync(join(root, 'src', name), join(dir, 'src', name), { recursive: true })
  fs.copyFileSync(join(root, 'Cargo.lock'), join(dir, 'Cargo.lock'))
  const manifest = fs.readFileSync(join(root, 'Cargo.toml'), 'utf8')
  fs.writeFileSync(
    join(dir, 'Cargo.toml'),
    manifest + '\n[[bin]]\nname="mimi-companion-probe"\npath="src/main.rs"\n',
  )
  const log = execFileSync(
    'cargo',
    [
      'build',
      '--release',
      '--offline',
      '--locked',
      '--message-format=json',
      '--bin',
      'mimi-companion-probe',
      '--manifest-path',
      join(dir, 'Cargo.toml'),
    ],
    {
      cwd: root,
      encoding: 'utf8',
      maxBuffer: 32 * 1024 * 1024,
      env: {
        ...process.env,
        CARGO_TARGET_DIR: process.env.CARGO_TARGET_DIR || join(root, 'target'),
      },
    },
  )
  return log
    .trim()
    .split('\n')
    .map((s) => JSON.parse(s))
    .find((m) => m.target?.name === 'mimi-companion-probe' && m.executable).executable
}

const nap = (ms) => new Promise((r) => setTimeout(r, ms))
async function until(check, name) {
  for (let i = 0; i < 600; i++) {
    const result = check()
    if (result) return result
    await nap(10)
  }
  throw Error('timeout ' + name)
}
let app,
  queue = []
function launch(temp = false) {
  queue = []
  app = spawn(probe, [], {
    env: {
      ...process.env,
      XDG_CONFIG_HOME: dir,
      LOCALAPPDATA: dir,
      MIMI_COMPANION_TEST_PROFILE: dir,
      PAIR_TEMP: temp ? '1' : undefined,
    },
    stdio: ['pipe', 'pipe', 'inherit'],
  })
  createInterface({ input: app.stdout }).on('line', (line) => queue.push(line))
}
function cmd(v) {
  app.stdin.write((typeof v == 'string' ? v : JSON.stringify(v)) + '\n')
}
async function expect(prefix) {
  return until(() => {
    let i = queue.findIndex((s) => s.startsWith(prefix))
    if (i >= 0) return queue.splice(i, 1)[0]
  }, prefix)
}
async function end() {
  const done = once(app, 'exit')
  cmd('exit')
  const [code] = await done
  assert.equal(code, 0)
  app = null
}
let lastSocket,
  pingCount = 0,
  tab,
  nextId = 0,
  removed = 0,
  requests = [],
  pair,
  listener,
  heartbeat
function extension(kind) {
  requests = []
  pingCount = 0
  let current = 0,
    playing = false
  const origin =
    kind === 'chrome'
      ? 'chrome-extension://abcdefghijklmnopabcdefghijklmnop'
      : 'moz-extension://abcdef12-1234-4abc-8def-111122223333'
  const api = {
    storage: {
      local: {
        get: async () => ({ pair }),
        set: async (o) => {
          pair = o.pair
        },
        remove: async () => {
          pair = undefined
        },
      },
      onChanged: { addListener() {} },
    },
    tabs: {
      onRemoved: { addListener() {} },
      create: async ({ url }) =>
        (tab = { id: ++nextId, url, status: 'complete', windowId: 1, autoDiscardable: true }),
      update: async (_, obj) => Object.assign(tab, obj),
      get: async () => tab,
      remove: async () => {
        removed++
        tab = null
      },
      executeScript: async () => [],
      sendMessage: async (_, m) => {
        requests.push(m)
        if (m.action) playing = m.action === 'play'
        if (m.time != null) current = m.time
        return { state: playing ? 'playing' : 'paused', current, duration: 150, title: 'dummy' }
      },
    },
    runtime: { getURL: (p) => origin + '/' + p, onMessage: { addListener: (f) => (listener = f) } },
    alarms: { onAlarm: { addListener() {} }, create: async () => {}, clear: async () => {} },
    scripting: { executeScript: async () => [] },
    windows: { update: async () => {} },
  }
  class Socket extends WS {
    constructor(uri) {
      if (!/^ws:\/\/127\.0\.0\.1:\d+\/mimi$/.test(uri)) throw Error('nonlocal socket')
      super(uri, { origin })
      lastSocket = this
      this.on('error', () => {})
      this.on('ping', () => pingCount++)
    }
  }
  const context = {
    browser: api,
    chrome: api,
    URL,
    URLSearchParams,
    TextEncoder,
    crypto: webcrypto,
    WebSocket: Socket,
    setTimeout: (f, ms) => setTimeout(f, ms).unref(),
    clearTimeout,
    clearInterval,
    setInterval: (f, ms) => {
      if (ms === 20000) heartbeat = f
      return setInterval(f, ms).unref()
    },
  }
  vm.runInNewContext(fs.readFileSync(join(baseline, kind, 'background.js'), 'utf8'), context, {
    filename: kind + '/background.js',
  })
  return (m) =>
    new Promise((r) => {
      const ret = listener(m, { url: origin + '/popup.html' }, r)
      if (ret !== true) r(ret)
    })
}
async function scenario(kind) {
  const popup = extension(kind)
  launch()
  const code = (await expect('waiting ')).slice(8)
  assert(/^\d{4,5}-[0-9a-f]{36}$/.test(code))
  const first = await popup({ code })
  assert.equal(first, '接続済み')
  await expect('ready ' + (kind === 'chrome' ? 'Chrome' : 'Firefox') + ' false')
  assert(pair && pair.key.length === 64 && pair.key !== code.split('-')[1])
  const saved = fs.readFileSync(path)
  assert(!saved.toString().includes(code.split('-')[1]))
  if (process.platform !== 'win32') assert.equal(fs.statSync(path).mode & 0o777, 0o600)
  if (kind === 'chrome') {
    heartbeat()
    if (process.argv.includes('--wait-ping')) {
      const untilPing = Date.now() + 24000
      while (!pingCount && Date.now() < untilPing) await nap(100)
      assert(pingCount)
      assert.equal(await popup({}), '接続済み')
    }
  } else {
    lastSocket.send('{}')
  }
  const command = (op, args = {}) => cmd({ op, pane: 1, id: 'demo', ...args })
  const config = {
    thumbnail: false,
    mono: false,
    flip: false,
    pan: 0,
    clip: { start: 20, end: 120, tail: 0 },
  }
  command('open', {
    web: 'https://www.youtube.com/watch?v=abcdefghijk',
    volume: 0.35,
    separate: false,
    config,
  })
  await expect('media demo 1 playing 0 150 dummy')
  assert(tab.url.endsWith('&t=20'))
  command('pause')
  await expect('media demo 1 paused')
  command('seek', { time: 48.25 })
  await expect('media demo 1 paused 48.25')
  command('volume', { volume: 0.2 })
  command('configure', { config: { ...config, mono: true } })
  command('play')
  await expect('media demo 1 playing 48.25')
  assert(requests.some((m) => m.volume === 0.2) && requests.some((m) => m.config.mono === true))
  let count = removed
  command('close')
  await expect('media demo 1 closed')
  assert.equal(removed, count + 1)
  const before = lastSocket
  before.close()
  await expect('reconnecting')
  await expect('ready ')
  assert(lastSocket !== before && fs.readFileSync(path).equals(saved))
  assert(!tab)
  await end()
  launch()
  await expect('reconnecting')
  await expect('ready ')
  assert(fs.readFileSync(path).equals(saved) && !tab)
  if (kind === 'firefox') {
    cmd('forget')
  } else {
    await popup({ disconnect: true })
  }
  await expect('offline')
  await until(() => !pair && !fs.existsSync(path), 'both sides revoked')
  await end()
  console.log(
    kind +
      ' unmodified background.js: pair, heartbeat, media controls, close, reconnect, restart, revoke OK',
  )
}
async function temp() {
  launch(true)
  const popup = extension('firefox')
  const code = (await expect('waiting ')).slice(8)
  await popup({ code })
  await expect('ready Firefox true')
  assert(!pair && !fs.existsSync(path))
  lastSocket.close()
  await expect('offline')
  await end()
  console.log('temporary connection: no key on either side. Disconnect to offline OK')
}
;(async () => {
  probe = build()
  await scenario('firefox')
  await scenario('chrome')
  await temp()
})()
  .catch(async (e) => {
    console.error(e.message)
    if (app && app.exitCode == null) {
      const done = once(app, 'exit')
      app.stdin.end()
      await done
    }
    process.exitCode = 1
  })
  .finally(() => {
    fs.rmSync(dir, { force: true, recursive: true })
  })
