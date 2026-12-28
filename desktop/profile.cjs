const { tr } = require('./i18n.cjs')
const fs = require('node:fs/promises')
const path = require('node:path')
const { Library, atomicJSON } = require('./files.cjs')
const { preparePortableData } = require('./portable.cjs')

async function read(file) {
  try {
    const payload = JSON.parse(await fs.readFile(file, 'utf8'))
    if (payload.version !== 1) throw Error('Unrecognized data version')
    return payload
  } catch (err) {
    if (err.code === 'ENOENT') return null
    throw err
  }
}
class Profile {
  constructor(root, portableRoot = null) {
    // Pairing keys and the legacy database always belong to the current OS user.
    this.root = root
    this.portable = !!portableRoot
    this.dir = path.join(portableRoot || root, 'Data')
    this.options = path.join(this.dir, 'settings.v1.json')
    this.resume = path.join(this.dir, 'session.v1.json')
    this.library = new Library(this.dir)
    this.pending = Promise.resolve()
  }
  async init() {
    if (this.portable) await preparePortableData(this.dir)
    else await this.initStandard()
    await this.library.init()
  }
  async initStandard() {
    await fs.mkdir(this.dir, { recursive: true })
    // 0.2 has a separate library and stores EQ in Chromium. Keep the originals untouched.
    try {
      await fs.access(this.options)
    } catch (err) {
      if (err.code !== 'ENOENT') throw err
      try {
        await fs.copyFile(
          path.join(this.root, 'playlists.v1.json'),
          this.library.file,
          fs.constants.COPYFILE_EXCL,
        )
      } catch (e) {
        if (!['EEXIST', 'ENOENT'].includes(e.code)) throw e
      }
    }
  }
  async picture() {
    await this.pending
    try {
      return new Uint8Array(await fs.readFile(path.join(this.dir, 'background.webp')))
    } catch (e) {
      if (e.code === 'ENOENT') return null
      throw e
    }
  }
  setPicture(bytes) {
    const file = path.join(this.dir, 'background.webp')
    const write = this.pending.then(async () => {
      if (bytes === null) return fs.rm(file, { force: true })
      if (
        !(bytes instanceof Uint8Array) ||
        bytes.byteLength > 40 * 1024 * 1024 ||
        Buffer.from(bytes.subarray(8, 12)).toString() !== 'WEBP'
      )
        throw Error('Invalid image')
      await fs.writeFile(file + '.tmp', bytes)
      await fs.rename(file + '.tmp', file)
    })
    this.pending = write.catch(() => {})
    return write
  }
  async start(legacy) {
    await this.pending
    let settings = await read(this.options)
    if (!settings) {
      settings = { version: 1, prefs: {}, eq: this.portable ? {} : legacy }
      await atomicJSON(this.options, settings)
    }
    this.lastSettings = JSON.stringify(settings)
    let session = null,
      warning = ''
    if (settings.prefs.restore !== false) {
      try {
        const raw = await read(this.resume)
        if (raw) session = await this.library.hydrate(raw)
      } catch {
        // Keep a recoverable copy if an interrupted update left malformed state.
        await fs.copyFile(this.resume, this.resume + '.invalid-' + Date.now())
        warning = tr('前回の状態を読み込めませんでした。元の内容をDataに退避しました。')
      }
    }
    return { prefs: settings.prefs, eq: settings.eq, session, dir: this.dir, warning }
  }
  // A repair takes a coherent backup while excluding library and autosave writes.
  repair(task) {
    const write = Promise.all([this.pending, this.library.pending]).then(task)
    this.pending = this.library.pending = write.catch(() => {})
    return write
  }
  async backupRepair() {
    const base = path.join(this.dir, 'Backups')
    await fs.mkdir(base, { recursive: true })
    if (!(await fs.lstat(base)).isDirectory()) throw Error('Invalid backup directory')
    const date = new Date().toISOString().replace(/[:.]/g, '-')
    const dest = await fs.mkdtemp(path.join(base, 'repair-' + date + '-'))
    for (const file of [this.library.file, this.options, this.resume]) {
      let stat
      try {
        stat = await fs.lstat(file)
      } catch (e) {
        if (e.code === 'ENOENT') continue
        throw e
      }
      if (!stat.isFile()) throw Error('Invalid data file')
      await fs.copyFile(file, path.join(dest, path.basename(file)), fs.constants.COPYFILE_EXCL)
    }
    return dest
  }
  persist({ prefs, eq, session }) {
    const run = async () => {
      const settings = { version: 1, prefs, eq }
      const key = JSON.stringify(settings)
      if (key !== this.lastSettings) {
        await atomicJSON(this.options, settings)
        this.lastSettings = key
      }
      if (!prefs.restore) {
        if (this.lastSession !== null) await fs.rm(this.resume, { force: true })
        this.lastSession = null
      } else if (session) {
        const state = { version: 1, ...session, q: this.library.encode(session.q) }
        const text = JSON.stringify(state)
        if (text !== this.lastSession) {
          await atomicJSON(this.resume, state)
          this.lastSession = text
        }
      }
    }
    const write = this.pending.then(run)
    this.pending = write.catch(() => {})
    return write
  }
}
module.exports = { Profile }
