import test from 'node:test'
import assert from 'node:assert/strict'
import releases from '../desktop/releases.cjs'
test('Updates respect channel, version order, draft and malformed tags', () => {
  const rows = [
    { tag_name: 'v1.0.0', draft: true },
    { tag_name: 'v2.0.0-beta' },
    { tag_name: 'v0.9.0' },
    { tag_name: 'v0.10.0', prerelease: true, body: 'notes' },
  ]
  assert.equal(releases.select(rows, '0.7.0', false).version, '0.9.0')
  assert.equal(releases.select(rows, '0.7.0', true).notes, 'notes')
  assert.equal(releases.select(rows, '0.10.0', true), null)
  assert.equal(releases.select([], '0.7.0', false), null)
})
