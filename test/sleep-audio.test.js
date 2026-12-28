import test from 'node:test'
import assert from 'node:assert/strict'
import { masterBus } from '../src/audio.js'
import { sleepAudio } from '../src/sleep-audio.js'

// Load the actual playback methods without a renderer or a companion server.
globalThis.window = { addEventListener() {} }
globalThis.matchMedia = () => ({ addEventListener() {} })
globalThis.WORKER_SOURCE = ''
const { Remote } = await import('../src/remote.js')
const { Pane } = await import('../src/pane.js')
const masterInput = { value: 80 }
globalThis.document = { querySelector: () => masterInput }
function mixer() {
  const ctx = {
    state: 'running',
    currentTime: 0,
    createGain() {
      return {
        gain: {
          value: 1,
          setTargetAtTime(value) {
            this.value = value
          },
        },
        connect(node) {
          return node
        },
      }
    },
    createDynamicsCompressor() {
      return {
        threshold: {},
        ratio: {},
        attack: {},
        knee: {},
        release: {},
        connect(node) {
          return node
        },
      }
    },
  }
  const master = masterBus(ctx)
  master.gain.value = 0.8
  const commands = []
  const p = {
    master,
    vol: 65,
    el: { hidden: false },
    track: { web: 'url' },
    audio: {
      pause() {
        this.paused = true
      },
    },
    step() {
      assert.fail('late end after expiry advanced the queue')
    },
  }
  p.remote = Object.assign(Object.create(Remote.prototype), {
    id: 'a',
    p,
    mode: 'playing',
    running: true,
    paint() {},
    bar: { matches: () => true },
    volumeHint() {},
    send(op, data) {
      commands.push([op, data?.volume])
    },
  })
  return { audio: sleepAudio(ctx, master, [p]), p, master, commands }
}

test('timer volume is independent of user settings and rate limits browser updates', () => {
  const { audio, master, p, commands } = mixer()
  audio.level(0.5)
  assert.equal(master.sleepGain.value, 0.5)
  assert.deepEqual(commands, [['volume', 0.26]])
  for (let i = 0; i < 100; i++) audio.level(0.5 - i * 0.001)
  assert.equal(commands.length, 1)
  p.vol = 50
  p.remote.sendVolume()
  assert.ok(Math.abs(commands.at(-1)[1] - 0.4 * master.sleepLevel) < 1e-8)
  audio.resume()
  assert.equal(master.sleepGain.value, 1)
  assert.equal(master.gain.value, 0.8)
  assert.equal(p.vol, 50)
  assert.equal(commands.at(-1)[1], 0.4)
})

test('expiry blocks late playback and delayed ends until explicit play', async () => {
  const { audio, p, commands } = mixer()
  p.pendingPlay = p.deferred = true
  audio.level(0)
  const done = audio.expire()
  audio.resume()
  assert.equal(p.pendingPlay || p.deferred, false)
  assert.equal(p.audio.paused, true)
  assert.equal(p.remote.volume(), 0)
  assert.equal(commands.at(-1)[0], 'pause')
  p.remote.nextPause = 0
  p.remote.receive({ id: 'a', state: 'playing' })
  assert.equal(commands.filter(([cmd]) => cmd === 'pause').length, 2)
  assert.equal(p.remote.running, false)
  p.remote.receive({ id: 'a', state: 'ended' })
  assert.equal(await done, true)
  assert.equal(p.remote.volume(), 0.52)
  assert.equal(p.sleepPaused, true)
  let played = false
  p.remote.play = () => {
    played = true
  }
  Pane.prototype.play.call(p)
  assert.equal(played, true)
  assert.equal(p.sleepPaused, false)
})
test('sleep cancels deferred local playback even while a remote tab closes', async () => {
  const { audio, p } = mixer()
  p.deferred = true
  p.q = [{}, {}]
  p.i = 0
  p.track = {}
  p.remote.barrier = Promise.resolve(true)
  assert.equal(await audio.expire(), true)
  assert.equal(p.deferred, false)
  Pane.prototype.step.call(p, 1, true)
  assert.equal(p.i, 0)
})

test('a browser pause acknowledgement restores the latest master and pane values', async () => {
  const { audio, p, commands } = mixer()
  audio.level(0)
  const done = audio.expire()
  audio.resume()
  p.vol = 25
  p.remote.sendVolume()
  assert.equal(commands.at(-1)[1], 0)
  p.remote.receive({ id: 'a', state: 'paused', duration: 0, current: 11 })
  assert.equal(await done, true)
  assert.deepEqual(commands.at(-1), ['volume', 0.2])
  assert.equal(p.remote.currentTime, 11)
})

test('a missing browser connection is not counted as a confirmed stop', async (t) => {
  const { audio, p } = mixer()
  const warning = {}
  t.mock.method(document, 'querySelector', () => warning)
  t.mock.method(globalThis, 'setTimeout', () => 0)
  p.remote.status()
  assert.equal(await audio.expire(), false)
  assert.match(warning.textContent, /ブラウザー/)
})

test('loading tabs stay muted across a stale pause and delayed browser autoplay', async (t) => {
  const { audio, p, commands } = mixer()
  let now = 0
  t.mock.method(performance, 'now', () => now)
  p.remote.mode = 'loading'
  audio.level(0)
  const done = audio.expire()
  audio.resume()
  const report = (state) => p.remote.receive({ id: 'a', state, current: 0, duration: 0 })
  report('paused')
  now = 600
  report('playing')
  assert.equal(p.remote.volume(), 0)
  assert.deepEqual(commands.at(-1), ['pause', undefined])
  now = 900
  report('paused')
  assert.equal(p.remote.volume(), 0)
  now = 1800
  report('paused')
  assert.equal(await done, true)
  assert.equal(p.remote.volume(), 0.52)
  report('playing')
  assert.equal(p.remote.running, true)
  assert.equal(p.sleepPaused, false)
})
