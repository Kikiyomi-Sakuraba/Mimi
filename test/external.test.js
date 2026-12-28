import test from 'node:test'
import assert from 'node:assert/strict'
import { openFiles } from '../src/external.js'
const pane = (index) => ({
  index,
  q: [{ name: 'old' }, { name: 'tail' }],
  i: 0,
  load(i, run) {
    this.loaded = [i, run]
  },
  rows() {},
  readMetadata() {},
})
const files = [{ name: 'a' }, { name: 'b' }]
test('open in last visible pane, fall back to first', () => {
  const a = pane(0),
    b = pane(1)
  openFiles([a, b], 1, files, { openTarget: 'last' })
  assert.deepEqual(b.loaded, [2, true])
  assert.equal(a.q.length, 2)
  openFiles([a], 1, files, { openTarget: 'last', openMode: 'replace' })
  assert.deepEqual(a.loaded, [0, true])
  assert.deepEqual(
    a.q.map((t) => t.name),
    ['a', 'b'],
  )
})
test('prefer empty and preserve playback on insertion', () => {
  const a = pane(0),
    b = pane(1)
  b.q = []
  openFiles([a, b], 0, files, { openTarget: 'empty', openMode: 'append' })
  assert.deepEqual(b.loaded, [0, false])
  openFiles([a, b], 0, files, { openMode: 'next' })
  assert.equal(a.loaded, undefined)
  assert.deepEqual(
    a.q.map((t) => t.name),
    ['old', 'a', 'b', 'tail'],
  )
})
