import test from 'node:test'
import assert from 'node:assert/strict'
import { resolveObjectURL } from 'node:buffer'
import { demo } from '../src/demo.js'
import { peakBins, waveCache } from '../src/wave-cache.js'

test('visible demos share one WAV and display its exact stereo peaks without a decoder', async () => {
  const first = demo(0)
  const other = demo(0)
  assert.equal(first.url, other.url)
  assert.equal(first.wave, other.wave)
  first.release()
  const audio = resolveObjectURL(other.url)
  const bytes = new DataView(await audio.arrayBuffer())
  assert.equal(audio.size, 44 + 36 * 16000 * 4)
  assert.equal(other.wave.rate, 16000)
  assert.equal(other.wave.channels, 2)
  let scale = 0
  for (const [channel, peaks] of other.wave.peaks.entries()) {
    assert.equal(peaks.length, peakBins)
    for (let bin = 0; bin < peakBins; bin++) {
      const start = Math.ceil((bin * 36 * 16000) / peakBins)
      const end = Math.ceil(((bin + 1) * 36 * 16000) / peakBins)
      let peak = 0
      for (let j = start; j < end; j++)
        peak = Math.max(peak, Math.abs(bytes.getInt16(44 + j * 4 + 2 * channel, true)) / 32768)
      assert.equal(peaks[bin], peak)
      scale = Math.max(scale, peak)
    }
  }
  assert.equal(other.wave.scale, scale)
  other.release()
  assert.equal(resolveObjectURL(other.url), undefined)
})

test('waveforms are shared by edits and duplicates but invalidated on metadata changes', () => {
  const cache = waveCache()
  const file = { id: 'a', size: 4100, mtime: 1700, name: 'file.flac' }
  cache.put(file, { done: false })
  assert.equal(cache.get(file), undefined)
  const data = { done: true }
  cache.put(file, data)
  assert.equal(cache.get({ ...file, alias: 'clip', clip: { start: 6, end: 12 } }), data)
  for (const changes of [{ mtime: 1701 }, { size: 4101 }, { id: 'b' }, { size: undefined }])
    assert.equal(cache.get({ ...file, ...changes }), undefined)
  const browser = { file: { name: 'track.wav', lastModified: 200, size: 800 } }
  cache.put(browser, data)
  assert.equal(cache.get({ ...browser }), data)
  assert.equal(cache.get({ file: { ...browser.file } }), undefined)
})

test('the least recently used waveform is evicted even if its track stays in the queue', () => {
  const cache = waveCache()
  const tracks = Array.from({ length: 129 }, (_, i) => ({ id: String(i), size: 100, mtime: 1 }))
  for (const t of tracks.slice(0, 128)) cache.put(t, { done: true, id: t.id })
  assert.equal(cache.get(tracks[0]).id, '0')
  cache.put(tracks[128], { done: true })
  assert.equal(cache.get(tracks[1]), undefined)
  assert.equal(cache.get(tracks[0]).id, '0')
  assert.equal(cache.get(tracks[2]).id, '2')
})
