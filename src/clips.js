import { droppedPages } from './drop.js'
import { tr } from './i18n.js'
import { $, show, esc, fmt } from './ui.js'
import { page } from '../desktop/entry.cjs'
export const display = (t) => {
  if (t?.alias) return t.alias
  if (t?.web && /^ニコニコ · (?:sm|so|nm)?[0-9]+$/.test(t.name))
    return t.name.replace('ニコニコ', tr('ニコニコ'))
  return t?.name
}
export function parseTime(raw) {
  const parts = raw.trim().replaceAll('：', ':').split(':')
  if (
    parts.length > 3 ||
    !parts.every(
      (x, i) => (i === parts.length - 1 ? /^\d+(?:\.\d{1,3})?$/ : /^\d+$/).test(x) && (!i || +x < 60),
    )
  )
    return NaN
  return parts.reduce((s, x) => 60 * s + Number(x), 0)
}
export function bounds(t, d) {
  const { start = 0, end = 0, tail = 0 } = t?.clip || {}
  return [start, end ? Math.min(end, d) : d - tail]
}
const stamp = (x) =>
  fmt(Math.round(x * 1000) / 1000) +
  (Math.round(x * 1000) % 1000
    ? '.' +
      String(Math.round(x * 1000) % 1000)
        .padStart(3, '0')
        .replace(/0+$/, '')
    : '')
