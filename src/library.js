import { tr } from './i18n.js'
import { foldersFor, revise } from '../desktop/catalog.cjs'
import { $, show, esc, btn, msg, icon } from './ui.js'
import { extensions, mime } from '../desktop/media.cjs'
const native = window.mimi
function db(action, arg) {
  return new Promise((resolve, reject) => {
    const req = indexedDB.open('mimi-playlists', 1)
    req.onupgradeneeded = () =>
      req.result.createObjectStore('lists', { autoIncrement: true, keyPath: 'id' })
    req.onerror = reject
    req.onsuccess = () => {
      const d = req.result,
        tr = d.transaction('lists', 'readwrite'),
        store = tr.objectStore('lists')
      const op = store[action](arg)
      tr.oncomplete = () => {
        d.close()
        resolve(op.result)
      }
      tr.onabort = () => {
        d.close()
        reject(tr.error)
      }
    }
  })
}
export function fromFiles(files) {
  if (native) return native.drop(Array.from(files))
  return Array.from(files)
    .filter((f) => mime(f.name) || f.type.startsWith('audio/'))
    .map((file) => ({ name: file.name, file }))
}
export function pick(single = false) {
  if (native) return native.pick(single)
  return new Promise((resolve) => {
    const input = document.createElement('input')
    input.type = 'file'
    input.accept = 'audio/*,' + extensions.map((x) => '.' + x).join(',')
    input.multiple = !single
    input.onchange = () => resolve(fromFiles(input.files))
    input.oncancel = () => resolve([])
    input.click()
  })
}
const fail = () =>
  msg(tr('プレイリストを読み書きできませんでした。空き容量やアクセス権を確認してください'))
