const { randomBytes, createHmac, timingSafeEqual } = require('node:crypto')
const { WebSocketServer } = require('../dist/ws.cjs')
const { page } = require('./entry.cjs')
const fs = require('node:fs')
const path = require('node:path')
const random = () => randomBytes(18).toString('hex')
const mac = (key, text) => createHmac('sha256', key).update(text).digest('hex')
function companion(notify, root, storage) {
  // Deliberately outside the portable Data folder. On Windows safeStorage uses DPAPI.
  const file = path.join(root, 'firefox-pair.v1')
  const protect = process.platform === 'win32'
  let session
  function save(port, key) {
    const raw = JSON.stringify({ port, key })
    fs.writeFileSync(file + '.tmp', protect ? storage.encryptString(raw) : raw, { mode: 0o600 })
    fs.renameSync(file + '.tmp', file)
  }
  function resume() {
    if (session) return
    try {
      const bytes = fs.readFileSync(file)
      const { port, key } = JSON.parse(protect ? storage.decryptString(bytes) : bytes.toString())
      if (Number.isInteger(port) && port >= 1024 && port <= 65535 && /^[0-9a-f]{64}$/.test(key))
        return listen(port, key)
      throw Error('Invalid pairing')
    } catch (e) {
      if (e.code !== 'ENOENT') notify({ state: 'conflict' })
    }
  }
  function close() {
    const s = session
    if (!s) return
    session = null
    clearTimeout(s.timer)
    for (const client of s.server.clients) client.close()
    s.server.close()
    notify({ state: 'offline' })
  }
  function forget() {
    try {
      fs.rmSync(file, { force: true })
    } catch {
      return false
    }
    if (session?.client?.readyState === 1) session.client.send(JSON.stringify({ op: 'forget' }))
    if (session) close()
    else notify({ state: 'offline' })
    return true
  }
  function pair() {
    if (!session) listen(0, random())
  }
  function listen(port, key) {
    const server = new WebSocketServer({
      host: '127.0.0.1',
      port,
      maxPayload: 65536,
      perMessageDeflate: false,
      verifyClient: ({ req, origin }) =>
        session?.server === server &&
        !session.client &&
        server.clients.size < 6 &&
        /^(?:moz-extension:\/\/[a-f0-9-]+|chrome-extension:\/\/[a-p]{32})$/i.test(origin) &&
        req.headers.host === '127.0.0.1:' + server.address().port &&
        req.url === '/mimi',
    })
    const s = (session = { server, key, paired: !!port })
    if (!port) s.timer = setTimeout(close, 180000)
    server.on('error', () => {
      if (session === s) {
        close()
        notify({ state: 'conflict' })
      }
    })
    server.on('listening', () => {
      if (session !== s) return
      notify(
        port ? { state: 'reconnecting' } : { state: 'waiting', code: server.address().port + '-' + key },
      )
    })
    server.on('connection', (client, req) => {
      client.mimiBrowser = req.headers.origin.startsWith('chrome-') ? 'Chrome' : 'Firefox'
      if (session !== s || s.client) return client.terminate()
      const timeout = setTimeout(() => client.terminate(), 5000)
      let challenge
      client.on('close', () => {
        clearTimeout(timeout)
        if (session !== s || s.client !== client) return
        s.client = null
        if (s.paired) notify({ state: 'reconnecting' })
        else close()
      })
      client.on('error', () => client.terminate())
      client.on('message', (data) => {
        if (session !== s) return client.terminate()
        try {
          const m = JSON.parse(data.toString())
          if (client !== s.client) {
            if (s.client) return client.terminate()
            if (!challenge && typeof m.hello === 'string' && /^[a-f0-9]{36}$/.test(m.hello)) {
              const nonce = random()
              challenge = m.hello + ':' + nonce
              client.send(JSON.stringify({ nonce, proof: mac(s.key, 'server:' + challenge) }))
              return
            }
            if (
              !challenge ||
              typeof m.proof !== 'string' ||
              !/^[a-f0-9]{64}$/.test(m.proof) ||
              !timingSafeEqual(Buffer.from(m.proof), Buffer.from(mac(s.key, 'client:' + challenge)))
            )
              return client.terminate()
            clearTimeout(timeout)
            clearTimeout(s.timer)
            s.client = client
            if (!s.paired) {
              const secret = mac(s.key, 'pair:' + challenge)
              try {
                save(server.address().port, secret)
                s.paired = true
                s.key = secret
              } catch {}
            }
            client.send(JSON.stringify({ op: 'ready', remember: s.paired }))
            notify({ state: 'ready', browser: client.mimiBrowser, temporary: !s.paired })
            return
          }
          if (m.op === 'forget') return forget()
          if (m.state === 'thumbnail') {
            if (
              Number.isInteger(m.pane) &&
              m.pane >= 0 &&
              m.pane <= 2 &&
              typeof m.id === 'string' &&
              typeof m.image === 'string' &&
              /^data:image\/jpeg;base64,\/9j\/[a-zA-Z0-9+/]+=*$/.test(m.image)
            )
              notify({ id: m.id, pane: m.pane, state: 'thumbnail', image: m.image })
            return
          }
          if (
            session === s &&
            Number.isInteger(m.pane) &&
            m.pane >= 0 &&
            m.pane <= 2 &&
            typeof m.id === 'string' &&
            [
              'playing',
              'buffer',
              'paused',
              'ended',
              'wait',
              'error',
              'lost',
              'closed',
              'loading',
              'blocked',
              'invalid',
              'openFailed',
            ].includes(m.state)
          )
            notify({
              id: m.id,
              pane: m.pane,
              state: m.state,
              title: typeof m.title === 'string' ? m.title.slice(0, 200) : '',
              confirm: typeof m.confirm === 'string' ? m.confirm.slice(0, 60) : '',
              notice: typeof m.notice === 'string' ? m.notice.slice(0, 150) : '',
              current: Number.isFinite(m.current) ? m.current : 0,
              duration: Number.isFinite(m.duration) ? m.duration : 0,
            })
        } catch {}
      })
    })
  }
  function send(m) {
    if (!session?.client || session.client.readyState !== 1) return false
    if (
      !Number.isInteger(m.pane) ||
      m.pane < 0 ||
      m.pane > 2 ||
      typeof m.id !== 'string' ||
      !['open', 'play', 'pause', 'seek', 'volume', 'confirm', 'configure', 'close', 'focus'].includes(
        m.op,
      )
    )
      return false
    if (m.op === 'open' && (!m.web || page(m.web)?.web !== m.web)) return false
    session.client.send(JSON.stringify(m))
    return true
  }
  return { pair, resume, forget, close, send }
}
module.exports = { companion }
