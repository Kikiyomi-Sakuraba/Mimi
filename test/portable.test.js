import { test } from 'node:test'
import assert from 'node:assert/strict'
import path from 'node:path'
import os from 'node:os'
import fs from 'node:fs/promises'
import { Profile } from '../desktop/profile.cjs'
import { portableRoot } from '../desktop/portable.cjs'
import i18n from '../desktop/i18n.cjs'

async function folders(t) {
  const dir = await fs.mkdtemp(path.join(os.tmpdir(), 'mimi-portable-'))
  t.after(() => fs.rm(dir, { recursive: true, force: true }))
  const root = path.join(dir, 'AppData')
  const bin = path.join(dir, 'Mimi 旅行')
  const dev = path.join(dir, 'development')
  for (const d of [root, bin, dev]) await fs.mkdir(d)
  const app = {
    isPackaged: true,
    getPath: (key) => {
      assert.equal(key, 'exe')
      return path.join(bin, 'Mimi.exe')
    },
    getAppPath: () => dev,
  }
  return { root, bin, dev, app }
}

test('portable.ini is a file marker beside the executable, or in the development app root', async (t) => {
  const { bin, dev, app } = await folders(t)
  await fs.writeFile(path.join(dev, 'portable.ini'), 'Data=somewhere-else')
  assert.equal(await portableRoot(app), null)
  assert.equal(await portableRoot({ ...app, isPackaged: false }), dev)
  await fs.writeFile(path.join(bin, 'portable.ini'), 'Data=somewhere-else')
  assert.equal(await portableRoot(app), bin)
})

test('switching modes never migrates the library, legacy EQ or the other profile', async (t) => {
  const { bin, root, app } = await folders(t)
  const legacy = { version: 1, lists: [{ id: 'one', name: 'Legacy', q: [] }] }
  await fs.writeFile(path.join(root, 'playlists.v1.json'), JSON.stringify(legacy))
  const oldEQ = { 'mimi.eq.v1/presets': '[]' }
  const standard = new Profile(root)
  await standard.init()
  await standard.start(oldEQ)
  await standard.persist({ prefs: { language: 'ja' }, eq: oldEQ })
  const marker = path.join(bin, 'portable.ini')
  await fs.writeFile(marker, '')
  const profile = new Profile(root, await portableRoot(app))
  await profile.init()
  assert.equal(profile.root, root)
  assert.equal(profile.portable, true)
  assert.equal(profile.dir, path.join(bin, 'Data'))
  assert.deepEqual(await fs.readdir(profile.dir), [])
  const start = await profile.start(oldEQ)
  assert.deepEqual(start.eq, {})
  assert.deepEqual(start.prefs, {})
  assert.deepEqual(profile.library.lists, [])
  const current = {
    prefs: { language: 'en', restore: true },
    eq: { 'mimi.eq.v1/presets': '[["Rain", [1]]]' },
    session: { q: [], mix: [] },
  }
  await profile.persist(current)
  await profile.library.change({ name: 'Travel', q: [] })
  const reopened = new Profile(root, await portableRoot(app))
  await reopened.init()
  const saved = await reopened.start(oldEQ)
  assert.deepEqual(saved.prefs, current.prefs)
  assert.deepEqual(saved.eq, current.eq)
  assert.deepEqual(saved.session.q, [])
  assert.equal(reopened.library.lists[0].name, 'Travel')
  await fs.unlink(marker)
  const back = new Profile(root, await portableRoot(app))
  await back.init()
  assert.equal(back.portable, false)
  const original = await back.start({})
  assert.equal(original.prefs.language, 'ja')
  assert.deepEqual(original.eq, oldEQ)
  assert.equal(original.session, null)
  assert.deepEqual(back.library.lists, legacy.lists)
})

test('invalid marker or unavailable portable Data aborts with a localized path and no fallback', async (t) => {
  const { app, bin, root } = await folders(t)
  i18n.setLanguage('en')
  t.after(() => i18n.setLanguage('ja'))
  const marker = path.join(bin, 'portable.ini')
  await fs.mkdir(marker)
  await assert.rejects(
    portableRoot(app),
    (e) => e.message.includes(marker) && /regular file/.test(e.message),
  )
  await fs.rmdir(marker)
  await fs.writeFile(marker, '')
  const profile = new Profile(root, await portableRoot(app))
  await fs.writeFile(profile.dir, 'keep this')
  await assert.rejects(
    profile.init(),
    (e) => e.message.includes(profile.dir) && /cannot write/.test(e.message),
  )
  assert.equal(await fs.readFile(profile.dir, 'utf8'), 'keep this')
  assert.deepEqual(await fs.readdir(root), [])
})

test(
  'a portable directory with no write permission cannot fall back to AppData',
  {
    skip: process.platform === 'win32' || process.getuid?.() === 0,
  },
  async (t) => {
    const { bin, root } = await folders(t)
    const profile = new Profile(root, bin)
    await fs.mkdir(profile.dir, { mode: 0o500 })
    try {
      await assert.rejects(
        profile.init(),
        (e) => e.message.includes(profile.dir) && e.cause?.code === 'EACCES',
      )
      assert.deepEqual(await fs.readdir(root), [])
    } finally {
      await fs.chmod(profile.dir, 0o700)
    }
  },
)