export function pack(t) {
  const { sample, art, name, sec, id } = t
  return {
    clip: t.clip,
    alias: t.alias,
    web: t.web,
    sample,
    art,
    name,
    sec,
    id,
    ...(native && id ? { size: t.size, mtime: t.mtime, missing: !!t.missing } : {}),
    ...(!sample && !native ? { file: t.file } : {}),
  }
}
const inbox = '未分類'
const folderLabel = (f) => (f === inbox ? tr(inbox) : f)
const folderKey = 'mimi.folders.v1'
async function catalog(kind) {
  const all = native
    ? await native.catalog()
    : { lists: await db('getAll'), folders: JSON.parse(localStorage.getItem(folderKey) || '{}') }
  const folders = foldersFor(all.lists, all.folders, kind)
  const lists = all.lists.map(({ id, name, folder, q, mix, count, panes }) => ({
    id,
    name,
    folder: folder || inbox,
    count: count ?? q.length,
    panes: panes ?? mix?.length,
  }))
  if (kind === 'lists')
    window.dispatchEvent(new CustomEvent('mimi-catalog', { detail: lists.filter((l) => !l.panes) }))
  return { folders, items: lists.filter((l) => !!l.panes === (kind === 'sets')) }
}
function editBrowser(action) {
  return new Promise((resolve, reject) => {
    const req = indexedDB.open('mimi-playlists', 1)
    req.onerror = reject
    req.onsuccess = () => {
      const d = req.result,
        tr = d.transaction('lists', 'readwrite'),
        store = tr.objectStore('lists')
      const read = store.getAll()
      read.onsuccess = () => {
        try {
          const result = revise(read.result, JSON.parse(localStorage.getItem(folderKey) || '{}'), action)
          result.lists.forEach((row, i) => {
            if (row !== read.result[i]) store.put(row)
          })
          localStorage.setItem(folderKey, JSON.stringify(result.folders))
        } catch (err) {
          tr.abort()
          reject(err)
        }
      }
      tr.oncomplete = () => {
        d.close()
        resolve()
      }
      tr.onabort = () => {
        d.close()
        reject(tr.error)
      }
    }
  })
}
const load = (id) => (native ? native.open(id) : db('get', id))
async function saveItem(item) {
  if (native) await native.save(item)
  else await db('put', item)
}
export async function library(p, save) {
  if (save && !p.q.length) return msg(tr('キューが空です'))
  try {
    if (!save) return await manage('lists', p)
    const { items, folders } = await catalog('lists')
    const note = native
      ? tr('音声は元の場所を参照します。')
      : tr('音声もブラウザーにコピーします。サイトデータを消去するとリストも消えます。')
    const dlg = show(
      tr('プレイリストを保存'),
      `<form class="saveform">
    <label>${tr('フォルダー')}<input type="text" list="folders" name="folder" maxlength="80" placeholder="${tr(inbox)}"></label>
    <datalist id="folders">${folders
      .filter((f) => f !== inbox)
      .map((f) => '<option value="' + esc(f) + '">')
      .join('')}</datalist>
    <label>${tr('リスト名')}<input type="text" name="title" maxlength="150" required autofocus></label>
    <label class="flex"><input type="checkbox" checked>${tr('現在のEQをリスト全体の設定として保存')}</label>
    <p class="dim">${note}</p><button class="primary">${tr('保存')}</button></form>`,
    )
    const form = $('form', dlg)
    form.elements.folder.value = p.collection?.folder === inbox ? '' : p.collection?.folder || ''
    form.elements.title.value = (p.collection?.name || p.q[0].alias || p.q[0].name).slice(0, 150)
    form.onsubmit = async (e) => {
      e.preventDefault()
      const name = form.elements.title.value.trim(),
        folder = form.elements.folder.value.trim() || inbox
      if (!name) return form.elements.title.focus()
      const found = items.find((l) => l.folder === folder && l.name === name)
      if (found && !confirm('「' + name + tr('」を上書きしますか？'))) return
      const item = {
        name,
        folder,
        q: p.q.map(pack),
        eq: $('[type=checkbox]', form).checked ? p.eq.snapshot() : null,
      }
      if (found) item.id = found.id
      $('button', form).disabled = true
      try {
        await saveItem(item)
        const latest = await catalog('lists')
        p.collection = latest.items.find((l) => l.name === name && l.folder === folder)
        dlg.close()
        msg('「' + name + tr('」を保存しました'))
      } catch {
        $('button', form).disabled = false
        $('p', form).textContent = tr('保存できません。空き容量やアクセス権を確認してください')
      }
    }
  } catch {
    fail()
  }
}
export async function sets(panes, restore) {
  try {
    await manage('sets', null, panes, restore)
  } catch {
    fail()
  }
}
async function manage(kind, p, panes, restore) {
  const isSet = kind === 'sets',
    noun = isSet ? tr('セット') : tr('プレイリスト')
  let { items, folders } = await catalog(kind),
    active = '',
    drag = null
  const dlg = show(
    noun,
    `
 <div class="manageBody">
  ${
    isSet
      ? `<form class="storeSet">
    <input type="text" required maxlength="80" placeholder="${tr('今の組み合わせに名前を付ける')}" aria-label="${tr('セット名')}">
    <button class="primary">${icon('save')}${tr('セットを保存')}</button>
   </form>`
      : ''
  }
  <div class="catalogTop">
   <label class="find">${icon('search')}<input type="search" aria-label="${tr('名前で検索')}" placeholder="${tr('名前で検索')}"></label>
   <button class="makeFolder boxed">${icon('plus')}${tr('フォルダー')}</button>
  </div>
  <div class="catalog">
   <div class="directories"><div class="folderList"></div><div class="folderTools"></div></div>
   <div class="catalogItems"></div>
  </div>
  <p role="status" class="manageHint"></p>
 </div>
 <div class="editLayer" hidden></div>`,
    'manager',
  )
  const r = (s) => $(s, dlg),
    find = r('[type=search]'),
    hint = r('.manageHint'),
    layer = r('.editLayer'),
    body = r('.manageBody')
  const dirs = r('.folderList'),
    tools = r('.folderTools'),
    rows = r('.catalogItems')
  let feedback
  function note(text) {
    clearTimeout(feedback)
    hint.textContent = text
    if (text) feedback = setTimeout(defaultHint, 4200)
  }
  function defaultHint() {
    hint.textContent = isSet
      ? native
        ? tr('選ぶと停止状態で復元します。保存先は左で選択でき、「すべて」では未分類に入ります。')
        : tr('保存すると音声もブラウザーにコピーします。')
      : tr('選ぶとこのペインに開きます。左のフォルダーにドラッグして移動できます。')
  }
  function cancelEdit() {
    layer.hidden = true
    layer.replaceChildren()
    body.inert = false
    r('.dialogHead').inert = false
    find.focus()
  }
  dlg.oncancel = (e) => {
    if (!layer.hidden) {
      e.preventDefault()
      cancelEdit()
    }
  }
  function editor(item, from) {
    const editing = !!item
    const title = editing ? noun + tr('の編集') : from ? tr('フォルダー名を変更') : tr('新規フォルダー')
    body.inert = true
    r('.dialogHead').inert = true
    layer.innerHTML = `<form class="saveform"><h3>${title}</h3><label>${tr('名前')}<input type="text" maxlength="${editing ? 150 : 80}" required></label>
  ${editing ? `<label>${tr('移動先')}<select>` + folders.map((f) => '<option value="' + esc(f) + '">' + esc(folderLabel(f)) + '</option>').join('') + '</select></label>' : ''}
  <p role="alert"></p><div class="actions"><button class="cancel" type="button">${tr('キャンセル')}</button><button class="primary">${from || editing ? tr('保存') : tr('作成')}</button></div></form>`
    layer.hidden = false
    const input = $('input', layer)
    input.value = item?.name || from || ''
    if (editing) $('select', layer).value = item.folder
    input.focus()
    input.select()
    $('.cancel', layer).onclick = cancelEdit
    $('form', layer).onsubmit = async (e) => {
      e.preventDefault()
      const name = input.value.trim(),
        folder = editing ? $('select', layer).value : null
      if (!name) return input.focus()
      const action = editing
        ? { type: 'edit', name, folder, id: item.id }
        : { type: from ? 'renameFolder' : 'createFolder', name, from }
      if (from && from === name) return cancelEdit()
      $('.primary', layer).disabled = true
      try {
        await edit(action)
        cancelEdit()
      } catch (err) {
        $('.primary', layer).disabled = false
        $('p', layer).textContent = String(err).includes('duplicate')
          ? tr('その名前はすでに使われています')
          : tr('変更を保存できませんでした')
      }
    }
  }
  async function reload() {
    const data = await catalog(kind)
    items = data.items
    folders = data.folders
    if (!folders.includes(active)) active = ''
    draw()
  }
  async function edit(action) {
    action.kind = kind
    if (native) await native.edit(action)
    else await editBrowser(action)
    if (action.type === 'edit') {
      if (active) active = action.folder
    } else active = action.type === 'removeFolder' ? '' : action.name
    find.value = ''
    await reload()
    note(
      action.type === 'edit'
        ? '「' +
            action.name +
            (tr('」を') + ' ') +
            folderLabel(action.folder) +
            (' ' + tr('に保存しました'))
        : tr('フォルダーを更新しました'),
    )
  }
  function renderRows() {
    const key = find.value.toLocaleLowerCase().trim()
    const shown = items.filter(
      (l) => (!active || l.folder === active) && l.name.toLocaleLowerCase().includes(key),
    )
    rows.replaceChildren()
    if (!shown.length)
      rows.innerHTML =
        '<div class="none">' +
        icon(isSet ? 'layers' : 'list') +
        '<span>' +
        (key
          ? tr('該当する名前はありません')
          : isSet
            ? tr('セットがありません')
            : tr('プレイリストがありません')) +
        '</span></div>'
    for (const item of shown) {
      const row = document.createElement('div')
      row.className = 'savedRow'
      row.draggable = true
      row.innerHTML =
        icon('grip') +
        `<button class="choose grow" title="${esc(item.name)}"><span class="grow"><b class="cut">${esc(item.name)}</b><small class="cut">${esc(folderLabel(item.folder))}${isSet ? '　·　' + item.panes + (' ' + tr('ペイン')) : ''}</small></span><span class="count">${item.count} ${tr('件')}</span></button>` +
        btn('pencil', tr('名前変更・移動')) +
        btn('trash', tr('削除'))
      row.ondragstart = (e) => {
        drag = item
        e.dataTransfer.setData('application/x-mimi-entry', String(item.id))
        e.dataTransfer.effectAllowed = 'move'
        dlg.classList.add('dragging')
      }
      row.ondragend = endDrag
      $('.pencil', row).onclick = () => editor(item)
      $('.choose', row).onclick = async () => {
        try {
          if (
            !isSet &&
            p.q.some((t) => !t.sample) &&
            !confirm(tr('このペインのキューを入れ替えますか？ 未保存の変更は失われます'))
          )
            return
          const data = await load(item.id)
          if (!dlg.open || !rows.isConnected) return
          if (isSet) {
            if (restore(data) === false) return
          } else p.replace(data)
          dlg.close()
          if (data.q.some((x) => x.missing)) msg(tr('見つからないファイルは該当行から再指定できます'))
          else if (isSet) msg(tr('停止状態でセットを復元しました'))
        } catch {
          note(tr('開けませんでした'))
        }
      }
      $('.trash', row).onclick = async () => {
        if (!confirm(noun + '「' + item.name + tr('」を削除しますか？ 元の音声ファイルは残ります')))
          return
        try {
          if (native) await native.remove(item.id)
          else await db('delete', item.id)
          await reload()
        } catch {
          note(tr('削除できませんでした'))
        }
      }
      rows.append(row)
    }
  }
  function endDrag() {
    drag = null
    dlg.classList.remove('dragging')
    for (const b of dirs.children) b.classList.remove('target')
  }
  function draw() {
    const scroll = dirs.scrollTop
    dirs.replaceChildren()
    tools.replaceChildren()
    for (const folder of ['', ...folders]) {
      const b = document.createElement('button')
      b.setAttribute('aria-pressed', active === folder)
      b.dataset.folder = folder
      b.title = folderLabel(folder) || tr('すべて')
      const n = folder ? items.filter((l) => l.folder === folder).length : items.length
      b.innerHTML =
        icon(folder ? 'folder' : 'layers') +
        '<span class="grow cut">' +
        esc(folderLabel(folder) || tr('すべて')) +
        '</span><small>' +
        n +
        '</small>'
      b.onclick = () => {
        active = folder
        draw()
        rows.scrollTop = 0
      }
      if (folder) {
        b.ondragover = (e) => {
          if (!drag || drag.folder === folder) return
          e.preventDefault()
          e.dataTransfer.dropEffect = 'move'
          b.classList.add('target')
        }
        b.ondragleave = (e) => {
          if (!b.contains(e.relatedTarget)) b.classList.remove('target')
        }
        b.ondrop = async (e) => {
          e.preventDefault()
          const item = drag
          endDrag()
          if (!item || item.folder === folder) return
          try {
            await edit({ type: 'edit', id: item.id, name: item.name, folder })
          } catch (err) {
            note(
              String(err).includes('duplicate')
                ? tr('同名の項目があるため移動できません')
                : tr('移動できませんでした'),
            )
          }
        }
      }
      dirs.append(b)
    }
    if (active && active !== inbox) {
      tools.innerHTML =
        btn('pencil', tr('フォルダー名を変更'), '', tr('名前変更')) +
        btn('trash', tr('空のフォルダーを削除'))
      $('.pencil', tools).onclick = () => editor(null, active)
      $('.trash', tools).disabled = items.some((l) => l.folder === active)
      $('.trash', tools).onclick = () =>
        edit({ type: 'removeFolder', from: active }).catch(() => note(tr('削除できませんでした')))
    }
    dirs.scrollTop = scroll
    const selected = $('[aria-pressed=true]', dirs)
    selected?.scrollIntoView({ block: 'nearest' })
    if (isSet) {
      r('.storeSet button').title = tr('保存先') + '　' + folderLabel(active || inbox)
      r('.storeSet input').placeholder = '「' + folderLabel(active || inbox) + tr('」に保存するセット名')
    }
    renderRows()
  }
  find.oninput = renderRows
  r('.makeFolder').onclick = () => editor()
  if (isSet) {
    const form = r('.storeSet')
    form.onsubmit = async (e) => {
      e.preventDefault()
      const name = $('input', form).value.trim(),
        folder = active || inbox
      if (!name) return
      const found = items.find((l) => l.name === name && l.folder === folder)
      if (found && !confirm('「' + name + tr('」を上書きしますか？'))) return
      const q = panes.flatMap((p) => p.q.map(pack))
      if (!q.length) return note(tr('音声を追加してから保存してください'))
      const item = { name, folder, q, mix: panes.map((p) => p.snapshot()) }
      if (found) item.id = found.id
      $('button', form).disabled = true
      try {
        await saveItem(item)
        dlg.close()
        msg(tr('セット「') + name + tr('」を保存しました'))
      } catch {
        $('button', form).disabled = false
        note(tr('保存できません。空き容量をご確認ください'))
      }
    }
  }
  draw()
  defaultHint()
}
