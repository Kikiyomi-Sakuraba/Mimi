import { test } from 'node:test'
import assert from 'node:assert/strict'
import { transfer } from '../src/queue.js'
import { droppedPages } from '../src/drop.js'
function pane(...q) {
  return {
    q,
    i: 0,
    get track() {
      return this.q[this.i]
    },
    load(i, run) {
      this.i = i
      this.started = run
    },
    rows() {},
    readMetadata() {},
  }
}
test('preserve both current tracks, source order and metadata', () => {
  const a = {},
    b = { alias: 'name', clip: { start: 3, fadeIn: 1 } },
    c = {},
    d = {}
  const src = pane(a, b, c),
    dst = pane(d)
  transfer(src, dst, [c, b], 0, false)
  assert.equal(src.track, a)
  assert.equal(dst.track, d)
  assert.deepEqual(dst.q, [b, c, d])
  const [clone] = transfer(dst, dst, [b], 3, true)
  assert.notEqual(clone, b)
  assert.notEqual(clone.clip, b.clip)
  assert.equal(clone.alias, b.alias)
  assert.equal(clone.clip.fadeIn, 1)
  assert.equal(dst.started, undefined)
})
test('moving the playing item stops the source and keeps the destination paused', () => {
  const a = {},
    src = pane(a),
    dst = pane()
  transfer(src, dst, [a], 0, false)
  assert.equal(src.i, -1)
  assert.equal(dst.track, a)
  assert.equal(src.started, false)
  assert.equal(dst.started, false)
})
test('same pane noncontiguous move adjusts insertion index', () => {
  const a = {},
    b = {},
    c = {},
    d = {},
    p = pane(a, b, c, d)
  transfer(p, p, [a, c], 4, false)
  assert.equal(p.i, 2)
  assert.equal(p.q[3], c)
  assert.equal(p.q[1], d)
})
test('prefer complete drag format and deduplicate by canonical page per drop', () => {
  const dt = {
    getData: (type) =>
      ({
        'text/uri-list': 'https://youtu.be/abcdefghijk',
        'text/plain':
          'https://youtu.be/abcdefghijk?t=12 https://www.youtube.com/watch?v=abcdefghijk https://nico.ms/sm123 https://www.nicovideo.jp/watch/sm123',
      })[type] || '',
  }
  for (let i = 0; i < 2; i++) {
    const rows = droppedPages(dt)
    assert.equal(rows.length, 2)
    assert.equal(rows[0].clip.start, 12)
    assert.match(rows[1].web, /sm123$/)
  }
})
