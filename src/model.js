import { tr } from './i18n.js'
export const frequencies = [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000]
export const flat = () => ({ on: false, gains: frequencies.map(() => 0) })
export const presets = [
  [tr('フラット'), flat().gains],
  [tr('囁きを明瞭に'), [-1, -1, -1, -1.5, -1, 0, 1, 0.5, 0, 0]],
  [tr('サ行をやわらかく'), [0, 0, 0, 0, 0, 0, 0, -1, -2.5, -0.5]],
  [tr('耳かきを穏やかに'), [0, 0, 0, 0, 0, 0, -0.5, -2, -1.5, -1]],
  [tr('低い振動を抑える'), [-5, -4, -1, 0, 0, 0, 0, 0, 0, 0]],
  [tr('おやすみ'), [-1, -0.5, 0, 0, 0, 0, -1, -1.5, -2, -2.5]],
]
export function safeEQ(eq) {
  if (
    !Array.isArray(eq?.gains) ||
    eq.gains.length !== frequencies.length ||
    !eq.gains.every(Number.isFinite)
  )
    return flat()
  return {
    on: eq.on === true,
    gains: eq.gains.map((n) => Math.round(Math.max(-6, Math.min(n, 6)) * 2) / 2),
  }
}
export function matrix(flip, mono) {
  // L→L, L→R, R→L, R→R
  return mono ? [0.5, 0.5, 0.5, 0.5] : flip ? [0, 1, 1, 0] : [1, 0, 0, 1]
}
export const loops = [tr('ループなし'), tr('単一ループ'), tr('リストループ')]
export function nextIndex(i, n, loop, dir = 1, auto = false) {
  if (!n) return -1
  if (auto && loop === 1) return i
  if (auto && loop === 0 && i === n - 1) return -1
  return (i + dir + n) % n
}
// Keep the current source and the already-heard part of the queue.
export function shuffleTail(q, i, random = Math.random) {
  for (let k = q.length - 1; k > i + 1; k--) {
    const j = i + 1 + Math.floor(random() * (k - i))
    ;[q[k], q[j]] = [q[j], q[k]]
  }
}
export function trackKey(t) {
  if (!t) return ''
  if (t.sample) return 'demo-' + t.art
  return JSON.stringify([t.id || t.name, t.size ?? t.file?.size, t.mtime ?? t.file?.lastModified])
}

export const bound = (n, a, b, fallback = 0) =>
  Number.isFinite(n) ? Math.max(a, Math.min(b, n)) : fallback
export function unpackSet({ mix, q }) {
  if (!Array.isArray(mix) || !mix.length || mix.length > 3 || !Array.isArray(q))
    throw Error('Invalid set')
  let cursor = 0
  const entries = mix.map((m) => {
    if (!Number.isInteger(m.length) || m.length < 0 || cursor + m.length > q.length)
      throw Error('Invalid queue')
    const tracks = q.slice(cursor, cursor + m.length)
    cursor += m.length
    return {
      q: tracks,
      i: tracks.length ? Math.floor(bound(m.i, 0, tracks.length - 1)) : -1,
      time: bound(m.time, 0, Number.MAX_SAFE_INTEGER),
      vol: Math.round(bound(m.vol, 0, 100, 35)),
      balance: 20 * Math.round(bound(m.balance, -100, 100) / 20),
      flip: m.flip === true,
      mono: m.mono === true,
      loop: [0, 1, 2].includes(m.loop) ? m.loop : 0,
      eq: safeEQ(m.eq),
      base: safeEQ(m.base),
      playing: m.playing === true,
    }
  })
  if (cursor !== q.length) throw Error('Invalid set')
  return entries
}
