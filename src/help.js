import { version } from '../package.json'
import { tr } from './i18n.js'
import { btn, esc, icon } from './ui.js'

const click = tr('クリック')
const clock = [
  [tr('時間表示をクリック'), tr('経過時間と残り時間を切り替える')],
  [['Shift', tr('時間表示をクリック')], tr('全ペインの時間表示を揃える')],
]
const sections = [
  [
    tr('共通'),
    'layers',
    [
      [['F1'], tr('このヘルプを開く')],
      ...(window.mimi
        ? [
            [['Ctrl', 'O'], tr('最後に操作したペインにファイルを追加')],
            [['Ctrl', ','], tr('設定を開く')],
            [['Ctrl', 'M'], tr('ミニプレーヤーと通常表示を切り替える')],
          ]
        : []),
      [['Space'], tr('一括再生・一時停止（背景にフォーカス時）')],
      [tr('月のボタン'), tr('スリープタイマーを設定・延長・解除')],
      [[tr('ダブルクリック'), '/', tr('鉛筆ボタン'), '/', 'F2'], tr('スリープタイマー・目覚ましの候補を編集')],
      [tr('時計のボタン'), tr('時刻または今からの時間で目覚ましを設定')],
      [['Esc'], tr('鳴っている目覚ましを止める')],
      ...(window.mimi?.repair
        ? [
            [
              [tr('設定'), tr('データ'), tr('参照切れを確認')].join(' → '),
              tr('見つからない音源をまとめて再指定'),
            ],
          ]
        : []),
    ],
  ],
  [
    tr('再生キュー'),
    'list',
    [
      [click, tr('行を選択')],
      [[tr('ダブルクリック'), '/', 'Enter'], tr('再生・一時停止')],
      [[tr('右クリック'), '/', 'Shift', 'F10'], tr('選択項目のメニューを開く')],
      [['Ctrl', click], tr('選択に追加・解除')],
      [['Shift', click], tr('連続する行を選択')],
      [tr('行番号をドラッグ'), tr('連続する行を選択')],
      [tr('曲名をドラッグ'), tr('並べ替え・別ペインへ移動')],
      [['Ctrl', tr('ドロップ')], tr('項目をコピー')],
      [['Ctrl', 'A'], tr('このキューを全選択')],
      [['Esc'], tr('選択を解除')],
      [['Delete'], tr('キューから外す（ファイルは保持）')],
      [['Ctrl', 'Z'], tr('移動・コピー・削除を取り消す')],
      ...(window.mimi ? [[['Ctrl', 'V'], tr('動画のリンクをペインに追加')]] : []),
    ],
  ],
  [
    tr('再生と波形'),
    'sound',
    [
      ...clock,
      [tr('波形をドラッグ'), tr('再生位置を変更')],
      [['←', '/', '→'], tr('波形上で5秒戻る・進む')],
      [['Home', '/', 'End'], tr('波形上で先頭・末尾へ移動')],
      [['Shift', click], tr('波形上で再生開始位置を指定')],
      [['Alt', click], tr('波形上で再生終了位置を指定')],
      [tr('鉛筆ボタン'), tr('表示名・再生範囲を編集')],
      [tr('EQのつまみをダブルクリック'), tr('その帯域を0 dBに戻す')],
    ],
  ],
  [
    tr('ミニプレーヤー'),
    'mini',
    [
      ...(window.mimi ? [[tr('曲名・番号をドラッグ'), tr('ウィンドウを移動')]] : []),
      ...(window.mimi ? [[['Ctrl', 'M'], tr('ミニプレーヤーと通常表示を切り替える')]] : []),
      [tr('月のボタン'), tr('残り時間を確認・通常画面で変更')],
      [tr('時計のボタン'), tr('目覚まし')],
      [tr('バーをドラッグ'), tr('再生位置を変更')],
      [tr('音量をクリック'), tr('音量スライダーを開く')],
      [tr('音量の上でホイール'), tr('音量を1ずつ調整')],
      [['Shift', tr('ホイール')], tr('音量を5ずつ調整')],
      ...clock,
      [['Esc'], tr('スライダーを閉じる・通常表示に戻す')],
    ],
  ],
  ...(window.mimi?.about ? [[tr('Mimiについて'), 'screen']] : []),
]
function gesture(value) {
  if (!Array.isArray(value)) return esc(value)
  return value
    .map((s, i) =>
      s === '/'
        ? ' / '
        : (i && value[i - 1] !== '/' ? ' + ' : '') +
          (/^(?:Ctrl|Shift|F(?:1|2|10)|Alt|Enter|Esc|Delete|Space|Home|End|[A-Z←→,])$/.test(s)
            ? '<kbd>' + esc(s) + '</kbd>'
            : esc(s)),
    )
    .join('')
}

