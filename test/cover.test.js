import { test } from 'node:test'
import assert from 'node:assert/strict'
import { Library } from '../desktop/files.cjs'
import * as fs from 'node:fs/promises'
import path from 'node:path'
import os from 'node:os'

test('Jacket lookup is restricted to registered media folders and never enters playlist data', async (t) => {
  const root = await fs.mkdtemp(path.join(os.tmpdir(), 'jackets-'))
  t.after(() => fs.rm(root, { recursive: true, force: true }))
  const lib = new Library(root)
  const song = path.join(root, '01.mp3')
  await fs.writeFile(song, 'test')
  const track = await lib.register(song)
  assert.equal((await lib.cover(track.coverId)).status, 404)
  await fs.writeFile(path.join(root, 'cover.png'), Buffer.from('89504e470d0a1a0a', 'hex'))
  await fs.writeFile(path.join(root, 'cover.jpg'), Buffer.from('ffd8ffe0', 'hex'))
  assert.equal((await lib.cover(track.coverId)).headers.get('content-type'), 'image/jpeg')
  await fs.writeFile(path.join(root, 'cover.jpg'), 'invalid')
  assert.equal((await lib.cover(track.coverId)).headers.get('content-type'), 'image/png')
  assert.equal((await lib.cover(root)).status, 404)
  assert.equal(lib.encode([track])[0].coverId, undefined)
  assert.equal((await lib.hydrate({ q: lib.encode([track]) })).q[0].coverId, track.coverId)
})
