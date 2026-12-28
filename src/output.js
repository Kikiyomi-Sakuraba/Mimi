import { checkFiles } from './repair.js'
import {autoCheck,footer,aboutUI,bindInfo} from './about.js'
import { tr } from './i18n.js'
import { pairUI } from './remote.js'
import { sizingUI, miniUI, lookUI, wallUI, bindLook } from './look.js'
import { $, show, icon, msg, esc } from './ui.js'
import { prefs, dataDirectory, portable, saveNow, applyTheme } from './profile.js'

const native = window.mimi
const themes = [
  ['system', 'screen', tr('システム')],
  ['light', 'sun', tr('ライト')],
  ['dark', 'moon', tr('ダーク')],
]
const tabs = [
  ['basic', 'gear', tr('一般')],
  ['look', 'palette', tr('外観')],
  ['wall', 'picture', tr('背景')],
  ...(native ? [['audio', 'browser', tr('ブラウザー')]] : []),
  ['data', 'folder', tr('データ')],
]
const row = (id, text, hint) =>
  `<label class="prefRow"><span class="grow">${text}<small>${hint}</small></span><input type="checkbox" role="switch" id="${id}"></label>`
const canChoose = (ctx) => ctx.setSinkId && navigator.mediaDevices?.enumerateDevices
export function setupOutput(ctx, pause, visible) {
  autoCheck()
  const gear = $('#settings')
  gear.innerHTML = icon('gear')
  if (prefs.sink && canChoose(ctx)) {
    ctx
      .setSinkId(prefs.sink)
      .catch(() => msg(tr('前の出力機器が使えません。再生前に「設定」で出力先をご確認ください')))
  }
  gear.onclick = () => {
    const dlg = show(
      tr('設定'),
      `
  <div class="prefTabs">${tabs.map(([id, image, name]) => `<button data-tab="${id}">${icon(image)}${name}</button>`).join('')}</div>
  <div class="prefContent">
   <div data-page="basic">
    <label class="prefRow"><span class="grow">${tr('言語')}${document.documentElement.lang === 'en' ? '' : ' / Language'}<small>${tr('次回起動時に適用されます')}</small></span>
    <select id="language"><option value="system">${tr('システム設定に従う')}</option><option value="ja">日本語</option><option value="en">English</option><option value="zh-CN">简体中文</option><option value="zh-TW">繁體中文</option><option value="ko">한국어</option></select></label>
    <h4>${tr('起動と終了')}</h4>
    ${row('resume', tr('前回の状態を復元'), native ? tr('キューと再生位置、音量、EQを停止状態で開きます。') : tr('有効にするとキューの音声もブラウザーに保存します。'))}
    ${native ? row('tray', tr('最小化したときにトレイに格納'), tr('トレイのアイコンから再表示できます。×で終了します。')) : ''}
    <h4>${tr('出力先')}</h4>
    <div class="actions outputs">
      <select id="sink" aria-label="${tr('出力機器')}"><option value="">${tr('システム既定')}</option></select>
      <button class="devices boxed">${native ? tr('一覧を更新') : tr('機器を検出')}</button>
      <button class="applySink primary">${tr('適用')}</button>
    </div>
    <p class="dim">${tr('動画サイトの音声はブラウザーの出力先から流れます。一覧にない機器はOSで選択してください。')}</p>
    ${sizingUI}
    ${native ? `<h4>${tr('外部からファイルを開く')}</h4>
    <label class="prefRow"><span class="grow">${tr('追加先')}</span><select id="openTarget">
    <option value="first">${tr('ペイン 1')}</option><option value="last">${tr('最後に操作したペイン')}</option><option value="empty">${tr('空きペインを優先')}</option></select></label>
    <label class="prefRow"><span class="grow">${tr('キューの操作')}</span><select id="openMode">
    <option value="play">${tr('末尾に追加して再生')}</option><option value="append">${tr('末尾に追加のみ')}</option><option value="next">${tr('現在の曲の次に挿入')}</option><option value="replace">${tr('キューを置き換えて再生')}</option></select></label>
    ${native.windowsIntegration ? `<div class="boxed"><p>${tr('「プログラムから開く」にMimiを追加します。既定のアプリは変わりません。')}</p><div class="infoGrid">
    <button data-win="register">${tr('候補に追加')}</button><button data-win="remove">${tr('登録解除')}</button><button data-win="defaults">${tr('既定のアプリ')}</button></div></div>` : ''}` : ''}
   </div>
   <div data-page="look" hidden>
    <h4>${tr('テーマ')}</h4>
    <div class="themes">${themes.map(([id, image, name]) => `<button data-theme="${id}">${icon(image)}${name}</button>`).join('')}</div>
    ${native ? `<h4>${tr('ジャケットとサムネイル')}</h4>` + row('localArt', tr('ローカル音源のジャケット'), tr('同じフォルダーにある cover.jpg または cover.png を表示します。')) + row('videoArt', tr('動画のサムネイル'), tr('再生時にブラウザーが画像を取得します。Mimiを終了すると消えます。')) : ''}
    ${miniUI}
    ${lookUI}
   </div>
   <div data-page="wall" hidden>${wallUI}   </div>
   <div data-page="audio" hidden>
    ${native ? '<section id="firefox"></section>' + row('urlStart',tr('URLの再生開始位置を使う'),tr('新しく追加する動画に適用します。オフの場合は先頭から再生します。')) : ''}
   </div>
   ${aboutUI()}<div data-page="data" hidden>
    <h4>${tr('保存先')}${native ? ' · ' + (portable ? tr('ポータブルモード') : tr('通常モード')) : ''}</h4>
    ${
      native
        ? `<div class="location">${esc(dataDirectory())}</div>
    <button class="openData boxed">${icon('folder')}${tr('保存フォルダーを開く')}</button>
    <p class="dim">${portable ? tr('Mimi を終了して portable.ini を外すと、通常の保存先に戻ります。') : tr('Mimi を終了し、Mimi.exe と同じ場所に空の portable.ini を置くと、その場所の Data を使います。')}</p>
    <p class="dim">${tr('データは自動で移りません。ブラウザーのペアリング情報とキャッシュは、この PC のユーザーごとに保存されます。')}</p>
    ${native.repair ? `<h4>${tr('音源の管理')}</h4>
    <div class="infoGrid"><button id="repairScan" class="boxed">${icon('search')}${tr('参照切れを確認')}</button><button id="repairMove" class="boxed">${icon('folder')}${tr('フォルダーの移転')}</button></div>` : ''}
    <h4>${tr('引き継ぎ')}</h4><p class="dim">${tr('Mimiを終了してから、この Data フォルダーを丸ごとコピーしてください。プレイリスト、セット、設定、EQ、前回の状態が入ります。')}</p><p class="dim">${tr('音声は元の場所を参照します。ファイルの移動後は、見つからない行から再指定できます。')}</p>`
        : `<p class="dim">${tr('プレイリスト、セット、設定、EQはこのブラウザーの保存領域にあります。アプリ版とは別に管理されます。サイトデータを消すと失われます。')}</p>`
    }
   </div>
  </div>
  <div class="prefsFoot"><span class="prefMessage" role="status"></span>${footer}</div>`,
      'preferences',
    )
    const r = (s) => $(s, dlg),
      message = r('.prefMessage'),
      note = (t) => (message.textContent = t)
    bindInfo(r,note)
    if (native) pairUI(dlg)
    const store = async () => {
      try {
        await saveNow()
        note(tr('保存しました'))
      } catch {
        note(tr('保存できません。空き容量をご確認ください'))
      }
    }
    if(native){
      for(const key of ['openTarget','openMode']){
        const select=r('#'+key)
        select.value=prefs[key]
        if(!select.value)select.selectedIndex=0
        select.onchange=()=>{prefs[key]=select.value;store()}
      }
      for(const button of dlg.querySelectorAll('[data-win]')){
        button.onclick=async()=>{
          button.disabled=true
          try{
            await native.windowsIntegration(button.dataset.win)
            note(tr('完了しました'))
          }catch{note(tr('Windowsの設定を変更できませんでした'))}
          finally{button.disabled=false}
        }
      }
    }
    const language = r('#language')
    language.value = prefs.language || 'system'
    if (!language.value) language.value = 'system'
    language.onchange = () => {
      prefs.language = language.value
      store()
    }
    bindLook(dlg, store, note)
    const mark = () =>
      dlg
        .querySelectorAll('[data-theme]')
        .forEach((b) => b.setAttribute('aria-pressed', b.dataset.theme === prefs.theme))
    mark()
    for (const b of dlg.querySelectorAll('[data-theme]'))
      b.onclick = () => {
        prefs.theme = b.dataset.theme
        native?.theme(prefs.theme)
        applyTheme()
        mark()
        store()
      }
    for (const [sel, key] of [
      ['#resume', 'restore'],
      ['#tray', 'tray'],
      ['#localArt', 'localArt'],
      ['#videoArt', 'videoArt'],
      ['#urlStart','urlStart'],
    ]) {
      const input = r(sel)
      if (!input) continue
      input.checked = prefs[key]
      input.onchange = () => {
        prefs[key] = input.checked
        if (key === 'localArt' || key === 'videoArt') window.dispatchEvent(new Event('mimi-art'))
        store()
      }
    }
    if (native)
      r('.openData').onclick = async () => {
        try {
          await saveNow()
        } catch {
          note(tr('保存に失敗しました。既存のデータを確認してください'))
        }
        try {
          if (await native.openData()) note(tr('フォルダーを開けませんでした'))
        } catch {
          note(tr('フォルダーを確認してください'))
        }
      }
    if (native?.repair) {
      r('#repairScan').onclick = () => checkFiles(false)
      r('#repairMove').onclick = () => checkFiles(true)
    }
    const select = r('#sink'),
      detect = r('.devices'),
      apply = r('.applySink')
    async function refresh() {
      if (!canChoose(ctx)) {
        select.disabled = apply.disabled = detect.disabled = true
        return note(tr('OSのサウンド設定をお使いください'))
      }
      try {
        const devices = (await navigator.mediaDevices.enumerateDevices()).filter(
          (x) => x.kind === 'audiooutput' && x.deviceId && x.deviceId !== 'default',
        )
        select.length = 1
        for (const [i, x] of devices.entries())
          select.add(new Option(x.label || tr('出力') + ' ' + (i + 1), x.deviceId))
        select.value = ctx.sinkId || ''
        if (select.selectedIndex < 0) select.selectedIndex = 0
        if (prefs.sink && ctx.sinkId !== prefs.sink)
          note(tr('前の機器が使えません。出力先を再設定してください'))
      } catch {
        note(tr('機器一覧を取得できませんでした'))
      }
    }
    async function choose(id) {
      try {
        await ctx.setSinkId(id)
        prefs.sink = id
        await store()
        await refresh()
      } catch {
        note(tr('この機器を使えません。OSの設定をご確認ください'))
      }
    }
    apply.onclick = () => choose(select.value)
    detect.onclick = async () => {
      try {
        if (native) return refresh()
        if (navigator.mediaDevices.selectAudioOutput)
          return choose((await navigator.mediaDevices.selectAudioOutput()).deviceId)
        if (
          !confirm(
            tr('機器名の取得にマイクの許可が必要です。入力は直ちに停止し、録音しません。続けますか？'),
          )
        )
          return
        const stream = await navigator.mediaDevices.getUserMedia({ audio: true })
        stream.getTracks().forEach((t) => t.stop())
        await refresh()
      } catch {
        note(tr('取得できませんでした'))
      }
    }
    for (const b of dlg.querySelectorAll('[data-tab]'))
      b.onclick = () => {
        dlg.classList.toggle('previewing', ['wall', 'look'].includes(b.dataset.tab))
        note('')
        r('.prefContent').scrollTop = 0
        for (const tab of dlg.querySelectorAll('[data-tab]')) tab.setAttribute('aria-pressed', b === tab)
        for (const page of dlg.querySelectorAll('[data-page]'))
          page.hidden = page.dataset.page !== b.dataset.tab
        if (b.dataset.tab === 'basic') refresh()
      }
    r('[data-tab=basic]').click()
  }
  navigator.mediaDevices?.addEventListener('devicechange', () => {
    if (pause()) msg(tr('機器の変更を検出しました。出力先を確認してから再開してください'))
  })
  ctx.addEventListener('error', () => {
    pause()
    msg(tr('設定から出力先を確認してください'))
  })
}