// Use the desktop allowlist for all external and bundled resources.
export function resourceLinks(includeDownloads = false) {
  const link = (id, label, external = false) =>
    `<button class="boxed" data-open="${id}">${esc(label)}${external ? ' ↗' : ''}</button>`
  return `<div class="infoGrid">
    ${link('site', tr('公式サイト'), true)}
    ${link('repo', 'GitHub', true)}
    ${includeDownloads ? link('releases', tr('ダウンロードページ'), true) : ''}
    ${link('issues', tr('不具合報告・要望'), true)}
    ${link('guide', 'README.txt (JA)')}
    ${link('history', tr('更新履歴'))}
    ${link('privacy', tr('プライバシーポリシー'), true)}
  </div>
  <h4>Mimi Companion</h4>
  <div class="infoGrid">
    ${link('firefox', tr('Firefox 版を入手'), true)}
    ${link('chrome', tr('Chrome で掲載状況を確認'), true)}
    ${link('browser', tr('ブラウザー連携ガイド'))}
  </div>
  <p class="dim">${esc(tr('音が出ないときは、連携ガイドで自動再生の設定を確認してください。'))}</p>
  <h4>${esc(tr('ライセンス'))}</h4>
  <div class="infoGrid">
    ${link('license', 'MPL 2.0')}
    ${link('credits', tr('第三者ライセンス'))}
  </div>
  <p class="dim">© 2026 Kikiyomi-Sakuraba</p>`
}

export function bindResources(root, error) {
  for (const b of root.querySelectorAll('[data-open]'))
    b.onclick = async () => {
      try {
        if (await window.mimi.about('open', b.dataset.open)) error()
      } catch {
        error()
      }
    }
}

function panel(rows) {
  if (!rows) return `<h4>Mimi ${version}</h4>${resourceLinks(true)}`
  return `<dl aria-label="${esc(tr('ショートカットとマウス操作'))}">${rows.map(([keys, label]) => `<div><dt>${gesture(keys)}</dt><dd>${esc(label)}</dd></div>`).join('')}</dl>`
}

export function openHelp() {
  if (document.querySelector('dialog.helpGuide[open], .alarmRing[open]')) return
  // Keep the current settings tab and uncommitted editor values intact.
  const dialog = document.createElement('dialog')
  dialog.className = 'helpGuide'
  dialog.setAttribute('aria-labelledby', 'helpTitle')
  dialog.innerHTML = `<div class="flex dialogHead"><h3 id="helpTitle" class="grow">${esc(tr('ヘルプ'))} <kbd>F1</kbd></h3>${btn('x', tr('閉じる'))}</div>
    <div class="helpTabs" role="tablist" aria-labelledby="helpTitle">
    ${sections.map(([label, image], i) => `<button role="tab" id="helpTab${i}" aria-controls="helpPanel${i}">${icon(image)}${esc(label)}</button>`).join('')}
    </div>
    ${sections
      .map(
        ([, , rows], i) =>
          `<div id="helpPanel${i}" tabindex="0" role="tabpanel" aria-labelledby="helpTab${i}">${panel(rows)}</div>`,
      )
      .join('')}
    <span class="helpNotice" role="status"></span>`
  bindResources(dialog, () => {
    dialog.querySelector('.helpNotice').textContent = tr('操作に失敗しました')
  })
  const tabs = [...dialog.querySelectorAll('[role=tab]')]
  const panels = dialog.querySelectorAll('[role=tabpanel]')
  function activate(index) {
    dialog.querySelector('.helpNotice').textContent = ''
    tabs.forEach((tab, i) => {
      tab.tabIndex = i === index ? 0 : -1
      tab.setAttribute('aria-selected', String(i === index))
      panels[i].hidden = i !== index
    })
    tabs[index].focus()
  }
  tabs.forEach((tab, i) => {
    tab.onclick = () => activate(i)
    tab.onkeydown = (e) => {
      const index = {
        ArrowRight: (i + 1) % tabs.length,
        ArrowLeft: (i + tabs.length - 1) % tabs.length,
        Home: 0,
        End: tabs.length - 1,
      }[e.key]
      if (index !== undefined) {
        e.preventDefault()
        activate(index)
      }
    }
  })
  dialog.querySelector('.x').onclick = () => dialog.close()
  dialog.onclose = () => dialog.remove()
  dialog.onpaste = (e) => e.stopPropagation()
  document.body.append(dialog)
  dialog.showModal()
  activate(0)
}
window.addEventListener(
  'keydown',
  (e) => {
    if (e.key !== 'F1' || e.ctrlKey || e.altKey || e.metaKey || e.shiftKey) return
    e.preventDefault()
    if (e.repeat || document.querySelector('.alarmRing[open]')) return
    if (document.body.classList.contains('compact')) {
      window.dispatchEvent(new CustomEvent('mimi-expand-help'))
      return
    }
    openHelp()
  },
  true,
)
