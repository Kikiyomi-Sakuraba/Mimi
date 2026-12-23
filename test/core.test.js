import { test } from 'node:test'
import assert from 'node:assert/strict'
import path from 'node:path'
import os from 'node:os'
import fs from 'node:fs/promises'
import { Library, mediaResponse, byteRange } from '../desktop/files.cjs'
import { matrix, nextIndex, flat, safeEQ, shuffleTail, unpackSet, trackKey } from '../src/model.js'
test('channel matrix: swap ears, fold to average without doubling', () => {
  assert.deepEqual(matrix(false, false), [1, 0, 0, 1])
  assert.deepEqual(matrix(true, false), [0, 1, 1, 0])
  assert.deepEqual(matrix(true, true), [0.5, 0.5, 0.5, 0.5])
  assert.deepEqual(matrix(false, true), [0.5, 0.5, 0.5, 0.5])
})
test('end-of-list stops, repeat item, repeat list and manual skip', () => {
  assert.equal(nextIndex(0, 0, 0), -1)
  assert.equal(nextIndex(2, 3, 0, 1, true), -1)
  assert.equal(nextIndex(1, 3, 1, 1, true), 1)
  assert.equal(nextIndex(2, 3, 2, 1, true), 0)
  assert.equal(nextIndex(1, 3, 1, 1, false), 2)
  assert.equal(nextIndex(0, 3, 1, -1, false), 2)
  const a = [0, 1, 2, 3, 4]
  shuffleTail(a, 1, () => 0)
  assert.deepEqual(a, [0, 1, 3, 4, 2])
})
test('EQ validation and stable track identity', () => {
  const a = flat()
  a.gains[1] = 8
  a.gains[3] = -9
  const b = safeEQ(a)
  assert.equal(b.gains[1], 6)
  assert.equal(b.gains[3], -6)
  assert.notEqual(a.gains, b.gains)
  assert.deepEqual(safeEQ({ on: true, gains: [1] }), flat())
  assert.notEqual(trackKey({ id: 'A', name: '1.flac' }), trackKey({ id: 'B', name: '1.flac' }))
})
test('sets clamp external values and validate queue boundaries', () => {
  const out = unpackSet({
    q: [1, 2, 3],
    mix: [{ length: 2, i: 9, vol: 110, balance: 18 }, { length: 0 }, { length: 1, i: -2 }],
  })
  assert.deepEqual(
    out.map((x) => x.q),
    [[1, 2], [], [3]],
  )
  assert.deepEqual(
    out.map((x) => x.i),
    [1, -1, 0],
  )
  assert.equal(out[0].balance, 20)
  assert.equal(out[0].vol, 100)
  assert.throws(() => unpackSet({ q: [], mix: [{ length: 1 }] }))
})
test('range parser handles EOF and rejects invalid spans', () => {
  assert.deepEqual(byteRange('bytes=2-', 10), { start: 2, end: 9 })
  assert.deepEqual(byteRange('bytes=-3', 10), { start: 7, end: 9 })
  assert.deepEqual(byteRange('bytes=2-22', 10), { start: 2, end: 9 })
  for (const s of ['bytes=-', 'bytes=10-', 'bytes=4-1', 'bytes=1-2,4-5', 'bytes=-0'])
    assert.equal(byteRange(s, 10), null)
})
test('playlist persistence, streaming, re-open, missing path, no original changes', async (t) => {
  const dir = await fs.mkdtemp(path.join(os.tmpdir(), 'mimi-'))
  const audio = path.join(dir, '夜 #1.flac')
  await fs.writeFile(audio, '0123456789')
  const db = new Library(dir)
  await db.init()
  const [item] = await db.import([audio, path.join(dir, 'x.flac'), path.join(dir, 'thing.txt')])
  assert.equal(item.name, '夜 #1.flac')
  const resp = await mediaResponse(
    new Request(item.url, { headers: { range: 'bytes=3-6' } }),
    db.paths.get(item.id),
  )
  assert.equal(resp.status, 206)
  assert.equal(resp.headers.get('content-range'), 'bytes 3-6/10')
  assert.equal(await resp.text(), '3456')
  assert.equal(
    (await mediaResponse(new Request(item.url, { headers: { range: 'bytes=20-' } }), audio)).status,
    416,
  )
  assert.equal(
    (await mediaResponse(new Request(item.url, { method: 'HEAD' }), audio)).headers.get('content-length'),
    '10',
  )
  await Promise.all([
    db.change({ name: 'list', folder: 'F', q: [item], eq: flat() }),
    db.change({ name: 'set', q: [item], mix: [{ length: 1 }] }),
  ])
  const db2 = new Library(dir)
  await db2.init()
  const [saved, set] = db2.list()
  assert.equal(set.panes, 1)
  assert.equal(saved.folder, 'F')
  assert.equal((await db2.open(saved.id)).q[0].id, item.id)
  await fs.rename(audio, audio + '.moved')
  assert.ok((await db2.open(saved.id)).q[0].missing)
  await db2.change({ id: saved.id }, true)
  assert.equal(db2.list().length, 1)
  assert.equal(await fs.readFile(audio + '.moved', 'utf8'), '0123456789')
  await assert.rejects(db2.change({ name: 'invalid', q: [{ id: 'unknown' }] }))
})
