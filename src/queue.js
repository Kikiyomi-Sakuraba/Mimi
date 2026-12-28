import { queueMenu } from './menu.js'
import { edit } from './clips.js'
const players = new WeakMap()

// Selection follows the track object even when the queue redraws for metadata.
const history = []
let active, drag, marker, scrolling
function apply(p, q, collection, index) {
  const current = p.track
  p.q = q
  p.collection = collection
  const at = q.indexOf(current)
  if (at >= 0) {
    p.i = at
    p.rows()
  } else p.load(q.length ? Math.min(Math.max(0, index), q.length - 1) : -1, false)
  p.readMetadata()
}
function change(edits) {
  const record = edits.map(([p, after]) => ({
    p,
    before: p.q.slice(),
    collection: p.collection,
    i: p.i,
    after: after.slice(),
  }))
  for (const [p, q] of edits) apply(p, q, q.length ? p.collection : null, p.i)
  history.push(record)
  if (history.length > 20) history.shift()
}
function undo() {
  const record = history.at(-1)
  if (
    !record ||
    record.some(
      ({ p, after }) => p.el.hidden || p.q.length !== after.length || after.some((t, i) => p.q[i] !== t),
    )
  )
    return
  history.pop()
  for (const { p, before, collection, i } of record) apply(p, before, collection, i)
}
export function transfer(src, dst, items, at, copy) {
  const chosen = new Set(items)
  const moving = src.q.filter((t) => chosen.has(t))
  if (!moving.length || moving.length !== chosen.size) return []
  const inserted = copy
    ? moving.map((t) => ({
        ...t,
        checked: false,
        ...(t.clip ? { clip: { ...t.clip } } : {}),
      }))
    : moving
  const keep = (t) => !chosen.has(t)
  const result = dst.q.slice()
  if (src === dst && !copy) {
    at = result.slice(0, at).filter(keep).length
    result.splice(0, result.length, ...result.filter(keep))
  }
  result.splice(at, 0, ...inserted)
  const edits = [[dst, result]]
  if (!copy && src !== dst) edits.unshift([src, src.q.filter(keep)])
  change(edits)
  return inserted
}
function cleanup() {
  clearInterval(scrolling)
  marker?.classList.remove('queueBefore', 'queueAfter')
  marker = null
  drag = null
}
function scroll(box, y) {
  const b = box.getBoundingClientRect()
  if (y < b.top - 20 || y > b.bottom + 20) return
  box.scrollTop += y < b.top + 25 ? -12 : y > b.bottom - 25 ? 12 : 0
}
export function queueControls(p, hint) {
  const box = p.el.querySelector('.rows')
  players.set(p.el, p)
  box.tabIndex = 0
  box.title = hint
  let selection = new Set(),
    anchor,
    range
  function paint() {
    const available = new Set(p.q)
    for (const t of selection) if (!available.has(t)) selection.delete(t)
    Array.from(box.children).forEach((row, i) => row.classList.toggle('chosen', selection.has(p.q[i])))
  }
  function select(items) {
    if (active !== select) {
      active?.([])
      active = select
    }
    selection = new Set(items)
    paint()
  }
  function span(t) {
    const a = Math.max(0, p.q.indexOf(anchor)),
      b = p.q.indexOf(t)
    select(p.q.slice(Math.min(a, b), Math.max(a, b) + 1))
  }
  function remove(items) {
    if (!items.size) return
    change([[p, p.q.filter((t) => !items.has(t))]])
    select([])
    box.focus({ preventScroll: true })
  }
  function rowFor(e) {
    return e.target.closest('.row')
  }
  const item = (row) => p.q[Array.prototype.indexOf.call(box.children, row)]
  function openMenu(event) {
    const row = rowFor(event)
    const t = row ? item(row) : [...selection][0] || p.track
    if (!t || !p.q.includes(t)) return
    event.preventDefault()
    if (!selection.has(t)) {
      anchor = t
      select([t])
    }
    const items = p.q.filter((track) => selection.has(track))
    const targets = Array.from(document.querySelectorAll('article[data-channel]:not([hidden])'), (el) =>
      players.get(el),
    ).filter((dst) => dst && dst !== p)
    queueMenu({
      event,
      box,
      row: row || box.children[p.q.indexOf(t)],
      p,
      items,
      targets,
      edit,
      remove: () => remove(new Set(items)),
      send(dst, copy) {
        const at = dst === p ? p.q.indexOf(items.at(-1)) + 1 : dst.q.length
        const added = transfer(p, dst, items, at, copy)
        if (added.length) dst.controls.choose(added)
      },
    })
  }
  box.oncontextmenu = openMenu
  box.addEventListener('keydown', (e) => {
    if (e.key === 'ContextMenu' || (e.shiftKey && e.key === 'F10')) return openMenu(e)
    if (e.target.closest('button')) return
    if (e.ctrlKey && e.code === 'KeyA') select(p.q)
    else if (e.ctrlKey && e.code === 'KeyZ' && !e.repeat) undo()
    else if (e.key === 'Delete' && !e.repeat) remove(selection)
    else if (e.key === 'Escape') select([])
    else if (e.key === 'Enter' && e.target === box && selection.size)
      box.children[p.q.indexOf([...selection][0])]?.dispatchEvent(
        new KeyboardEvent('keydown', { key: 'Enter' }),
      )
    else return
    e.preventDefault()
  })
  box.onpointerdown = (e) => {
    const row = rowFor(e)
    if (!row || e.button !== 0 || !e.target.closest('.idx') || e.shiftKey || e.ctrlKey) return
    e.preventDefault()
    anchor = item(row)
    select([anchor])
    range = e.pointerId
    box.focus({ preventScroll: true })
    box.setPointerCapture(range)
  }
  let rangeScroll
  box.onpointermove = (e) => {
    if (range !== e.pointerId) return
    clearInterval(rangeScroll)
    const update = () => {
      const bounds = box.getBoundingClientRect()
      scroll(box, Math.max(bounds.top, Math.min(bounds.bottom, e.clientY)))
      const row =
        Array.from(box.children).find((r) => r.getBoundingClientRect().bottom >= e.clientY) ||
        box.lastElementChild
      if (row) span(item(row))
    }
    update()
    const b = box.getBoundingClientRect()
    if (e.clientY < b.top + 25 || e.clientY > b.bottom - 25) rangeScroll = setInterval(update, 60)
  }
  box.onlostpointercapture = () => {
    clearInterval(rangeScroll)
    range = undefined
  }
  box.ondragstart = (e) => {
    const row = rowFor(e)
    if (!row || range !== undefined || e.target.closest('button')) return e.preventDefault()
    const t = item(row)
    if (!selection.has(t)) select([t])
    drag = { p, items: [...selection] }
    e.dataTransfer.setData('mimi/queue', 'move')
    e.dataTransfer.effectAllowed = 'copyMove'
  }
  box.ondragend = cleanup
  window.addEventListener('blur', cleanup)
  function position(e) {
    const row = rowFor(e)
    if (!row || !box.contains(row)) return p.q.length
    const b = row.getBoundingClientRect()
    return p.q.indexOf(item(row)) + Number(e.clientY > b.top + b.height / 2)
  }
  p.el.addEventListener(
    'dragover',
    (e) => {
      if (!drag || !e.dataTransfer.types.includes('mimi/queue')) return
      e.stopImmediatePropagation()
      e.preventDefault()
      e.dataTransfer.dropEffect = e.ctrlKey ? 'copy' : 'move'
      const at = position(e)
      marker?.classList.remove('queueBefore', 'queueAfter')
      marker = box.children[at] || box.lastElementChild || p.el.querySelector('.drop')
      marker.classList.add(box.children[at] ? 'queueBefore' : 'queueAfter')
      clearInterval(scrolling)
      scroll(box, e.clientY)
      scrolling = setInterval(() => scroll(box, e.clientY), 50)
    },
    true,
  )
  p.el.addEventListener('dragleave', (e) => {
    if (drag && !p.el.contains(e.relatedTarget)) {
      clearInterval(scrolling)
      marker?.classList.remove('queueBefore', 'queueAfter')
    }
  })
  p.el.addEventListener(
    'drop',
    (e) => {
      if (!drag || !e.dataTransfer.types.includes('mimi/queue')) return
      e.preventDefault()
      e.stopImmediatePropagation()
      const { p: src, items } = drag
      cleanup()
      const added = transfer(src, p, items, position(e), e.ctrlKey)
      select(added)
      anchor = added[0]
      box.focus({ preventScroll: true })
    },
    true,
  )
  return {
    paint,
    choose(items) {
      select(items)
      anchor = items[0]
      box.focus({ preventScroll: true })
      box.querySelector('.chosen')?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
    },
    clear: () => remove(new Set(p.q)),
    bind(row, t, play) {
      row.setAttribute('aria-haspopup', 'menu')
      row.onclick = (e) => {
        if (e.shiftKey) span(t)
        else {
          anchor = t
          if (e.ctrlKey)
            select(selection.has(t) ? [...selection].filter((x) => x !== t) : [...selection, t])
          else select([t])
        }
      }
      row.ondblclick = (e) => {
        if (!e.ctrlKey && !e.shiftKey && !e.target.closest('button,.idx')) play()
      }
      row.onkeydown = (e) => {
        if (e.key === 'Enter' && e.target === row) play()
      }
      row.querySelector('.x').onclick = (e) => {
        e.stopPropagation()
        remove(new Set([t]))
      }
    },
  }
}
