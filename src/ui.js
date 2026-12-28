import { tr } from './i18n.js'
export const $ = (s, r = document) => r.querySelector(s)
const icons = {
  play: 'M6 4L20 12 6 20Z',
  pause: 'M6 5h4v14H6zM14 5h4v14h-4z',
  prev: 'M5 5h2v14H5zM19 5L8 12l11 7Z',
  next: 'M17 5h2v14h-2zM5 5l11 7-11 7Z',
  muted: 'M3 9h4l5-5v16l-5-5H3zM16 9l6 6m-6 0 6-6',
  sound: 'M3 9h4l5-5v16l-5-5H3zM16 8q4 4 0 8M19 5q7 7 0 14',
  mini: 'M2 4h20v16H2zM12 12h7v5h-7z',
  head: 'M3 16v-4a9 9 0 0118 0v4M3 13h4v7H5q-2 0-2-2zM21 13h-4v7h2q2 0 2-2z',
  folder: 'M2 6q0-2 2-2h5l2 3h9q2 0 2 2v9q0 2-2 2H4q-2 0-2-2zM3 10h18',
  x: 'M6 6l12 12M18 6L6 18',
  plus: 'M5 12h14M12 5v14',
  shuffle: 'M3 6h2c7 0 7 12 14 12h2l-3-3m3 3-3 3M3 18q4 0 6-3M15 8q2-2 6-2l-3-3m3 3-3 3',
  loop: 'M3 11V9q0-4 4-4h13l-3-3m3 3-3 3M21 13v2q0 4-4 4H4l3 3m-3-3 3-3',
  save: 'M4 3h13l4 4v14H3V3zM8 3v6h8V3M7 21v-8h10v8',
  flip: 'M2 8h19l-4-4m4 12H2l4 4',
  list: 'M8 6h13M8 12h13M8 18h13M3 6h1M3 12h1M3 18h1',
  trash: 'M3 6h18M9 3h6M6 6l1 15h10l1-15M10 10v7M14 10v7',
  add: 'M12 16V3m-5 5 5-5 5 5M3 15v5h18v-5',
  mono: 'M15 12a6 6 0 11-12 0 6 6 0 1112 0M21 12a6 6 0 11-12 0 6 6 0 1112 0',
}
export const icon = (k) =>
  '<svg viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" fill="' +
  (['play', 'pause', 'prev', 'next'].includes(k) ? 'currentColor' : 'none') +
  '"><path d="' +
  icons[k] +
  '"/></svg>'
export const btn = (k, t, c = '', label = '') =>
  '<button class="' +
  k +
  ' ' +
  c +
  '" title="' +
  t +
  '" aria-label="' +
  t +
  '">' +
  icon(k) +
  label +
  '</button>'
export const esc = (s) =>
  String(s)
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;')
let timeout
export function msg(s) {
  $('#msg').textContent = s
  $('#msg').hidden = false
  clearTimeout(timeout)
  timeout = setTimeout(() => ($('#msg').hidden = true), 4200)
}
Object.assign(icons, {
  palette: 'M12 2a10 10 0 1 0 0 20c2 0 3-2 2-4s0-4 2-4h2c6 0 5-12-6-12ZM6 11h.5M9 7h.5M14 6h.5M18 9h.5',
  picture: 'M3 4h18v16H3zM3 17l6-6 4 4 3-3 5 5M15 8h.2',
  help: 'M22 12A10 10 0 1 1 2 12a10 10 0 1 1 20 0M9.2 9a2.85 2.85 0 1 1 4.48 2.3Q12 12.42 12 13.8M12 17h.01',
  gear: 'M10 2h4l.6 2.6 2 .9L19 4l2.2 3-1.5 2 .6 1.5L23 11v3l-2.8.6-.9 1.8 1.3 2.3-2.8 2.2-2-1.4-1.7.7-.5 2.3h-3.2l-.5-2.3-2-.8-2.3 1.3-2.2-2.5 1.4-2.1-.9-1.8L1 14v-3l2.6-.7.8-2L3.2 6 5.5 3.8 8 5.4l1.5-.8z M16 12a4 4 0 1 1-8 0 4 4 0 1 1 8 0',
  pencil: 'M4 15 16 3a2 2 0 0 1 3 0l2 2a2 2 0 0 1 0 3L9 20l-6 1z M14 5l5 5 M4 15l5 5',
  grip: 'M9 6h.1m5.9 0h.1M9 12h.1m5.9 0h.1M9 18h.1m5.9 0h.1',
  search: 'M17 10a7 7 0 1 0-14 0 7 7 0 1 0 14 0m-2 5 6 6',
  screen: 'M3 4h18v13H3z M8 21h8m-4-4v4',
  sun: 'M17 12a5 5 0 1 0-10 0 5 5 0 1 0 10 0 M12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.5 1.5m11 11L19 19M5 19l1.5-1.5m11-11L19 5',
  alarm: 'M20 13a8 8 0 1 1-16 0 8 8 0 1 1 16 0ZM12 8v5l3 2M5 19l-1 2m15-2 1 2M2 6l4-4M18 2l4 4',
  moon: 'M20 14A9 9 0 1 1 10 3 8 8 0 0 0 20 14Z',
  browser: 'M3 4h18v16H3zM3 9h18M6 6.5h.2M9 6.5h.2',
  layers: 'M2 8l10-5 10 5-10 5zM2 12l10 5 10-5M2 16l10 5 10-5',
  eq: 'M4 4v8m0 4v4M12 4v4m0 4v8M20 4v10m0 4v2M1 14h6M9 10h6M17 16h6',
  back: 'M5 4v5h5M5 9a8 8 0 1 1-1 6',
  expand: 'M3 10V4h6M21 14v6h-6M3 4l6 6M21 20l-6-6',
  check: 'M4 12l5 5L20 6',
  down: 'M5 9l7 7 7-7',
  playAll: 'M4 5l10 7-10 7ZM16 5l6 7-6 7',
})
export function fmt(n) {
  if (!Number.isFinite(n)) return '--:--'
  const v = Math.floor(Math.max(0, n))
  const pad = (x) => String(x).padStart(2, '0')
  return (
    (v >= 3600 ? Math.floor(v / 3600) + ':' + pad(Math.floor(v / 60) % 60) : Math.floor(v / 60)) +
    ':' +
    pad(v % 60)
  )
}
export function label(button, text) {
  button.title = text
  button.setAttribute('aria-label', text)
}
export function paintSlider(input, symmetric = false) {
  const x = (100 * (+input.value - (+input.min || 0))) / ((+input.max || 100) - (+input.min || 0))
  const start = symmetric ? Math.min(x, 50) : 0,
    end = symmetric ? Math.max(x, 50) : x
  input.style.backgroundImage =
    'linear-gradient(to right,var(--rail) ' +
    start +
    '%,var(--a) ' +
    start +
    '% ' +
    end +
    '%,var(--rail) ' +
    end +
    '%)'
}
export function show(title, html, cls = '') {
  const dlg = $('dialog')
  dlg.className = cls
  dlg.oncancel = null
  dlg.setAttribute('aria-label', title)
  dlg.innerHTML =
    '<div class="flex dialogHead"><h3 class="grow">' +
    esc(title) +
    '</h3>' +
    btn('x', tr('閉じる')) +
    '</div>' +
    html
  $('.x', dlg).onclick = () => dlg.close()
  if (!dlg.open) dlg.showModal()
  return dlg
}
