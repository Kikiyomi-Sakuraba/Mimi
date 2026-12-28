const fs = require('node:fs/promises')
const path = require('node:path')
const { randomUUID } = require('node:crypto')
const { isDeepStrictEqual } = require('node:util')
const { mediaID, stamp } = require('./files.cjs')
const { mime } = require('./media.cjs')

// The renderer supplies queue IDs and one of the old roots offered by the scan.
// The new root can only come from a native picker or an already registered file.
function inventory(lib, queue) {
  if (!Array.isArray(queue) || !lib.lists) throw Error('Invalid repair data')
  const files = new Map()
  function add(file, t) {
    if (typeof file !== 'string' || !path.isAbsolute(file) || !mime(file))
      throw Error('Invalid audio reference')
    file = path.normalize(file)
    const id = mediaID(file)
    if (!files.has(id))
      files.set(id, { id, file, uses: 0, lists: new Set(), sets: new Set(), stamps: [] })
    const rec = files.get(id)
    const metadata = stamp(t)
    if (metadata) rec.stamps.push(metadata)
    return rec
  }
  for (const t of queue) {
    const rec = add(lib.paths.get(t.id), stamp(t) || lib.metadata.get(t.id))
    rec.uses++
    if (t.missing) rec.offline = true
  }
  for (const list of lib.lists) {
    for (const t of list.q) {
      if (t.web || t.sample) continue
      add(t.file, t)[list.mix?.length ? 'sets' : 'lists'].add(list.id)
    }
  }
  return files
}
function folders(records) {
  const roots = new Set()
  for (const { file } of records) {
    for (let dir = path.dirname(file); !roots.has(dir); dir = path.dirname(dir)) roots.add(dir)
  }
  return [...roots]
}
function under(dir, file) {
  const rel = path.relative(dir, file)
  return rel && !path.isAbsolute(rel) && rel !== '..' && !rel.startsWith('..' + path.sep)
}
function same(a, b) {
  return !!a && !!b && a.size === b.size && a.mtime === b.mtime
}
// Only remap an absent source. A permission problem or a conflicting file at
// the old path needs explicit user intervention, not a folder substitution.
async function sourceState(file) {
  try {
    const stat = await fs.stat(file)
    if (!stat.isFile() || !stat.size) return { inaccessible: true }
    await fs.access(file, fs.constants.R_OK)
    return { size: stat.size, mtime: stat.mtimeMs }
  } catch (e) {
    if (['ENOENT', 'ENOTDIR', 'ENODEV', 'ENXIO'].includes(e.code)) return { absent: true }
    return { inaccessible: true }
  }
}
async function missing(file) {
  return (await sourceState(file)).absent === true
}
async function candidate(file, root) {
  try {
    // A subdirectory junction may redirect a plausible-looking relative path elsewhere.
    const actual = await fs.realpath(file)
    if (!under(root, actual)) return
    const stat = await fs.stat(file)
    if (!stat.isFile() || !stat.size) return
    await fs.access(file, fs.constants.R_OK)
    return { size: stat.size, mtime: stat.mtimeMs }
  } catch {}
}
async function eqMap(profile) {
  try {
    const settings = JSON.parse(await fs.readFile(profile.options, 'utf8'))
    if (settings.version === 1) return settings.eq || {}
  } catch (e) {
    if (e.code !== 'ENOENT') throw e
  }
  return {}
}
function eqKey(id, meta) {
  return 'mimi.eq.v1/file/' + JSON.stringify([id, meta.size, meta.mtime])
}
async function scan(lib, queue) {
  const unavailable = [],
    recovered = []
  for (const { id, file, uses, offline, stamps } of inventory(lib, queue).values()) {
    const state = await sourceState(file)
    if (state.absent) unavailable.push({ id, file, uses })
    else if (state.inaccessible) unavailable.push({ id, file, uses, inaccessible: true })
    else if (offline) {
      if (stamps.some((prev) => !same(prev, state))) {
        unavailable.push({ id, file, uses, conflict: true })
        continue
      }
      const track = await lib.register(file)
      if (same(track, state)) recovered.push({ id, track })
      else unavailable.push({ id, file, uses, conflict: true })
    }
  }
  return {
    folders: folders(unavailable.filter((t) => !t.inaccessible && !t.conflict)),
    missing: unavailable,
    recovered,
  }
}
async function preview(profile, chooseFolder, { queue, oldId, newId, oldRoot }) {
  const lib = profile.library
  const lists = lib.lists
  const files = inventory(lib, queue)
  let newRoot, chosen, onlyOne
  if (oldId || newId) {
    const old = files.get(oldId)
    chosen = lib.paths.get(newId)
    if (!old?.uses || !chosen) throw Error('Invalid selection')
    if (!(await missing(old.file))) return null
    oldRoot = path.dirname(old.file)
    newRoot = path.dirname(chosen)
    onlyOne = path.basename(old.file) !== path.basename(chosen)
  } else {
    if (!folders(files.values()).includes(oldRoot)) throw Error('Unknown folder')
    newRoot = await chooseFolder()
    if (!newRoot) return null
    if (!path.isAbsolute(newRoot)) throw Error('Invalid folder')
  }
  const root = await fs.realpath(newRoot)
  const eq = await eqMap(profile)
  const rows = [],
    candidates = new Map()
  for (const rec of files.values()) {
    const { id, file, uses } = rec
    const explicit = id === oldId
    if ((onlyOne && !explicit) || !under(oldRoot, file) || !(await missing(file))) continue
    const target = explicit ? chosen : path.join(newRoot, path.relative(oldRoot, file))
    const meta = await candidate(target, root)
    if (explicit && !meta) throw Error('Selected file unavailable')
    const status = !meta
      ? 'missing'
      : !rec.stamps.length
        ? 'unknown'
        : rec.stamps.every((prev) => same(prev, meta))
          ? 'match'
          : 'mismatch'
    const srcEQ = meta && eqKey(id, meta)
    const dstEQ = meta && eqKey(mediaID(target), meta)
    const copy =
      !!meta && status !== 'mismatch' && typeof eq[srcEQ] === 'string' && !Object.hasOwn(eq, dstEQ)
    rows.push({
      id,
      file,
      target,
      status,
      uses,
      lists: [...rec.lists],
      sets: [...rec.sets],
      eq: copy,
      explicit,
    })
    if (meta && (status !== 'mismatch' || explicit)) {
      candidates.set(id, {
        file,
        target,
        meta,
        used: uses > 0,
        saved: !!(rec.lists.size + rec.sets.size),
        srcEQ,
        dstEQ,
        copy,
      })
    }
  }
  const referenced = new Set(rows.flatMap((row) => [...row.lists, ...row.sets]))
  const titles = lists
    .filter((l) => referenced.has(l.id))
    .map(({ id, name, folder }) => [id, folder ? folder + ' / ' + name : name])
  const view = { token: randomUUID(), oldRoot, newRoot, rows, titles }
  return { view, root, candidates, lists }
}
async function apply(profile, plan, { ids, saved, eq }) {
  const lib = profile.library
  if (!Array.isArray(ids) || !ids.length || lib.lists !== plan.lists) throw Error('Stale preview')
  const replacements = [],
    eqCopies = {}
  const current = eq === true ? await eqMap(profile) : {}
  const changes = new Map()
  for (const id of new Set(ids)) {
    const rec = plan.candidates.get(id)
    if (!rec || (!rec.used && saved !== true)) throw Error('Invalid selection')
    const { file, target, meta, srcEQ, dstEQ } = rec
    if (!(await missing(file)) || !same(meta, await candidate(target, plan.root)))
      throw Error('Source changed')
    const track = await lib.register(target)
    if (!same(meta, track)) throw Error('Target changed')
    replacements.push({ id, track })
    if (saved === true && rec.saved) changes.set(file, { file: target, ...meta })
    if (rec.copy && typeof current[srcEQ] === 'string' && !Object.hasOwn(current, dstEQ))
      eqCopies[dstEQ] = current[srcEQ]
  }
  if (changes.size) {
    const payload = JSON.parse(await fs.readFile(lib.file, 'utf8'))
    if (
      payload.version !== 1 ||
      !isDeepStrictEqual(payload.lists, JSON.parse(JSON.stringify(lib.lists))) ||
      !isDeepStrictEqual(payload.folders || {}, lib.folders)
    )
      throw Error('Library changed on disk')
  }
  const backup = await profile.backupRepair()
  if (changes.size) {
    const lists = lib.lists.map((list) => ({
      ...list,
      q: list.q.map((t) => {
        if (t.web || t.sample) return t
        const replacement = changes.get(path.normalize(t.file))
        if (!replacement) return t
        const { offline, ...original } = t
        return { ...original, ...replacement }
      }),
    }))
    await lib.writeLists(lists, lib.folders)
  }
  // The renderer merges copies and replaces queue tracks before its regular save.
  // Keeping the same old keys ensures untouched playlists retain their own EQ.
  return { replacements, eqCopies, backup }
}

function createRepair(profile, chooseFolder) {
  let plan = null
  return async (action, data = {}) => {
    if (action === 'apply') {
      if (!plan || plan.view.token !== data.token) throw Error('Invalid preview')
      const current = plan
      plan = null
      return profile.repair(() => apply(profile, current, data))
    }
    plan = null
    await Promise.all([profile.pending, profile.library.pending])
    if (action === 'scan') return scan(profile.library, data.queue)
    if (action === 'preview') {
      plan = await preview(profile, chooseFolder, data)
      return plan?.view ?? null
    }
    throw Error('Unknown repair action')
  }
}
module.exports = { createRepair }
