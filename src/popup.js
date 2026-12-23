import { resolveLang, translator } from '../desktop/language.cjs'
const lang = resolveLang('system', browser.i18n?.getUILanguage() || navigator.language)
const tr = translator(POPUP_MESSAGES, lang)
document.documentElement.lang = lang
for (const el of document.querySelectorAll('p,button,summary')) el.textContent = tr(el.textContent)
for (const attr of ['placeholder', 'aria-label']) {
  const field = document.querySelector('input')
  field.setAttribute(attr, tr(field.getAttribute(attr)))
}
const form = document.querySelector('form'),
  input = document.querySelector('input'),
  button = document.querySelector('button')
let connected = false,
  lastAction = 0
async function update(request) {
  if (request.code || request.disconnect) lastAction = Date.now()
  button.disabled = true
  const result = await browser.runtime.sendMessage(request)
  button.disabled = false
  connected = result === '接続済み'
  input.hidden = input.disabled = connected
  button.textContent = tr(connected ? 'ペアリング解除' : '接続')
  document.querySelector('#forget').hidden = result !== '自動再接続待ち'
  document.querySelector('#status').textContent = tr(result)
}
form.onsubmit = (e) => {
  e.preventDefault()
  update(connected ? { disconnect: true } : { code: input.value.trim() })
  input.value = ''
}
update({})

document.querySelector('#forget').onclick = () => update({ disconnect: true })
setInterval(() => {
  if (!button.disabled && !input.value && Date.now() - lastAction > 4000) update({})
}, 2000)
const labels = {
  off: tr('オフ'),
  ok: tr('画像を取得しました'),
  pending: tr('確認中'),
  host: tr('未対応の画像配信先'),
  size: tr('画像サイズ超過'),
  format: tr('画像形式エラー'),
  none: tr('画像候補なし'),
  network: tr('通信または転送エラー'),
}
const details = document.querySelector('details')
async function diagnose() {
  if (!details.open) return
  const rows = await browser.runtime.sendMessage({ diagnostics: true })
  document.querySelector('#art').textContent = rows.length
    ? rows
        .map(([pane, status]) => tr('ペイン') + ' ' + pane + ' · ' + (labels[status] || status))
        .join('\n')
    : tr('連携中の動画はありません')
}
details.ontoggle = diagnose
setInterval(diagnose, 2000)
