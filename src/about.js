import { tr } from './i18n.js'
import { msg } from './ui.js'
import { version } from '../package.json'
const call = window.mimi?.about
let latest
const label = () =>
  tr('更新があります') + ' · Mimi ' + latest.version + (latest.preview ? ' · Preview' : '')
export async function autoCheck() {
  if (!call) return
  try {
    const result = await call('check', true)
    if (result?.latest) {
      latest = result.latest
      msg(label())
      document.querySelector('#settings').classList.add('hasUpdate')
    }
  } catch {}
}
export const footer = call
  ? `<button class="aboutLink" data-tab="info">ⓘ　Mimi ${version}</button>`
  : `<small>Mimi ${version}</small>`
export function aboutUI() {
  if (!call) return ''
  const links = {
    site: tr('公式サイト'),
    repo: 'GitHub',
    issues: tr('不具合報告・要望'),
    guide: tr('操作ガイド'),
    browser: tr('ブラウザー連携ガイド'),
    history: tr('更新履歴'),
    license: 'MPL 2.0',
    credits: tr('第三者ライセンス'),
    privacy: tr('プライバシーポリシー'),
  }
  return `<div data-page="info" hidden>
 <h4>Mimi　${version} · Preview</h4>
 <div class="infoGrid"><button class="primary check">${tr('更新を確認')}</button><button class="boxed" data-open="releases">${tr('ダウンロードページ')} ↗</button></div>
 <p class="releaseText" role="status"></p>
 <label class="prefRow"><span class="grow">${tr('起動時に更新を確認')}<small>${tr('GitHubに接続します。自動確認は24時間に1回まで。')}</small></span><input id="autoCheck" type="checkbox" role="switch"></label>
 <label class="prefRow"><span class="grow">${tr('試用版も含める')}</span><input id="preCheck" type="checkbox" role="switch"></label>
 <div class="infoGrid">${Object.entries(links)
   .map(
     ([k, v]) =>
       `<button class="boxed" data-open="${k}">${v}${['site', 'repo', 'issues', 'privacy'].includes(k) ? ' ↗' : ''}</button>`,
   )
   .join('')}<button class="boxed envCopy">${tr('環境情報をコピー')}</button></div>
 <p class="dim">© 2026 Kikiyomi-Sakuraba</p></div>`
}
export async function bindInfo(r, note) {
  if (!call) return
  const auto = r('#autoCheck'),
    pre = r('#preCheck'),
    check = r('.check'),
    status = r('.releaseText')
  const error = () => note(tr('操作に失敗しました'))
  const display = () => {
    status.textContent = latest ? label() + '\n' + latest.notes : ''
  }
  display()
  for (const b of r('[data-page=info]').querySelectorAll('[data-open]'))
    b.onclick = () =>
      call('open', b.dataset.open)
        .then((e) => {
          if (e) error()
        })
        .catch(error)
  r('.envCopy').onclick = () =>
    call('copy')
      .then(() => note(tr('コピーしました')))
      .catch(error)
  const prefs = await call('prefs')
  auto.checked = prefs.auto
  pre.checked = prefs.preview
  auto.onchange = pre.onchange = async () => {
    auto.disabled = pre.disabled = true
    try {
      await call('save', { auto: auto.checked, preview: pre.checked })
      if (!pre.checked && latest?.preview) {
        latest = null
        display()
      }
      note(tr('保存しました'))
    } catch {
      error()
    } finally {
      auto.disabled = pre.disabled = false
    }
  }
  check.onclick = async () => {
    check.disabled = true
    status.textContent = '…'
    try {
      const result = await call('check', false)
      if (!result) throw Error()
      latest = result.latest
      display()
      if (!latest) status.textContent = tr('対象の更新はありません')
      document.querySelector('#settings').classList.toggle('hasUpdate', !!latest)
    } catch {
      status.textContent = tr('更新を確認できません。時間をおいて再試行してください。')
    } finally {
      check.disabled = false
    }
  }
}
