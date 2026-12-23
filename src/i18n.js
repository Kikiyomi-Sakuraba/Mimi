import localization from '../desktop/i18n.cjs'
const { tr, setLanguage } = localization
if (typeof window !== 'undefined') {
  let choice = window.mimi?.language
  if (!choice) {
    try {
      choice = JSON.parse(localStorage.getItem('mimi.prefs.v1') || '{}').language
    } catch {}
  }
  const root = document.documentElement
  root.lang = setLanguage(choice, navigator.language)
  root.style.setProperty('--photoDropText', JSON.stringify(tr('背景画像に設定')))
  for (const attr of ['title', 'aria-label']) {
    for (const el of document.querySelectorAll('header [' + attr + ']'))
      el.setAttribute(attr, tr(el.getAttribute(attr)))
  }
}
export { tr }
