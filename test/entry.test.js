import test from 'node:test'
import assert from 'node:assert/strict'
import { entry, page } from '../desktop/entry.cjs'
import { Library } from '../desktop/files.cjs'
import { mkdtemp, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
test('watch URLs retain only the video id; other hosts and protocols rejected', () => {
  for (const input of [
    'https://youtu.be/abcdefghijk?si=abc',
    'https://m.youtube.com/shorts/abcdefghijk',
    'https://www.youtube.com/watch?list=ll&v=abcdefghijk&t=17',
  ]) {
    assert.equal(page(input).web, 'https://www.youtube.com/watch?v=abcdefghijk')
  }
  assert.equal(page('https://nico.ms/so12345?ref=hello').web, 'https://www.nicovideo.jp/watch/so12345')
  for (const bad of [
    'javascript:alert(1)',
    'http://youtu.be/abcdefghijk',
    'https://youtube.com.example.com/watch?v=abcdefghijk',
    'https://youtube.com@localhost/watch?v=abcdefghijk',
    'https://www.nicovideo.jp/watch/foo',
    'file:///C:/x',
    'https://youtube.com/watch?v=tooshort',
    'https://youtu.be/abcdefghijk:1234',
  ])
    assert.equal(page(bad), undefined)
  assert.throws(() => entry({ web: 'https://example.org' }))
})
test('local clip metadata and web entries survive a playlist and set round trip', async () => {
  const dir = await mkdtemp(join(tmpdir(), 'mimi-entry-'))
  const lib = new Library(dir)
  await lib.init()
  const path = join(dir, 'a.mp3')
  await writeFile(path, 'stub')
  const local = await lib.register(path)
  const clip = { start: 15, end: 0, tail: 30 }
  const q = [
    { ...local, alias: '名前', clip },
    page('https://nico.ms/sm12345'),
    { ...local, clip: { start: 1, end: 2, tail: 0 } },
  ]
  for (const mix of [undefined, [{ length: 3, i: 1 }]]) {
    const id = mix ? 'set' : 'list'
    await lib.change({ id, name: id, mix, q })
    await lib.init()
    const item = await lib.open(id)
    assert.equal(item.q[0].alias, '名前')
    assert.deepEqual(item.q[0].clip, clip)
    assert.deepEqual(item.q[1], q[1])
    assert.equal(item.q[2].clip.start, 1)
    assert.equal(item.q[0].id, item.q[2].id)
  }
})
test('Bilibili ordinary BV videos keep part, time, and no tracking parameters', () => {
  const web = 'https://www.bilibili.com/video/BV1xx411c7mD/?p=2'
  const item = page('https://m.bilibili.com/video/BV1xx411c7mD?p=2&t=64&end=73&share_source=abc')
  assert.equal(item.web, web)
  assert.deepEqual(item.clip, { start: 64, end: 73, tail: 0 })
  assert.deepEqual(entry(item), item)
  for (const url of [
    web + 'bad',
    'https://live.bilibili.com/1',
    web.replace('.com', '.com.example'),
    web.replace('BV', 'av'),
  ])
    assert.equal(page(url), undefined)
})
import { same } from '../desktop/site.cjs'
test('Bilibili locale redirects preserve only the same BV and part', () => {
  const web = 'https://www.bilibili.com/video/BV1xx411c7mD/?p=2'
  for (const locale of ['ja', 'en', 'zh-Hant', 'zh-CN', 'ko']) {
    const url = web.replace('/video/', '/' + locale + '/video/').replace('/?p=2', '?t=9&p=2')
    assert.equal(page(url).web, web)
    assert.equal(page(url).clip.start, 9)
    assert(same(url, web) && same(web, url))
    for (const bad of [
      url.replace('p=2', 'p=3'),
      url.replace('www.', 'wrong.'),
      url.replace('BV1', 'BV2'),
      url + '&p=1',
    ])
      assert(!same(bad, web))
  }
})