export function clipLabel(t) {
  if (!t.clip) return ''
  const { start, end, tail } = t.clip
  return stamp(start) + ' 〜 ' + (end ? stamp(end) : tail ? tr('末尾の') + tail + tr('秒前') : tr('最後'))
}
export function edit(p, t) {
  const c = t.clip || {}
  const toggle = (key, label) =>
    `<button type="button" id="${key}" class="boxed" aria-pressed="${!!c[key]}"><svg viewBox="0 0 18 16" fill="none" stroke="currentColor" stroke-width="1.6"><path d="${key === 'fadeIn' ? 'M1 13L13 3H17' : 'M1 3H5L17 13'}"/></svg>${label}</button>`
  const d = show(
    tr('キュー項目を編集'),
    `<form class="itemForm">
 <div class="cut dim" title="${esc(t.web || t.name)}">${esc(t.web || t.name)}</div>
 <label class="flex">${tr('表示名')}<input id="alias" maxlength="200" placeholder="${esc(t.name)}" value="${esc(t.alias || '')}"></label>
 <div class="flex clipHead"><strong class="grow">${tr('再生範囲')}</strong><small id="spanTime"></small><button type="button" class="resetClip">${tr('全体に戻す')}</button></div>
 <div class="rangeWrap">
 <div class="dual"><div class="line"></div><i></i>
 <button type="button" role="slider" class="handle left" aria-label="${tr('開始位置')}"></button>
 <button type="button" role="slider" class="handle right" aria-label="${tr('終了位置')}"></button></div>
 <div class="flex ends"><span class="grow">0:00</span><span></span></div>
 </div>
 <div class="boundFields">
 <div><label for="begin">${tr('開始')}</label><input id="begin" value="${stamp(c.start || 0)}" aria-label="${tr('開始時刻')}">
 <button type="button" class="here">${tr('現在位置で指定')}</button></div>
 <div><select id="finish" aria-label="${tr('終了方法')}"><option value="end">${tr('終了')}</option><option value="tail">${tr('末尾の何秒前')}</option><option value="all">${tr('最後まで')}</option></select>
 <input id="endAt" placeholder="${tr('最後まで')}" aria-label="${tr('終了時刻')}"><button type="button" class="until">${tr('現在位置で指定')}</button></div>
 </div>
 <div class="fadeFields">${toggle('fadeIn', tr('フェードイン'))}${toggle('fadeOut', tr('フェードアウト'))}<label class="flex"><input type="number" value="${c.fadeIn || c.fadeOut || 1}" id="fadeSec" required step="0.1" min="0.1" max="30" aria-label="${tr('フェード秒数')}">${tr('秒')}</label></div>
 <small class="dim">${tr('秒数・分:秒・時:分:秒に対応。')}${t.web ? tr('動画は本編を確認できたときに範囲を適用します。') : tr('波形でも Shift＋クリックで開始、Alt＋クリックで終了を指定できます。')}</small>
 <div role="alert"></div><div class="flex itemActions"><button type="button" class="boxed duplicate">${tr('複製して追加')}</button><div class="grow"></div><button type="button" class="cancel">${tr('キャンセル')}</button><button class="primary">${tr('適用')}</button></div>
 </form>`,
    'itemDialog',
  )
  const r = (s) => $(s, d)
  r('.cancel').onclick = () => d.close()
  const begin = r('#begin'),
    end = r('#endAt'),
    mode = r('#finish'),
    rail = r('.dual'),
    left = r('.left'),
    right = r('.right'),
    warn = r('[role=alert]')
  let length = t.sec || 0,
    lastMode = c.tail ? 'tail' : 'end',
    drag
  mode.value = lastMode
  end.value = c.end ? stamp(c.end) : c.tail ? String(c.tail) : length ? stamp(length) : ''
  function read() {
    const start = parseTime(begin.value)
    const b = mode.value === 'all' || !end.value.trim() ? 0 : parseTime(end.value)
    const clip = { start, end: mode.value === 'end' ? b : 0, tail: mode.value === 'tail' ? b : 0 }
    const stop = bounds({ clip }, length || Infinity)[1]
    const valid =
      Number.isFinite(start + b) &&
      !(mode.value === 'end' && end.value.trim() && (!b || b > (length || Infinity) + 0.001)) &&
      stop - start >= 0.09999
    if (valid && length && clip.end >= length - 0.00051) clip.end = 0
    return { clip, start, stop, valid }
  }
  function draw() {
    const { start, stop, valid } = read()
    r('#spanTime').textContent = valid && length ? tr('区間') + ' ' + stamp(stop - start) : ''
    r('.ends span:last-child').textContent = length ? stamp(length) : tr('全長取得後にバーを使えます')
    for (const [h, n, prop] of [
      [left, start, '--a0'],
      [right, stop, '--a1'],
    ]) {
      const v = Number.isFinite(n) ? Math.min(n, length) : 0
      rail.style.setProperty(prop, (length ? (v / length) * 100 : h === left ? 0 : 100) + '%')
      h.disabled = !length
      h.setAttribute('aria-valuenow', v)
      h.setAttribute('aria-valuemax', length)
      h.setAttribute('aria-valuemin', 0)
      h.setAttribute('aria-valuetext', stamp(v))
      h.title = stamp(v)
    }
    rail.classList.toggle('unknown', !length)
    end.disabled = mode.value === 'all'
    end.placeholder = mode.value === 'tail' ? tr('秒数') : tr('最後まで')
    warn.textContent = ''
  }
  function put(h, v) {
    if (!length) return
    const { start, stop } = read()
    if (h === left) begin.value = stamp(Math.max(0, Math.min(v, (stop || length) - 0.1)))
    else {
      v = Math.min(length, Math.max(v, (start || 0) + 0.1))
      if (mode.value === 'tail') end.value = String(Math.round((length - v) * 1000) / 1000)
      else {
        mode.value = lastMode = 'end'
        end.value = stamp(v)
      }
    }
    draw()
  }
  const pos = (e) =>
    Math.min(
      length,
      Math.max(
        0,
        Math.round(((length * (e.clientX - rail.getBoundingClientRect().left)) / rail.clientWidth) * 10) /
          10,
      ),
    )
  rail.onpointerdown = (e) => {
    if (!length || e.button !== 0) return
    const v = pos(e),
      { start, stop } = read()
    drag =
      e.target === left || e.target === right
        ? e.target
        : Math.abs(v - start) < Math.abs(v - stop)
          ? left
          : right
    drag.focus()
    rail.setPointerCapture(e.pointerId)
    if (e.target !== drag) put(drag, v)
  }
  rail.onpointermove = (e) => {
    if (rail.hasPointerCapture(e.pointerId)) put(drag, pos(e))
  }
  for (const h of [left, right])
    h.onkeydown = (e) => {
      const step = e.shiftKey ? 10 : e.altKey ? 0.1 : 1
      const v = +h.getAttribute('aria-valuenow')
      const n = {
        Home: 0,
        End: length,
        ArrowLeft: v - step,
        ArrowRight: v + step,
        ArrowUp: v + step,
        ArrowDown: v - step,
      }[e.key]
      if (typeof n === 'number') {
        e.preventDefault()
        put(h, n)
      }
    }
  mode.onchange = () => {
    if (lastMode !== mode.value) {
      const b = parseTime(end.value)
      const x = lastMode === 'all' || !Number.isFinite(b) ? length : lastMode === 'tail' ? length - b : b
      end.value =
        mode.value === 'all' || !length
          ? ''
          : mode.value === 'tail'
            ? String(Math.max(0, Math.round((length - x) * 1000) / 1000))
            : stamp(x)
      lastMode = mode.value
    }
    draw()
  }
  begin.oninput = end.oninput = draw
  r('.here').onclick = () => {
    if (p.track === t) put(left, p.media.currentTime)
  }
  r('.until').onclick = () => {
    if (p.track === t) put(right, p.media.currentTime)
  }
  r('.resetClip').onclick = () => {
    begin.value = '0:00'
    mode.value = lastMode = 'end'
    end.value = length ? stamp(length) : ''
    draw()
  }
  for (const key of ['fadeIn', 'fadeOut']) {
    const b = r('#' + key)
    b.onclick = () => b.setAttribute('aria-pressed', b.getAttribute('aria-pressed') !== 'true')
  }
  function clock() {
    if (!length && t.sec) {
      length = t.sec
      if (mode.value === 'end' && !end.value) end.value = stamp(length)
      draw()
    }
    const ready = p.track === t && Number.isFinite(p.media.duration)
    r('.here').disabled = r('.until').disabled = !ready
    r('.dual i').hidden = !ready
    if (ready) r('.dual i').style.left = (100 * p.media.currentTime) / p.media.duration + '%'
  }
  draw()
  clock()
  const timer = setInterval(clock, 200)
  d.addEventListener('close', () => clearInterval(timer), { once: true })
  function save(copy) {
    const i = p.q.indexOf(t)
    if (i < 0) return d.close()
    const { clip, valid } = read()
    if (!valid)
      return (warn.textContent = tr('開始と終了を確認してください。0.1秒以上の範囲を指定できます。'))
    if (!r('#fadeSec').reportValidity()) return
    for (const k of ['fadeIn', 'fadeOut'])
      if (r('#' + k).getAttribute('aria-pressed') === 'true') clip[k] = +r('#fadeSec').value || 1
    const fields = {
      alias: r('#alias').value.trim(),
      clip: Object.values(clip).some(Boolean) ? clip : undefined,
    }
    if (copy) {
      p.q.splice(i + 1, 0, { ...t, ...fields, checked: false })
      if (p.i > i) p.i++
      p.readMetadata()
    } else {
      Object.assign(t, fields)
      if (p.track === t) {
        p.caption()
        if (t.web) p.remote.configure()
        else {
          p.fitClip()
          p.syncFade()
        }
      }
    }
    p.rows()
    p.updateButtons()
    p.tick()
    d.close()
  }
  r('.duplicate').onclick = () => save(true)
  r('form').onsubmit = (e) => {
    e.preventDefault()
    save(false)
  }
}
export function links(p, text) {
  const items = text
    .split(/[\s]+/)
    .filter((s) => !s.startsWith('#'))
    .map(page)
    .filter(Boolean)
  if (!items.length) return false
  p.add(items)
  return true
}
export function addURL(p) {
  const d = show(
    tr('動画URLを追加'),
    `<form class="itemForm"><label> ${tr('YouTube・ニコニコ動画・Bilibili')}<textarea rows="6" placeholder="${tr('https://…　複数の場合は1行ずつ')}"></textarea></label><small>${tr('動画一覧をブラウザーで選択してコピーし、ここに貼り付けると、追加前にリンクを確認できます。')}<br>${tr('再生するときにブラウザーの専用タブを開きます。')}<br>${tr('接続は設定の「ブラウザー」から行えます。')}</small><div role="alert"></div><button class="primary">${tr('キューに追加')}</button></form>`,
    'itemDialog',
  )
  $('form', d).onsubmit = (e) => {
    e.preventDefault()
    const text = $('textarea', d).value.trim()
    if (!text.split(/\s+/).every((s) => page(s)) || !links(p, text))
      return ($('[role=alert]', d).textContent = tr('対応する動画のHTTPSリンクを入力してください。'))
    d.close()
  }
  const field=$('textarea',d)
  field.onpaste=e=>{
    if(!e.clipboardData.types.includes('text/html'))return
    const items=droppedPages(e.clipboardData)
    if(!items.length)return
    e.preventDefault()
    const urls=items.map(t=>{
      const url=new URL(t.web)
      if(t.clip?.start)url.searchParams.set('t',t.clip.start)
      if(t.clip?.end)url.searchParams.set('end',t.clip.end)
      return url.href
    })
    field.setRangeText((field.selectionStart?'\n':'')+urls.join('\n')+'\n',field.selectionStart,field.selectionEnd,'end')
    $('[role=alert]',d).textContent=tr('動画URLを追加')+' × '+items.length
  }
  field.focus()
}
