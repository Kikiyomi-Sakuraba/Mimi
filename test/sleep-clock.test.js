import test from 'node:test'
import assert from 'node:assert/strict'
import { sleepClock, sleepPresets } from '../src/sleep-clock.js'

function fixture(t) {
  let ms = 10000
  const events = []
  const timer = sleepClock({
    now: () => ms,
    level: (v) => events.push(['level', v]),
    stop: () => events.push('stop'),
    reset: () => events.push('reset'),
    change: (time) => events.push(['deadline', time]),
    render: (s) => events.push(s ? s.seconds : 'idle'),
  })
  t.after(() => timer.cancel())
  return {
    timer,
    events,
    advance(n) {
      ms += n
      timer.check()
    },
  }
}
test('timer accepts whole minutes only and limits the fade to the session', (t) => {
  const { timer, events } = fixture(t)
  for (const pair of [
    [0, 0],
    [0.1, 0],
    [721, 30],
    [1, 61],
    [2, -1],
    [10, 301],
    [NaN, 0],
  ])
    assert.equal(timer.start(...pair), false)
  assert.deepEqual(events, [])
  assert.equal(timer.start(720, 0), true)
  assert.equal(events.at(-1), 43200)
})
test('deadline survives suspension, triggers once and clears the temporary level', (t) => {
  const { timer, events, advance } = fixture(t)
  timer.start(5, 30)
  advance(285000)
  assert.deepEqual(events.slice(-2), [['level', 0.5], 15])
  advance(900000)
  assert.equal(timer.deadline, 0)
  assert.deepEqual(events.slice(-5), [['deadline', 0], 'idle', ['level', 0], 'stop', 'reset'])
  advance(5000)
  timer.extend()
  assert.equal(events.filter((e) => e === 'stop').length, 1)
})
test('extension during fade restores volume and cancellation never pauses', (t) => {
  const { timer, events, advance } = fixture(t)
  timer.start(1, 10)
  advance(55000)
  timer.extend()
  assert.deepEqual(events.slice(-3), [['deadline', 670000], ['level', 1], 605])
  timer.cancel()
  advance(999999)
  assert.equal(timer.deadline, 0)
  assert.equal(events.includes('stop'), false)
  assert.equal(events.at(-1), 'reset')
})
test('no early change when fade disabled', (t) => {
  const { timer, events, advance } = fixture(t)
  timer.start(1, 0)
  advance(59999)
  assert.deepEqual(events, [['deadline', 70000], 60, 1])
  advance(1)
  assert.equal(events.at(-2), 'stop')
})

test('sleep presets migrate the last duration and keep five editable slots', () => {
  assert.deepEqual(sleepPresets({}), { minutes: [15, 30, 45, 60, 90], selected: 1 })
  assert.deepEqual(sleepPresets({ sleepMinutes: 45 }), { minutes: [15, 30, 45, 60, 90], selected: 2 })
  assert.deepEqual(sleepPresets({ sleepMinutes: 17 }), { minutes: [15, 30, 45, 60, 17], selected: 4 })
  assert.deepEqual(sleepPresets({ sleepMinutes: 1440 }), { minutes: [15, 30, 45, 60, 720], selected: 4 })
})
test('preset selection persists by slot and invalid entries recover independently', () => {
  const prefs = { sleepPresets: [17, 0, 17, 4.5, 721], sleepPresetIndex: 2 }
  const restored = sleepPresets(prefs)
  assert.deepEqual(restored, { minutes: [17, 30, 17, 60, 90], selected: 2 })
  restored.minutes[2] = 5
  assert.equal(prefs.sleepPresets[2], 17)
})
