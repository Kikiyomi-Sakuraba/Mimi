import test from 'node:test'
import assert from 'node:assert/strict'
import locale from '../desktop/language.cjs'
import messages from '../desktop/locales.json' with { type: 'json' }
import { readFileSync, readdirSync } from 'node:fs'
test('System languages and overrides', () => {
  for (const [system, expected] of Object.entries({
    'ja-JP': 'ja',
    'en-GB': 'en',
    de: 'en',
    zh: 'zh-CN',
    'zh-Hans': 'zh-CN',
    'zh-HK': 'zh-TW',
    zh_Hant_TW: 'zh-TW',
    'ko-KR': 'ko',
  })) {
    assert.equal(locale.resolveLang('system', system), expected)
    assert.equal(locale.resolveLang('ja', system), 'ja')
  }
})
test('All UI messages are available for each supported language', () => {
  for (const [key, values] of Object.entries(messages)) {
    assert.equal(values.length, 4)
    assert(
      values.every((s) => typeof s === 'string' && s.trim()),
      key,
    )
  }
  for (const root of ['src', 'desktop'])
    for (const name of readdirSync(root).filter((x) => /\.c?js$/.test(x))) {
      for (const match of readFileSync(root + '/' + name, 'utf8').matchAll(
        /\btr\(\s*(['"])([^'"]+)\1\s*\)/g,
      )) {
        const key = match[2].replaceAll('\\n', '\n')
        assert(Object.hasOwn(messages, key), name + ' ' + key)
      }
    }
})
