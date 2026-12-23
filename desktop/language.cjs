const languages = ['ja', 'en', 'zh-CN', 'zh-TW', 'ko']
function resolveLang(choice, system = 'ja') {
  if (languages.includes(choice)) return choice
  const tags = String(system).toLowerCase().split(/[-_]/)
  if (tags[0] === 'zh') {
    if (tags.includes('hans')) return 'zh-CN'
    return tags.some((t) => ['hant', 'tw', 'hk', 'mo'].includes(t)) ? 'zh-TW' : 'zh-CN'
  }
  return languages.includes(tags[0]) ? tags[0] : 'en'
}
function translator(messages, lang) {
  const index = languages.indexOf(lang) - 1
  return (key) => (index >= 0 && Object.hasOwn(messages, key) ? (messages[key][index] ?? key) : key)
}
module.exports = { resolveLang, translator }
