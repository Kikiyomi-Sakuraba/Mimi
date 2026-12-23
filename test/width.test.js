import { test } from 'node:test'
import assert from 'node:assert/strict'
import { WidthMemory, placement, paneWidth, desiredWidth } from '../desktop/width.cjs'
test('limit auto width without learning the smaller pane', () => {
  const m = new WidthMemory()
  assert.equal(m.switchTo(1, 'window', 600, {}, true), undefined)
  m.switchTo(1, 'pane', 600, null, true)
  const desired = m.switchTo(3, 'pane', 600, null, true)
  assert.ok(desired > 1500)
  m.applied = 1280
  assert.equal(m.switchTo(1, 'pane', 1280, null, true), 600)
  m.applied = 600
  assert.equal(m.switchTo(2, 'pane', 480, null, true), desiredWidth(paneWidth(480, 1), 2))
})
test('remember independent sizes and leave maximized windows untouched', () => {
  const m = new WidthMemory()
  m.switchTo(2, 'remember', 1180, { 1: 480, 2: 1180, 3: 1440 }, true)
  assert.equal(m.switchTo(3, 'remember', 1020, null, true), 1440)
  m.applied = 1440
  assert.equal(m.switchTo(1, 'remember', 1920, null, false), undefined)
  assert.equal(m.switchTo(2, 'remember', 1920, null, false), undefined)
  assert.deepEqual(m.state, { 1: 480, 2: 1020, 3: 1440 })
})
test('preserve height and shift within a second display', () => {
  const a = { x: -1600, y: 100, width: 1600, height: 900 },
    r = { x: -650, y: 120, width: 600, height: 640 }
  assert.deepEqual(placement(r, a, 1000, 16), { ...r, x: -1016, width: 1016 })
  assert.deepEqual(placement(r, a, 1800, 16), { ...r, x: -1600, width: 1600 })
})
