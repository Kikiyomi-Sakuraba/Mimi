import { test } from 'node:test'
import assert from 'node:assert/strict'
import path from 'node:path'
import os from 'node:os'
import fs from 'node:fs/promises'
import { Profile } from '../desktop/profile.cjs'
import { revise } from '../desktop/catalog.cjs'
async function temporary(t) {
  const dir = await fs.mkdtemp(path.join(os.tmpdir(), 'mimi-profile-'))
  t.after(() => fs.rm(dir, { recursive: true, force: true }))
  return dir
}
test('copy 0.2 lists once, migrate EQ, preserve source data and last settings across launch', async (t) => {
  const dir = await temporary(t)
  const file = path.join(dir, 'playlists.v1.json')
  const song = path.join(dir, 'old.flac')
  const old = {
    version: 1,
    lists: [
      { id: '1', name: '作品', folder: '休日', q: [{ file: song, art: 1 }] },
      { id: '2', name: '夜', folder: 'セット', mix: [{ length: 1 }], q: [{ file: song, art: 1 }] },
    ],
  }
  await fs.writeFile(file, JSON.stringify(old))
  const profile = new Profile(dir)
  await profile.init()
  const eq = { 'mimi.eq.v1/presets': '[["移行",[1,2,3]]]' }
  const start = await profile.start(eq)
  assert.deepEqual(start.eq, eq)
  assert.equal(start.session, null)
  const lib = profile.library
  await lib.edit({ type: 'edit', kind: 'lists', id: '1', name: '新', folder: '夜' })
  await lib.edit({ type: 'renameFolder', kind: 'sets', from: 'セット', name: '睡眠' })
  assert.equal((await lib.open('2')).folder, '睡眠')
  assert.deepEqual(JSON.parse(await fs.readFile(file, 'utf8')), old)
  const q = (await lib.open('1')).q
  assert.ok(q[0].missing)
  const data = {
    prefs: { restore: true, tray: true, theme: 'light' },
    eq,
    session: { q, visible: 1, mix: [{ time: 3.5, length: 1 }] },
  }
  await profile.persist(data)
  const newer = new Profile(dir)
  await newer.init()
  const loaded = await newer.start({})
  assert.deepEqual(loaded.eq, eq)
  assert.deepEqual(loaded.prefs, data.prefs)
  assert.equal(loaded.session.mix[0].time, 3.5)
  assert.equal(loaded.session.q[0].name, 'old.flac')
  assert.equal((await newer.library.open('1')).name, '新')
  await newer.persist({ ...data, prefs: { restore: false } })
  await assert.rejects(fs.stat(newer.resume), { code: 'ENOENT' })
  assert.ok(await fs.stat(newer.library.file))
  assert.equal((await newer.start({})).session, null)
})
test('renaming or moving a set preserves every track and rejects duplicates or deleting nonempty folders', () => {
  const set = { name: '夜', id: '1', mix: [{ length: 1 }], q: [{ art: 0, sample: true }], folder: 'A' }
  const rows = [set, { ...set, id: '2', folder: 'B' }, { name: '星', folder: 'B', id: '3', q: [] }]
  const action = { kind: 'sets', type: 'edit', id: '1', name: '夜', folder: 'B' }
  assert.throws(() => revise(rows, {}, action), /duplicate/)
  const result = revise(rows, {}, { ...action, name: '星' })
  assert.deepEqual(result.lists[0], { ...set, name: '星', folder: 'B' })
  assert.deepEqual(result.lists[2], rows[2])
  assert.throws(() => revise(rows, {}, { kind: 'sets', type: 'removeFolder', from: 'A' }), /not empty/)
  assert.throws(() => revise(rows, {}, { kind: 'sets', type: 'renameFolder', from: '未分類', name: 'C' }))
})
test('invalid session is recoverable, invalid library is never overwritten', async (t) => {
  const profile = new Profile(await temporary(t))
  await fs.mkdir(profile.dir)
  await fs.writeFile(profile.resume, 'interrupted')
  await fs.writeFile(profile.library.file, 'invalid')
  await profile.init()
  const { session, warning } = await profile.start({})
  assert.equal(session, null)
  assert.ok(warning)
  const backup = (await fs.readdir(profile.dir)).find((n) => n.includes('invalid-'))
  assert.equal(await fs.readFile(path.join(profile.dir, backup), 'utf8'), 'interrupted')
  await assert.rejects(profile.library.change({ name: 'new', q: [] }))
  assert.equal(await fs.readFile(profile.library.file, 'utf8'), 'invalid')
})
