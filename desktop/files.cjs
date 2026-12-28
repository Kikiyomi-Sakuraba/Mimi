const fs = require('node:fs/promises')
const path = require('node:path')
const { createHash, randomUUID } = require('node:crypto')
const { revise, foldersFor } = require('./catalog.cjs')
const { mime } = require('./media.cjs')

function byteRange(header, size) {
  if (!header) return { start: 0, end: size - 1 }
  const match = /^bytes=(\d*)-(\d*)$/i.exec(header)
  if (!match || (!match[1] && !match[2])) return null
  const start = match[1] ? Number(match[1]) : Math.max(0, size - Number(match[2]))
  const end = match[1] && match[2] ? Math.min(size - 1, Number(match[2])) : size - 1
  if (!Number.isSafeInteger(start) || start >= size || start > end) return null
  return { start, end }
}

async function mediaResponse(req, file) {
  if (!file || !mime(file)) return new Response(null, { status: 404 })
  if (!['GET', 'HEAD'].includes(req.method)) return new Response(null, { status: 405 })
  let fd
  try {
    fd = await fs.open(file, 'r')
    const stat = await fd.stat()
    if (!stat.isFile() || !stat.size) throw Error('unavailable')
    const size = stat.size,
      range = req.headers.get('Range'),
      slice = byteRange(range, size)
    if (!slice) {
      await fd.close()
      return new Response(null, { status: 416, headers: { 'Content-Range': 'bytes */' + size } })
    }
    const { start, end } = slice
    const headers = {
      'Content-Type': mime(file),
      'Content-Length': String(end - start + 1),
      'Accept-Ranges': 'bytes',
      'Cache-Control': 'no-store',
      'X-Content-Type-Options': 'nosniff',
    }
    if (range) headers['Content-Range'] = 'bytes ' + start + '-' + end + '/' + size
    let offset = start,
      body = null
    if (req.method === 'HEAD') await fd.close()
    else {
      let closed = false
      const close = () => {
        if (!closed) {
          closed = true
          req.signal.removeEventListener('abort', close)
          return fd.close().catch(() => {})
        }
      }
      req.signal.addEventListener('abort', close, { once: true })
      body = new ReadableStream({
        async pull(controller) {
          if (closed || req.signal.aborted) {
            controller.close()
            return close()
          }
          try {
            const bytes = new Uint8Array(Math.min(128 * 1024, end - offset + 1))
            const { bytesRead } = await fd.read(bytes, 0, bytes.length, offset)
            if (!bytesRead) throw Error('truncated media')
            offset += bytesRead
            controller.enqueue(bytes.subarray(0, bytesRead))
            if (offset > end) {
              controller.close()
              await close()
            }
          } catch (err) {
            controller.error(err)
            await close()
          }
        },
        cancel: close,
      })
    }
    return new Response(body, { status: range ? 206 : 200, headers })
  } catch {
    if (fd) await fd.close().catch(() => {})
    return new Response(null, { status: 404 })
  }
}

