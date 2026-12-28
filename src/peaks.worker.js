// Bundle only file-based demuxers. No remote playlists or recursive URL reads.
import {
  Input,
  BlobSource,
  UrlSource,
  AudioSampleSink,
  FLAC,
  WAVE,
  MP3,
  OGG,
  ADTS,
  MP4,
  WEBM,
  MATROSKA,
  QTFF,
} from 'mediabunny'
import { peakBins as bins } from './wave-cache.js'
self.onmessage = async ({ data: { file, url, seconds } }) => {
  let input
  try {
    const opts = { maxCacheSize: 4 * 1024 * 1024 }
    input = new Input({
      formats: [WAVE, FLAC, MP3, OGG, MP4, WEBM, MATROSKA, QTFF, ADTS],
      source: file
        ? new BlobSource(file, opts)
        : new UrlSource(url, { ...opts, parallelism: 1, getRetryDelay: () => null }),
    })
    const track = await input.getPrimaryAudioTrack()
    if (!track) throw new Error('no-audio')
    if (!(await track.canDecode())) throw new Error('codec')
    const rate = await track.getSampleRate(),
      channels = await track.getNumberOfChannels()
    const step = bins / seconds
    const peaks = [new Float32Array(bins), new Float32Array(bins)]
    let next = performance.now() + 175,
      offset,
      scale = 1e-6,
      frames = new Float32Array(0)
    const publish = (fraction, done) => self.postMessage({ peaks, scale, rate, channels, fraction, done })
    for await (const sample of new AudioSampleSink(track).samples()) {
      try {
        offset ??= sample.timestamp
        const start = (sample.timestamp - offset) * step
        const n = sample.numberOfFrames,
          dx = step / sample.sampleRate
        if (frames.length < n) frames = new Float32Array(n)
        for (let plane = 0; plane < Math.min(channels, 2); plane++) {
          sample.copyTo(frames, { format: 'f32-planar', planeIndex: plane })
          const out = peaks[plane]
          // The envelope uses the same display scale for both ears, independent of EQ and volume.
          for (let j = 0; j < n; j++) {
            const b = Math.max(0, Math.min(bins - 1, Math.floor(start + j * dx)))
            const a = Math.abs(frames[j])
            if (a > out[b]) out[b] = a
            if (a > scale) scale = a
          }
        }
        if (channels === 1) peaks[1] = peaks[0]
        if (performance.now() > next) {
          publish(Math.min(0.99, start / bins), false)
          next = performance.now() + 240
        }
      } finally {
        sample.close()
      }
    }
    if (offset === undefined) throw new Error('empty')
    publish(1, true)
  } catch (err) {
    self.postMessage({ error: String(err.message || err) })
  } finally {
    input?.dispose()
  }
}
