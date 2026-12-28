import { test } from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs/promises'
import path from 'node:path'
import os from 'node:os'
import { Profile } from '../desktop/profile.cjs'
import { mediaID } from '../desktop/files.cjs'
import { createRepair } from '../desktop/repair.cjs'
import { trackKey } from '../src/model.js'

const key = (t) => 'mimi.eq.v1/file/' + trackKey(t)
const read = async (file) => JSON.parse(await fs.readFile(file, 'utf8'))
async function fixture(t) {
  const dir = await fs.mkdtemp(path.join(os.tmpdir(), 'mimi-repair-'))
  t.after(() => fs.rm(dir, { recursive: true, force: true }))
  const oldRoot = path.join(dir, 'audio'),
    newRoot = path.join(dir, 'moved')
  const profile = new Profile(dir)
  await profile.init()
  const lib = profile.library
  const repair = createRepair(profile, () => newRoot)
  const old = path.join(oldRoot, '作品 A', '01.flac')
  const target = path.join(newRoot, '作品 A', '01.flac')
  const files = [old, path.join(oldRoot, '作品 B', '01.flac'), path.join(oldRoot, '作品 A', '02.flac')]
  for (const file of files) {
    await fs.mkdir(path.dirname(file), { recursive: true })
    await fs.writeFile(file, 'source-' + path.basename(path.dirname(file)))
  }
  const [a, b, c] = await lib.import(files)
  const q = [
    { ...a, alias: 'intro', clip: { start: 1, end: 4, tail: 0, fadeIn: 1 } },
    { ...a, alias: 'outro', clip: { start: 5, end: 12, tail: 0, fadeOut: 2 } },
    b,
    c,
  ]
  await lib.change({ id: 'list', name: 'Mix', q })
  await lib.change({
    id: 'set',
    name: 'Set',
    q: [
      ...q,
      { web: 'https://www.youtube.com/watch?v=abcdefghijk' },
      { sample: true, name: 'Rain', art: 1 },
    ],
    mix: [{ length: 3 }, { length: 3 }],
  })
  const eq = {
    [key(a)]: JSON.stringify({ on: true, gains: Array(10).fill(3) }),
    [key(b)]: '{"on":false}',
  }
  const prefs = { restore: true, language: 'ja', tray: true }
  await profile.persist({ prefs, eq, session: { q, mix: [{ length: 4 }] } })
  await fs.rename(oldRoot, newRoot)
  const queue = (await lib.open('list')).q
  const preview = () => repair('preview', { queue, oldRoot })
  return { profile, lib, repair, oldRoot, newRoot, old, target, queue, a, b, c, eq, prefs, preview }
}
test('repair matches exact hierarchy, preserves separate clips and sets, and backs up all affected data', async (t) => {
  const { profile, lib, repair, oldRoot, target, queue, a, b, eq, prefs, preview } = await fixture(t)
  assert.equal(queue[0].size, a.size)
  assert.equal(queue[0].mtime, a.mtime)
  const scan = await repair('scan', { queue })
  assert(scan.folders.includes(oldRoot))
  assert.equal(scan.missing.length, 3)
  assert.equal(scan.missing[0].uses, 2)
  const { rows, token } = await preview()
  assert.deepEqual(
    rows.map((r) => r.status),
    ['match', 'match', 'match'],
  )
  assert.deepEqual(rows[0].lists, ['list'])
  assert.deepEqual(rows[0].sets, ['set'])
  assert.equal(rows[0].eq, true)
  assert.equal(rows[0].target, target)
  const result = await repair('apply', { token, ids: [a.id, b.id], saved: true, eq: true })
  const moved = result.replacements[0].track
  assert.equal(moved.id, mediaID(target))
  assert.equal(result.eqCopies[key(moved)], eq[key(a)])
  for (const file of [profile.options, profile.resume, lib.file]) {
    const copy = await read(path.join(result.backup, path.basename(file)))
    if (file === lib.file)
      assert.equal(copy.lists[0].q[0].file.endsWith(path.join('audio', '作品 A', '01.flac')), true)
    else assert.deepEqual(copy, await read(file))
  }
  await profile.persist({
    prefs,
    eq: { ...eq, ...result.eqCopies },
    session: {
      q: queue.map((item) => ({ ...item, ...result.replacements.find((r) => r.id === item.id)?.track })),
      mix: [{ length: 4 }],
    },
  })
  const again = new Profile(profile.root)
  await again.init()
  const data = await again.start({})
  assert.deepEqual(data.prefs, prefs)
  assert.equal(data.eq[key(a)], eq[key(a)])
  assert.equal(data.eq[key(moved)], eq[key(a)])
  assert.equal(data.session.q[0].id, moved.id)
  const set = await again.library.open('set')
  assert.deepEqual(set.mix, [{ length: 3 }, { length: 3 }])
  assert.deepEqual(
    set.q.slice(0, 2).map((t) => t.alias),
    ['intro', 'outro'],
  )
  assert.equal(set.q[0].clip.fadeIn, 1)
  assert.equal(set.q[1].clip.fadeOut, 2)
  assert.equal(set.q[3].missing, true)
  assert.equal(set.q[4].web, 'https://www.youtube.com/watch?v=abcdefghijk')
  assert.equal(set.q[5].sample, true)
  await assert.rejects(repair('apply', { token, ids: [a.id] }))
})
test('rechecking a reconnected drive leaves files and saved lists unchanged', async (t) => {
  const { repair, oldRoot, newRoot, lib, queue } = await fixture(t)
  const before = await fs.readFile(lib.file)
  await fs.rename(newRoot, oldRoot)
  const scan = await repair('scan', { queue })
  assert.equal(scan.recovered.length, 3)
  assert.equal(scan.missing.length, 0)
  assert.deepEqual(await fs.readFile(lib.file), before)
})
test('only consider missing sources, refuse mismatched files and paths escaping the chosen root', async (t) => {
  const { repair, oldRoot, newRoot, lib, old, queue, a, b, preview } = await fixture(t)
  const existing = path.join(oldRoot, '作品 A', '02.flac')
  await fs.mkdir(path.dirname(old), { recursive: true })
  await fs.writeFile(existing, 'stay')
  await fs.writeFile(path.join(newRoot, '作品 B', '01.flac'), 'not the same size')
  const { rows, token } = await preview()
  assert.deepEqual(
    rows.map((r) => r.status),
    ['match', 'mismatch'],
  )
  const before = await fs.readFile(lib.file)
  await assert.rejects(repair('apply', { token, ids: [a.id, b.id], saved: true }))
  assert.deepEqual(await fs.readFile(lib.file), before)
  await assert.rejects(repair('preview', { queue, oldRoot: oldRoot + '-other' }))
  if (process.platform !== 'win32') {
    await fs.rename(path.join(newRoot, '作品 B'), path.join(oldRoot, 'outside'))
    await fs.symlink(path.join(oldRoot, 'outside'), path.join(newRoot, '作品 B'))
    const next = await preview()
    assert.equal(next.rows[1].status, 'missing')
  }
})
test('old records remain unverified; Apply to queue excludes saved references and never replaces destination EQ', async (t) => {
  const { profile, repair, lib, a, oldRoot, target, eq, prefs } = await fixture(t)
  for (const list of lib.lists)
    for (const item of list.q) {
      delete item.size
      delete item.mtime
    }
  await lib.writeLists(lib.lists, lib.folders)
  const track = await lib.register(target)
  await profile.persist({ prefs, eq: { ...eq, [key(track)]: 'preserve' } })
  const queue = []
  const before = await fs.readFile(lib.file)
  const preview = await repair('preview', { oldRoot, queue })
  assert.equal(preview.rows[0].status, 'unknown')
  assert.equal(preview.rows[0].eq, false)
  await assert.rejects(repair('apply', { token: preview.token, ids: [a.id] }))
  const fresh = await repair('preview', { oldRoot, queue: [a] })
  const result = await repair('apply', { token: fresh.token, ids: [a.id], eq: true })
  assert.deepEqual(result.eqCopies, {})
  assert.deepEqual(await fs.readFile(lib.file), before)
})
test('single relink proposes siblings; renaming limits repair to the explicit file', async (t) => {
  const { repair, lib, queue, target, a } = await fixture(t)
  const chosen = await lib.register(target)
  const preview = await repair('preview', { oldId: a.id, newId: chosen.id, queue })
  assert.equal(preview.rows.length, 2)
  assert.equal(preview.rows[0].explicit, true)
  const rename = target + '.flac'
  await fs.rename(target, rename)
  const other = await lib.register(rename)
  const single = await repair('preview', { oldId: a.id, newId: other.id, queue })
  assert.equal(single.rows.length, 1)
  assert.equal(single.rows[0].target, rename)
})
test('picker cancellation, changed candidates and backup errors cannot modify saved lists', async (t) => {
  const { profile, oldRoot, repair, lib, queue, target, a, b, preview } = await fixture(t)
  const before = await fs.readFile(lib.file)
  const cancel = createRepair(profile, () => null)
  assert.equal(await cancel('preview', { oldRoot, queue }), null)
  const first = await preview()
  await fs.writeFile(target, 'updated')
  await assert.rejects(repair('apply', { token: first.token, ids: [a.id], saved: true }), /changed/)
  const next = await preview()
  profile.backupRepair = async () => {
    throw Error('Disk full')
  }
  await assert.rejects(repair('apply', { token: next.token, ids: [b.id], saved: true }), /Disk full/)
  assert.deepEqual(await fs.readFile(lib.file), before)
})
test('a new preview invalidates prior tokens and external playlist edits abort the batch', async (t) => {
  const { lib, a, preview, repair } = await fixture(t)
  const older = await preview()
  const active = await preview()
  await assert.rejects(repair('apply', { token: older.token, ids: [a.id], saved: true }), /preview/)
  const edited = await read(lib.file)
  edited.lists[0].name = 'Renamed externally'
  await fs.writeFile(lib.file, JSON.stringify(edited))
  await assert.rejects(
    repair('apply', { token: active.token, ids: [a.id], saved: true }),
    /changed on disk/,
  )
  assert.deepEqual(await read(lib.file), edited)
})
test('folder recheck takes priority over a previous preview if original drive has returned', async (t) => {
  const { oldRoot, newRoot, repair, lib, a, preview } = await fixture(t)
  const before = await fs.readFile(lib.file)
  const plan = await preview()
  await fs.mkdir(path.join(oldRoot, '作品 A'), { recursive: true })
  await fs.copyFile(path.join(newRoot, '作品 A', '01.flac'), path.join(oldRoot, '作品 A', '01.flac'))
  await assert.rejects(repair('apply', { token: plan.token, ids: [a.id], saved: true }), /changed/)
  assert.deepEqual(await fs.readFile(lib.file), before)
})
test('reconnecting a different drive at the same location requires manual confirmation', async (t) => {
  const { oldRoot, old, repair, queue, a } = await fixture(t)
  await fs.mkdir(path.dirname(old), { recursive: true })
  await fs.writeFile(old, 'unrelated replacement file')
  const scan = await repair('scan', { queue })
  assert.equal(scan.recovered.length, 0)
  assert.equal(scan.missing.find((r) => r.id === a.id).conflict, true)
  const plan = await repair('preview', { queue, oldRoot })
  assert(!plan.rows.some((row) => row.id === a.id))
  await fs.writeFile(old, '')
  assert.equal((await repair('scan', { queue })).missing.find((r) => r.id === a.id).inaccessible, true)
})
test('startup guards only files marked offline, recovering the expected file after reconnect', async (t) => {
  const { profile, lib, queue, a, oldRoot, newRoot, old, eq, prefs } = await fixture(t)
  await profile.persist({ prefs, eq, session: { q: queue, mix: [{ length: queue.length }] } })
  const disk = await read(profile.resume)
  assert.equal(disk.q[0].offline, true)
  await fs.mkdir(path.dirname(old), { recursive: true })
  await fs.writeFile(old, 'different file')
  const open = async () => {
    const reopened = new Profile(profile.root)
    await reopened.init()
    return reopened.start({})
  }
  const stale = await open()
  assert(stale.session.q[0].missing)
  assert.equal(stale.session.q[0].size, a.size)
  assert.equal(stale.session.q[0].mtime, a.mtime)
  assert.equal((await lib.open('list')).q[0].missing, undefined)
  await fs.rename(oldRoot, oldRoot + '.other')
  await fs.rename(newRoot, oldRoot)
  const again = await open()
  assert.equal(again.session.q[0].missing, undefined)
  assert.equal(again.session.q[0].size, a.size)
  assert.equal(lib.encode(again.session.q)[0].offline, undefined)
})