// Only paths supplied by the native picker/drop bridge or an existing local list are registered.
// The renderer deals exclusively with opaque ids after import.
const { entry } = require('./entry.cjs')
const mediaID = (file) => createHash('sha256').update(path.normalize(file)).digest('hex')
function stamp(t) {
  if (Number.isSafeInteger(t?.size) && t.size > 0 && Number.isFinite(t.mtime))
    return { size: t.size, mtime: t.mtime }
}
class Library {
  constructor(dir) {
    this.file = path.join(dir, 'playlists.v1.json')
    this.folders = {}
    this.paths = new Map()
    this.metadata = new Map()
    this.artDirs = new Map()
    this.pending = Promise.resolve()
  }
  async init() {
    try {
      const j = JSON.parse(await fs.readFile(this.file, 'utf8'))
      if (j.version !== 1 || !Array.isArray(j.lists)) throw Error('Cannot read playlist file')
      this.lists = j.lists
      this.folders = j.folders || {}
    } catch (e) {
      if (e.code === 'ENOENT') this.lists = []
      else this.lists = null
    }
  }
  async register(name, restore = false, recorded) {
    if (typeof name !== 'string' || !path.isAbsolute(name) || !mime(name)) return
    const file = path.normalize(name)
    const id = mediaID(file)
    let meta
    try {
      const s = await fs.stat(file)
      if (!s.isFile() || !s.size) throw Error('invalid')
      meta = { size: s.size, mtime: s.mtimeMs }
      // An unplugged drive letter may have been assigned to an unrelated drive.
      // Only guard previously missing tracks, not ordinary edits to a healthy file.
      if (
        restore &&
        recorded?.offline &&
        stamp(recorded) &&
        (meta.size !== recorded.size || meta.mtime !== recorded.mtime)
      )
        meta = { missing: true, ...stamp(recorded) }
    } catch {
      if (!restore) return
      meta = { missing: true, ...stamp(recorded) }
    }
    if (stamp(meta)) this.metadata.set(id, stamp(meta))
    this.paths.set(id, file)
    const folder = path.dirname(file)
    const coverId = createHash('sha256').update(folder).digest('hex')
    if (!meta.missing) this.artDirs.set(coverId, folder)
    return { id, coverId, name: path.basename(file), ...meta, url: 'mimi://local/audio/' + id }
  }
  async cover(id) {
    const dir = this.artDirs.get(id)
    if (dir)
      for (const name of ['cover.jpg', 'cover.png', 'cover.jpeg']) {
        try {
          const file = path.join(dir, name)
          const stat = await fs.lstat(file)
          if (!stat.isFile() || stat.size > 16 * 1024 * 1024) continue
          const bytes = await fs.readFile(file)
          const jpeg = bytes[0] === 255 && bytes[1] === 216 && bytes[2] === 255
          const png = bytes.subarray(0, 8).toString('hex') === '89504e470d0a1a0a'
          if (!jpeg && !png) continue
          return new Response(bytes, {
            headers: {
              'Content-Type': jpeg ? 'image/jpeg' : 'image/png',
              'X-Content-Type-Options': 'nosniff',
              'Cache-Control': 'private, max-age=60',
            },
          })
        } catch {}
      }
    return new Response(null, { status: 404 })
  }
  async import(names) {
    const out = []
    for (const name of names) {
      const t = await this.register(name)
      if (t) out.push(t)
    }
    return out
  }
  list() {
    if (!this.lists) throw Error('Damaged playlist file')
    return this.lists.map(({ id, folder, name, q, mix }) => ({
      id,
      folder,
      name,
      count: q.length,
      panes: mix?.length,
    }))
  }
  catalog() {
    return { lists: this.list(), folders: this.folders }
  }
  async open(id) {
    const item = this.lists.find((l) => l.id === id)
    if (!item) throw Error('unknown playlist')
    return this.hydrate(item)
  }
  async hydrate(item) {
    const q = []
    for (const t of item.q) {
      if (t.web) q.push(entry(t))
      else if (t.sample) q.push({ ...t, ...entry(t) })
      else q.push({ ...(await this.register(t.file, true, t)), ...entry(t), art: t.art })
    }
    return { ...item, q }
  }

  encode(q) {
    return q.map((t) => {
      if (t.web) return entry(t)
      if (t.sample) return { ...entry(t), sample: true, art: t.art, name: t.name, sec: t.sec }
      const file = this.paths.get(t.id)
      if (!file) throw Error('Unknown source')
      return {
        file,
        ...(stamp(t) || this.metadata.get(t.id)),
        ...(t.missing ? { offline: true } : {}),
        ...entry(t),
        art: t.art,
      }
    })
  }
  edit(action) {
    return this.commit(() => revise(this.lists, this.folders, action))
  }
  change(item, remove = false) {
    return this.commit(() => {
      let lists = this.lists.filter((l) => l.id !== item.id)
      if (!remove) {
        const q = this.encode(item.q)
        const id = item.id || randomUUID()
        lists.push({
          id,
          q,
          folder: item.folder || '未分類',
          name: item.name,
          eq: item.eq,
          mix: item.mix,
        })
      }
      const folders = {}
      for (const k of ['lists', 'sets'])
        folders[k] = foldersFor([...this.lists, ...lists], this.folders, k)
      return { lists, folders }
    })
  }
  // Call only from a serialized library or repair operation.
  async writeLists(lists, folders) {
    await atomicJSON(this.file, { version: 1, lists, folders })
    this.lists = lists
    this.folders = folders
  }
  commit(change) {
    const run = async () => {
      if (!this.lists) throw Error('Damaged playlist file')
      const { lists, folders } = change()
      await this.writeLists(lists, folders)
    }
    const write = this.pending.then(run)
    this.pending = write.catch(() => {})
    return write
  }
}
async function atomicJSON(file, obj) {
  const temp = file + '.tmp'
  await fs.writeFile(temp, JSON.stringify(obj, null, 2), 'utf8')
  await fs.rename(temp, file)
}
module.exports = { Library, mediaResponse, byteRange, atomicJSON, mediaID, stamp }
