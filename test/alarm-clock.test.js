import test from 'node:test'
import assert from 'node:assert/strict'
import { alarmClock, alarmPresets, nextAlarm } from '../src/alarm-clock.js'

test('clock mode schedules the next local occurrence, with relative hours limited to twelve', () => {
  const now = new Date(2026, 11, 31, 23, 59, 2).getTime()
  assert.equal(nextAlarm(now, 'time', '00:05'), new Date(2027, 0, 1, 0, 5).getTime())
  assert.equal(nextAlarm(now, 'delay', 720), now + 43200000)
  assert.equal(nextAlarm(now, 'delay', 1), now + 60000)
  for (const t of ['24:00', '7:60', '10:75', null]) assert.equal(nextAlarm(now, 'time', t), null)
  for (const m of [721, 0.5, 0, -1, NaN]) assert.equal(nextAlarm(now, 'delay', m), null)
})

test('alarm choices migrate recent values and retain edits and selected positions, including duplicates', () => {
  assert.deepEqual(alarmPresets({}, 'time'), {
    values: ['07:00', '07:30', '08:00', '08:30', '09:00'],
    index: 0,
  })
  assert.deepEqual(alarmPresets({ times: ['03:12', '07:00', '07:30'], time: '07:30' }, 'time'), {
    values: ['03:12', '07:00', '07:30', '08:30', '09:00'],
    index: 2,
  })
  assert.deepEqual(alarmPresets({ delays: [42, 25, 15], delay: 7 }, 'delay'), {
    values: [42, 25, 15, 7, 180],
    index: 3,
  })
  const delays = [720, 30, 1, 30, 61]
  assert.deepEqual(alarmPresets({ delays, delayIndex: 3 }, 'delay'), { values: delays, index: 3 })
  assert.deepEqual(alarmPresets({ delays: [5, 0, '8', 90, 721], delayIndex: 5 }, 'delay'), {
    values: [5, 60, 90, 90, 180],
    index: 0,
  })
})

test('timer fires once on wake, snoozes and stops even with focus changes', (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] })
  let now = 1000
  const events = []
  const clock = alarmClock({
    now: () => now,
    changed: () => {},
    fire: () => events.push('ring'),
    silence: () => events.push('stop'),
  })
  assert.equal(clock.arm(now - 100), false)
  clock.arm(now + 60000)
  clock.arm(now + 240000)
  now += 70000
  clock.check()
  assert.deepEqual(events, [])
  now += 300000
  clock.check()
  clock.check()
  assert.deepEqual(events, ['ring'])
  clock.snooze()
  assert.equal(clock.deadline, now + 300000)
  now += 300000
  clock.check()
  clock.check()
  t.mock.timers.tick(600001)
  assert.deepEqual(events, ['ring', 'stop', 'ring', 'stop'])
  assert.equal(clock.deadline, 0)
  clock.arm(now + 200)
  clock.stop()
  now += 1000
  clock.check()
  assert.equal(events.length, 4)
})
