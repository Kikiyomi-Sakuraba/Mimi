import { tr } from './i18n.js'
import { peakBins } from './wave-cache.js'
export const titles = [
  tr('夜の雨音'),
  tr('遠くの波音'),
  tr('焚き火のそばで'),
  tr('木々のざわめき'),
  tr('深海のゆらぎ'),
  tr('静かな小川'),
  tr('夜更けの風'),
  tr('まどろみの音'),
]
let seq = 0
export function art(i) {
  let key = ++seq
  let [a, b, c] = [
    '191e4c af98e7 393960',
    '484590 ffa38b 473871',
    '32203b ff8949 532533',
    '142b39 8abe87 13433d',
    '073043 47c5be 105167',
    '243e66 97dcee 274766',
    '211934 b975a0 352842',
    '523684 f7bed3 63437b',
  ][i % 8].split(' ')
  let s =
    '<svg class="cover" viewBox="0 0 80 80"><defs><linearGradient id="g' +
    key +
    '" x2="0" y2="1"><stop stop-color="#' +
    a +
    '"/><stop offset="1" stop-color="#' +
    b +
    '"/></linearGradient></defs><rect width="80" height="80" fill="url(#g' +
    key +
    ')"/><circle cx="51" cy="28" r="10" fill="#fffad9"/>'
  for (let j = 0; j < 23; j++)
    s += '<circle cx="' + ((j * 37) % 80) + '" cy="' + ((j * j * 7) % 42) + '" r=".68" fill="white"/>'
  for (let j = 0; j < 3; j++)
    s +=
      '<path fill="#' +
      (j == 2 ? a : c) +
      '" opacity="' +
      (0.48 + j * 0.23) +
      '" d="M0 ' +
      (38 + j * 10) +
      'q15 ' +
      (j * 14 - 20) +
      ' 40 3t40 -5V80H0Z"/>'
  if ([0, 3, 6].includes(i))
    for (let x of [3, 12, 21, 68, 78])
      s +=
        '<path transform="translate(' +
        x +
        ' ' +
        ((x * 7) % 23) +
        ')" d="M0 14l-6 20h3l-6 15h4l-7 15h24L5 49h4L3 34h3Z" fill="#' +
        a +
        '"/>'
  if (i == 2)
    s +=
      '<path fill="orange" d="M40 70Q21 68 40 33Q65 69 40 70"/><path fill="#fff393" d="M40 70Q31 67 41 50Q52 68 40 70"/>'
  return s + '</svg>'
}

// Active panes share one URL per demo. Neither the queue nor its edit history
// retains generated WAVs after the last pane switches to another track.
const active = new Map()
export function demo(i) {
  if (!active.has(i)) active.set(i, render(i))
  const item = active.get(i)
  item.users++
  return {
    url: item.url,
    wave: item.wave,
    release() {
      if (--item.users > 0) return
      URL.revokeObjectURL(item.url)
      active.delete(i)
    },
  }
}

function render(i) {
  let rate = 16000,
    n = rate * (36 + i * 4),
    buf = new ArrayBuffer(44 + n * 4),
    v = new DataView(buf)
  for (let [p, s] of [
    [0, 'RIFF'],
    [8, 'WAVEfmt '],
    [36, 'data'],
  ])
    for (let c of s) v.setUint8(p++, c.charCodeAt())
  for (let [p, x] of [
    [4, 36 + n * 4],
    [16, 16],
    [24, rate],
    [28, rate * 4],
    [40, n * 4],
  ])
    v.setUint32(p, x, true)
  for (let [p, x] of [
    [20, 1],
    [22, 2],
    [32, 4],
    [34, 16],
  ])
    v.setUint16(p, x, true)
  // Keep the generator state as a signed int32. Only its normalized output needs an unsigned value.
  let seed = i + 47,
    rand = () => ((seed = Math.imul(seed, 16807)) >>> 0) / 2147483648 - 1,
    sin = Math.sin
  // Accumulate the display peaks directly from PCM instead of starting a
  // decoder and waveform worker for audio that was just synthesized here.
  const peaks = [new Float32Array(peakBins), new Float32Array(peakBins)]
  const f = [0.43, 0.07, 0.18, 0.12, 0.025, 0.28, 0.042, 0.01][i]
  const gain = Math.sqrt(f)
  let scale = 1e-6
  for (let k = 0; k < 2; k++) {
    let low = 0,
      hit = 0,
      e = 0
    for (let j = 0; j < n; j++) {
      let t = j / rate,
        r = rand()
      low += f * (r - low)
      if (rand() > 0.9993) hit = rand()
      hit *= 0.992
      if (j % 160 == 0)
        e =
          (0.59 + 0.29 * sin(t * (0.64 + i * 0.07) + k * 0.6) + 0.12 * sin(t * 2.7 + i)) *
          (0.78 + 0.22 * sin(t * 0.39 + k)) *
          Math.min(1, (n - j) / 4000, j / 3000)
      let y = (low * 0.16) / gain + hit * (i == 2 ? r * 0.68 : i == 5 ? sin(t * 3200) * 0.24 : 0)
      if (i == 7) y += 0.12 * sin(t * 690) + 0.09 * sin(t * (1036 + k))
      const pcm = Math.trunc(Math.max(-1, Math.min(1, e * y)) * 32000)
      v.setInt16(44 + j * 4 + k * 2, pcm, true)
      const bin = Math.floor((j * peakBins) / n)
      const amplitude = Math.abs(pcm) / 32768
      if (amplitude > peaks[k][bin]) peaks[k][bin] = amplitude
      if (amplitude > scale) scale = amplitude
    }
  }
  return {
    url: URL.createObjectURL(new Blob([buf], { type: 'audio/wav' })),
    wave: { peaks, rate, scale, channels: 2, done: true },
    users: 0,
  }
}
