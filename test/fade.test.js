import { test } from 'node:test'
import assert from 'node:assert/strict'
import { envelope, fadeAt } from '../src/fade.js'
import { page, entry } from '../desktop/entry.cjs'
test('timestamps canonicalize separately from playback options', () => {
  for (const link of [
    'https://youtu.be/abcdefghijk?t=3m15s',
    'https://www.youtube.com/watch?v=abcdefghijk#t=195',
    'https://www.nicovideo.jp/watch/sm123?from=195',
  ]) {
    const t = page(link)
    assert.deepEqual(t.clip, { start: 195, end: 0, tail: 0 })
    t.clip.fadeIn = 1.5
    t.clip.fadeOut = 2
    assert.deepEqual(entry(t), t)
  }
  assert.equal(page('https://youtu.be/abcdefghijk?t=1h1m2s').clip.start, 3662)
})
test('fade uses source time, handles tail and compresses to fit a short range', () => {
  const a = envelope({ start: 3, end: 0, tail: 1, fadeIn: 1, fadeOut: 2 }, 9)
  assert.deepEqual(
    [3, 3.5, 4, 6, 7, 8].map((t) => fadeAt(a, t)),
    [0, 0.5, 1, 1, 0.5, 0],
  )
  const b = envelope({ start: 1, end: 2, fadeIn: 5, fadeOut: 5 }, 9)
  assert.deepEqual(
    [1, 1.25, 1.5, 1.75, 2].map((t) => fadeAt(b, t)),
    [0, 0.5, 1, 0.5, 0],
  )
})
