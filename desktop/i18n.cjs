const { resolveLang, translator } = require('./language.cjs')
const messages = require('./locales.json')
let translate = (key) => key
function setLanguage(choice, system) {
  const lang = resolveLang(choice, system)
  translate = translator(messages, lang)
  return lang
}
module.exports = { tr: (key) => translate(key), setLanguage }
