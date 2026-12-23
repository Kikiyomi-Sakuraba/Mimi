import { tr } from './i18n.js'
import { $, msg, icon, paintSlider } from './ui.js'
import { prefs, changed } from './profile.js'
import { bounds } from './clips.js'
const native = window.mimi
const clients = new Map()
let agent = tr('ブラウザー')
let temporary = false
let state = 'offline',
  code = ''
const labels = {
  offline: tr('未接続'),
  waiting: tr('接続待ち'),
  reconnecting: tr('ブラウザーの自動再接続待ち'),
  conflict: tr('接続情報をリセットしてください'),
  ready: tr('接続済み'),
  idle: tr('再生で専用タブを開く'),
  loading: tr('読み込み中'),
  wait: tr('ブラウザーで再生を確認'),
  blocked: tr('自動再生がブロックされました'),
  invalid: tr('再生範囲を確認してください'),
  playing: tr('再生中'),
  buffer: tr('バッファリング'),
  paused: tr('一時停止'),
  error: tr('ブラウザーで動画を確認'),
  openFailed: tr('動画を開けません。拡張機能の更新と権限を確認してください'),
  lost: tr('タブが閉じたか移動しました'),
  ended: tr('終了'),
}
native?.onRemote((m) => {
  if (m.id) return clients.get(m.pane)?.receive(m)
  agent = m.browser || tr('ブラウザー')
  temporary = m.temporary
  state = m.state
  code = m.code || ''
  for (const r of clients.values()) r.status()
  window.dispatchEvent(new Event('mimi-firefox'))
})
export function pairUI(dialog) {
  const root = $('#firefox', dialog)
  function update() {
    root.innerHTML = `<h4>${tr('ブラウザー連携')}　<small>${state === 'ready' ? agent + ' ・ ' : ''}${labels[state]}</small></h4>
  <p class="dim">${tr('ブラウザー拡張機能 Mimi Companion（Firefox用・Chrome用）と接続して、YouTube・ニコニコ動画・BilibiliのURLを再生できます。全体音量とペイン音量を掛けた値を動画に設定します。初めは小音量でお試しください。')}</p>
  <details><summary>${tr('拡張機能の入れ方')}</summary><p class="dim"><b>Firefox</b>　${tr('署名済みの XPI がある場合は、about:addons の歯車から「ファイルからアドオンをインストール」を選びます。')}</p><p class="dim"><b>Chrome</b>　${tr('同梱の chrome フォルダーを chrome://extensions のデベロッパーモードで読み込みます。')}</p></details>
  <label class="prefRow"><span class="grow">${tr('ペインごとに専用ウィンドウで開く')}<small>${tr('次の動画から適用。別タブに切り替えたときの停止対策です。')}</small></span><input type="checkbox" role="switch" id="webWindow"></label>
  <div class="flex"><button class="boxed">${state === 'offline' ? tr('接続コードを発行') : state === 'waiting' ? tr('取り消す') : tr('ペアリング解除')}</button>${code ? `<input class="grow" readonly aria-label="${tr('接続コード')}"><button class="primary copy">${tr('コピー')}</button>` : ''}</div>
  ${code ? `<p class="dim">${tr('3分以内にFirefox または Chrome の拡張機能に貼り付けてください。コードは共有しないでください。')}</p>` : ''}`
    const separate = $('#webWindow', root)
    separate.checked = !!prefs.webWindow
    separate.onchange = () => {
      prefs.webWindow = separate.checked
      changed()
    }
    const hint = document.createElement('p')
    hint.className = 'dim'
    hint.textContent = temporary
      ? tr('保存できなかったため、今回は終了までの接続です。')
      : state === 'conflict'
        ? tr('接続先を使用できません。ペアリング解除後に新しいコードを発行してください。')
        : state === 'reconnecting'
          ? tr(
              '拡張機能を読み込むと自動で接続します。接続できない場合はペアリング解除後に新しいコードを発行してください。',
            )
          : tr(
              '接続できるブラウザーは1つです。切り替えるにはペアリングを解除し、新しいコードで接続します。',
            )
    root.append(hint)
    if(native?.about){
      const guide=document.createElement('button')
      guide.className='boxed'
      guide.textContent=tr('ブラウザー連携ガイド')
      guide.onclick=()=>native.about('open','browser').then(e=>{if(e)msg(tr('操作に失敗しました'))})
      root.append(guide)
    }
    $('button', root).onclick = async () => {
      if (state === 'offline') return native.pair()
      if (state === 'ready' && !confirm(tr('専用タブを閉じてペアリングを解除しますか？'))) return
      if (!(await native.unpair())) msg(tr('接続情報を削除できませんでした'))
    }
    if (code) {
      const input = $('input[readonly]', root)
      input.value = code
      input.onclick = () => input.select()
      $('.copy', root).onclick = (e) => {
        input.select()
        if (document.execCommand('copy')) e.target.textContent = tr('コピー済み')
      }
    }
  }
  update()
  window.addEventListener('mimi-firefox', update)
  dialog.addEventListener('close', () => window.removeEventListener('mimi-firefox', update), {
    once: true,
  })
}
export class Remote {
  constructor(p) {
    this.p = p
    clients.set(p.index, this)
    const box = (this.box = document.createElement('div'))
    box.className = 'webPanel'
    box.hidden = true
    box.innerHTML = `<div class="flex"><b class="grow"></b><button class="boxed">${icon('browser')}${tr('ブラウザーを表示')}</button></div>
  <input type="range" min="0" step="0.1" aria-label="${tr('動画の再生位置')}">
  <div class="flex"><small class="grow" role="status"></small><button class="boxed approveVideo" hidden>${tr('本編を確認')}</button></div>`
    $('.wave', p.el).after(box)
    this.approve = $('.approveVideo', box)
    this.approve.onclick = () => {
      if (
        this.confirm &&
        confirm(
          tr(
            'ブラウザーで、いま表示されている動画が広告や予告ではなく本編であることを確認しましたか？ この動画に限り再生範囲を適用します。',
          ),
        )
      )
        this.send('confirm', { confirm: this.confirm })
    }
    this.bar = $('input', box)
    this.bar.oninput = () => {
      paintSlider(this.bar)
      this.seek(+this.bar.value)
    }
    $('button', box).onclick = () => (this.id ? this.send('focus') : this.settings())
  }
  settings() {
    if (document.body.classList.contains('compact')) return msg(tr('通常画面の設定から接続してください'))
    $('#settings').click()
    $('[data-tab=audio]').click()
    $('#firefox').scrollIntoView({ block: 'center' })
  }
  status() {
    if (state !== 'ready') {
      this.reset()
      this.resolve?.(false)
    }
    if (this.p.track?.web) this.paint()
  }
  reset() {
    this.id = null
    this.running = false
    this.confirm = ''
    this.notice = ''
    this.mode = 'idle'
    this.expired = false
    this.currentTime = 0
    this.duration = NaN
    clearTimeout(this.timer)
  }
  load(t) {
    this.reset()
    for (const control of this.p.el.querySelectorAll('.rew,.fwd')) control.disabled = !!t?.web
    this.box.hidden = !t?.web
    for (const e of this.p.el.querySelectorAll('.modes .eq')) e.inert = !!t?.web
    this.p.el.classList.toggle('webSource', !!t?.web)
    this.volumeHint()
    if (t?.web) this.paint()
  }
  paint() {
    const p = this.p
    $('b', this.box).textContent = labels[state === 'ready' ? this.mode : state]
    const b = $('button', this.box)
    b.textContent = this.id ? agent + tr('を表示') : tr('接続設定')
    const blocked = this.mode === 'blocked'
    this.box.classList.toggle('blocked', blocked)
    const hint = $('small', this.box)
    const message = blocked
      ? agent === 'Chrome'
        ? tr('Chromeで動画の再生ボタンを押してください。サイトの音声設定も確認できます。')
        : tr(
            '今回だけなら、Firefoxで再生ボタンを押します。\n次回からも許可するには、アドレスバー左の自動再生アイコン →「音声と動画を許可」→ 再読み込み。',
          )
      : this.notice || tr('音声出力は') + agent + (' ' + tr('• EQと波形解析はオフ'))
    if (hint.textContent !== message) hint.textContent = message
    this.approve.hidden = !this.confirm
    this.bar.max = this.duration || 1
    this.bar.disabled = !this.duration
    for (const control of p.el.querySelectorAll('.rew,.fwd'))
      control.disabled = !!p.track?.web && !this.duration
    if (!this.bar.matches(':active')) {
      this.bar.value = this.currentTime
      paintSlider(this.bar)
    }
    p.updateButtons()
    p.changed(p)
  }
  volume() {
    return (this.p.vol * Number($('.master input').value)) / 10000
  }
  volumeHint() {
    const p = this.p
    const hint = p.track?.web
      ? tr('全体') +
        ' ' +
        $('.master input').value +
        (tr('% × ペイン') + ' ') +
        p.vol +
        (tr('% → ブラウザーへの指定') + ' ') +
        Number((this.volume() * 100).toFixed(2)) +
        '%'
      : tr('音量') + ' ' + p.vol
    $('.mix label input', p.el).title = hint
    if (p.mini) {
      $('input', p.mini).title = hint
      $('.miniVol', p.mini).title = hint + (' ' + tr('・ ホイールで調整／クリックでスライダー'))
    }
  }
  sendVolume() {
    this.volumeHint()
    this.send('volume', { volume: this.volume() })
  }
  send(op, extra = {}) {
    if (!this.id) return
    return native.command({ op, pane: this.p.index, id: this.id, ...extra })
  }
  config() {
    const p = this.p
    return {
      thumbnail: !!prefs.videoArt,
      clip: p.track?.clip || null,
      mono: p.mono,
      flip: p.flip,
      pan: p.balance / 100,
    }
  }
  configure() {
    if (this.id && this.p.track?.web) this.send('configure', { config: this.config() })
  }
  play() {
    if (state !== 'ready') {
      if (!$('dialog').open) this.settings()
      return
    }
    if (this.id && this.mode === 'blocked') this.send('focus')
    if (this.id && this.mode !== 'ended') return this.send('play')
    this.id = crypto.randomUUID()
    this.mode = 'loading'
    this.running = true
    this.paint()
    this.send('open', {
      config: this.config(),
      separate: !!prefs.webWindow,
      web: this.p.track.web,
      volume: this.volume(),
    })
    this.timer = setTimeout(() => {
      this.expired = true
      if (this.mode === 'loading') {
        this.mode = 'wait'
        this.running = false
        this.paint()
      }
    }, 18000)
  }
  pause() {
    this.send('pause')
  }
  seek(time) {
    const [start, end] = bounds(this.p.track, this.duration)
    if (this.duration && end > start) this.send('seek', { time: Math.max(start, Math.min(time, end)) })
  }
  release() {
    const job = this.close()
    if (!job) return
    this.barrier = job
    job.then((ok) => {
      this.barrier = null
      if (!ok) {
        this.p.deferred = false
        this.p.updateButtons()
        this.p.changed(this.p)
        return msg(tr('ブラウザーの停止を確認できません。タブを確認してから再生してください'))
      }
      if (this.p.deferred) {
        this.p.deferred = false
        this.p.play()
      }
    })
  }
  close() {
    if (!this.id) return
    this.closing = this.id
    this.send('close')
    return new Promise((resolve) => {
      const timer = setTimeout(() => this.resolve?.(false), 3500)
      this.resolve = (ok) => {
        clearTimeout(timer)
        this.resolve = null
        resolve(ok)
      }
    })
  }
  receive(m) {
    if (this.resolve && this.closing === m.id) {
      if (['closed', 'lost'].includes(m.state)) this.resolve(m.state === 'closed')
      return
    }
    if (this.id !== m.id) return
    const p = this.p,
      t = p.track
    if (!t?.web) return
    if (p.el.hidden && m.state === 'playing') {
      this.pause()
      return
    }
    if (m.state === 'thumbnail') return p.thumbnail(t.web, m.image)
    if (['lost', 'closed', 'openFailed'].includes(m.state)) {
      this.reset()
      this.mode = m.state === 'openFailed' ? 'openFailed' : 'lost'
      this.paint()
      return
    }
    if (m.state === 'ended') {
      if (this.mode === 'ended') return
      this.mode = 'ended'
      this.running = false
      this.paint()
      if (p.el.hidden) return
      p.step(1, true)
      return
    }
    if (m.state === 'loading' && this.expired) m.state = 'wait'
    const resized =
      (this.duration || 0) !== m.duration || this.notice !== tr(m.notice) || this.confirm !== m.confirm
    this.confirm = m.confirm
    this.notice = tr(m.notice)
    this.currentTime = m.current
    this.duration = m.duration || NaN
    if ((m.title && m.title !== t.name) || (m.duration && t.sec !== m.duration)) {
      if (m.title) t.name = m.title
      if (m.duration) t.sec = m.duration
      p.caption()
      p.rows()
    }
    if (
      resized ||
      this.mode !== m.state ||
      this.running !== ['playing', 'buffer', 'loading'].includes(m.state)
    ) {
      this.mode = m.state
      this.running = ['playing', 'buffer', 'loading'].includes(this.mode)
      this.paint()
    } else if (!this.bar.matches(':active')) {
      this.bar.value = this.currentTime
      paintSlider(this.bar)
    }
  }
}
