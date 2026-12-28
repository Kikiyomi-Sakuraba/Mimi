import { tr } from './i18n.js'
import { $, btn, esc } from './ui.js'
import { copyRepairEQ, saveNow } from './profile.js'

const native = window.mimi
let panes = []
export function setupRepair(players) {
  panes = players
}
function queue() {
  return panes.flatMap((p) =>
    p.q
      .filter((t) => t.id && !t.web && !t.sample)
      .map(({ id, missing, size, mtime }) => ({ id, missing: !!missing, size, mtime })),
  )
}

function updateQueues(replacements, missing) {
  const files = new Map(replacements.map(({ id, track }) => [id, track]))
  const unavailable = new Set((missing || []).map((row) => row.id))
  for (const p of panes) {
    const current = p.track
    let changed = false
    for (let i = 0; i < p.q.length; i++) {
      const t = p.q[i]
      if (!t.id || t.web || t.sample) continue
      const file = files.get(t.id)
      if (file) {
        if (missing && !t.missing) continue
        p.q[i] = { ...file, alias: t.alias, clip: t.clip, art: t.art }
      } else if (unavailable.has(t.id) && !t.missing) {
        // Leave an already-open file playing if its drive goes offline.
        if (t === current && p.running) continue
        p.q[i] = { ...t, missing: true }
      } else continue
      changed = true
    }
    if (!changed) continue
    if (p.track !== current) {
      const time = p.pendingPosition || p.audio.currentTime
      p.load(p.i, false, undefined, { time })
    } else p.rows()
    p.readMetadata()
  }
}
const basename = (path) => path.split(/[\\/]/).pop()
const eligible = (row) =>
  row.status !== 'missing' && (row.explicit || row.status === 'match' || row.status === 'unknown')
const statusText = {
  match: tr('サイズ・更新日時が一致'),
  unknown: tr('名前と階層のみ一致'),
  mismatch: tr('サイズまたは更新日時が異なります'),
  missing: tr('見つかりません'),
}
const pathLine = (path) => `<div class="repairPath" dir="auto">${esc(path)}</div>`
const button = (id, text, primary = false) =>
  `<button id="${id}" class="${primary ? 'primary' : 'boxed'}">${esc(text)}</button>`

function modal() {
  const dlg = document.createElement('dialog')
  dlg.className = 'fileRepair'
  dlg.setAttribute('aria-labelledby', 'repairTitle')
  dlg.innerHTML = `<div class="flex dialogHead"><h3 class="grow" id="repairTitle">${tr('音源の参照先を修正')}</h3>${btn('x', tr('閉じる'))}</div>
 <div class="repairBody"></div><div class="repairFooter"></div>`
  const r = (s) => $(s, dlg)
  const body = r('.repairBody')
  const footer = r('.repairFooter')
  const x = r('.x')
  x.onclick = () => dlg.close()
  dlg.onclose = () => dlg.remove()
  dlg.onpaste = (e) => e.stopPropagation()
  document.body.append(dlg)
  dlg.showModal()
  function content(html, actions = '') {
    body.innerHTML = html
    body.scrollTop = 0
    footer.innerHTML = actions
  }
  function done(text, backup) {
    content(
      `<p role="status">${esc(text)}</p>${backup ? tr('バックアップ先') + pathLine(backup) : ''}`,
      button('repairClose', tr('閉じる'), true),
    )
    r('#repairClose').onclick = () => dlg.close()
  }
  let busy = false
  dlg.oncancel = (e) => {
    if (busy) e.preventDefault()
  }
  async function perform(fn, fallback) {
    if (busy) return
    busy = true
    x.disabled = true
    body.inert = footer.inert = true
    dlg.setAttribute('aria-busy', 'true')
    try {
      await fn()
    } catch {
      done(tr('修正を完了できません。保存先とファイルを確認して、再確認してください。'))
      if (fallback) {
        footer.insertAdjacentHTML('afterbegin', button('repairSingle', tr('この行だけ')))
        r('#repairSingle').onclick = () => {
          dlg.close()
          fallback()
        }
      }
    } finally {
      busy = false
      x.disabled = false
      dlg.removeAttribute('aria-busy')
      body.inert = footer.inert = false
    }
  }
  function preview(plan, one, original) {
    const { rows, token } = plan
    if (!rows.length) return done(tr('参照切れはありません'))
    const allowSingle = one && !rows.some((row) => row.explicit && row.status === 'missing')
    const hasSaved = rows.some((row) => row.lists.length || row.sets.length)
    const hasEq = rows.some((row) => row.eq)
    content(
      `<div class="repairRoots"><b>${tr('以前の場所')}</b>${pathLine(plan.oldRoot)}<b>${tr('新しい場所')}</b>${pathLine(plan.newRoot)}</div>
   <label class="repairOption"><input type="checkbox" id="repairSaved" ${hasSaved ? '' : 'disabled'}>${tr('保存済みのプレイリスト・セットにも反映')}</label>
   ${hasEq ? `<label class="repairOption"><input type="checkbox" id="repairEQ">${tr('曲別EQを引き継ぐ（既存のEQは保持）')}</label>` : ''}
   <div class="repairControls"><b>${tr('修正するファイル')}</b><div><button id="repairAll">${tr('全選択')}</button><button id="repairNone">${tr('選択を解除')}</button></div></div>
   <div class="repairList">
     ${rows
       .map(
         (
           row,
           i,
         ) => `<label data-status="${row.status}"><span class="repairItem"><input type="checkbox" data-row="${i}"><b>${esc(basename(row.file))}</b><small>${row.explicit ? tr('手動で指定') : ''}${row.explicit && row.status === 'unknown' ? '' : (row.explicit ? ' · ' : '') + esc(statusText[row.status])}${row.eq ? ' · EQ' : ''}</small></span>
     ${pathLine(row.file)}${row.target ? pathLine('→ ' + row.target) : ''}</label>`,
       )
       .join('')}
   </div>
   <div class="repairStats" role="status"></div>
   <details class="repairAffected" hidden><summary>${tr('変更されるプレイリストとセット')}</summary><ul></ul></details>
   <p class="repairNote">${tr('全ペインのキューが対象です。適用前にデータをバックアップします。')}</p>`,
      (allowSingle ? button('repairSingle', tr('この行だけ')) : button('repairBack', tr('戻る'))) +
        button('repairApply', tr('選択した参照先を修正'), true),
    )
    const checks = Array.from(dlg.querySelectorAll('[data-row]'))
    const titles = new Map(plan.titles)
    const saved = r('#repairSaved')
    const eq = r('#repairEQ')
    const apply = r('#repairApply')
    function selected() {
      return rows.filter((row, i) => checks[i].checked && !checks[i].disabled)
    }
    function refresh() {
      const choices = selected()
      apply.disabled = !choices.length
      if (eq) eq.disabled = !choices.some((row) => row.eq)
      const listIds = new Set(saved.checked ? choices.flatMap((row) => row.lists) : [])
      const setIds = new Set(saved.checked ? choices.flatMap((row) => row.sets) : [])
      const affected = r('.repairAffected')
      affected.hidden = !(listIds.size || setIds.size)
      const names = (ids, label) =>
        [...ids].map((id) => '<li>' + label + ' · ' + esc(titles.get(id) || id) + '</li>').join('')
      r('.repairAffected ul').innerHTML = names(listIds, tr('プレイリスト')) + names(setIds, tr('セット'))
      const counts = [
        [tr('選択中'), choices.length],
        [tr('キュー内'), choices.reduce((n, row) => n + row.uses, 0)],
        [tr('プレイリスト'), listIds.size],
        [tr('セット'), setIds.size],
        [tr('修正不可'), rows.filter((row) => !eligible(row)).length],
      ]
      r('.repairStats').innerHTML = counts
        .map(([label, n]) => `<span>${label} <b>${n}</b></span>`)
        .join('')
    }
    function scope() {
      checks.forEach((c, i) => {
        const row = rows[i],
          disabled = !eligible(row) || (!row.uses && !saved.checked)
        if (disabled) c.checked = false
        else if (c.disabled) c.checked = row.explicit || row.status === 'match'
        c.disabled = disabled
      })
      refresh()
    }
    for (const c of checks) {
      c.disabled = true
      c.onchange = refresh
    }
    saved.onchange = scope
    scope()
    for (const key of ['repairAll', 'repairNone']) {
      r('#' + key).onclick = () => {
        checks.forEach((c) => {
          c.checked = !c.disabled && key === 'repairAll'
        })
        refresh()
      }
    }
    if (allowSingle)
      r('#repairSingle').onclick = () => {
        dlg.close()
        one()
      }
    else r('#repairBack').onclick = () => perform(scan)
    apply.onclick = () =>
      perform(async () => {
        const ids = selected().map((row) => row.id)
        if (!ids.length) return
        await saveNow()
        if (JSON.stringify(queue()) !== JSON.stringify(original)) throw Error('Queue changed')
        const result = await native.repair('apply', {
          token,
          ids,
          saved: saved.checked,
          eq: !!eq?.checked && !eq.disabled,
        })
        try {
          copyRepairEQ(result.eqCopies)
          updateQueues(result.replacements)
          await saveNow()
          done(tr('参照先を修正しました') + ' · ' + ids.length, result.backup)
        } catch {
          done(tr('修正後の状態を保存できませんでした。バックアップを確認してください。'), result.backup)
        }
      })
  }
  async function scan(move = false) {
    content(`<p role="status">${tr('音源の場所を確認しています…')}</p>`)
    const before = queue()
    const { missing, folders, recovered } = await native.repair('scan', { queue: before })
    if (JSON.stringify(queue()) !== JSON.stringify(before)) throw Error('Queue changed')
    updateQueues(recovered, missing)
    content(
      `
   ${recovered.length ? `<p>${tr('再接続した音源')} · ${recovered.length}</p>` : ''}
   ${
     missing.length
       ? `<p>${tr('見つからない音源')} · ${missing.length}</p>
    <div class="repairList" tabindex="0">${missing.map((row) => `<div><b>${esc(basename(row.file))}</b>${row.conflict ? ' · ' + statusText.mismatch : row.inaccessible ? ' · ' + tr('ファイルを開けません。形式やアクセス権を確認してください') : ''}${pathLine(row.file)}</div>`).join('')}</div>
    ${missing.some((row) => row.conflict) ? `<p class="repairNote">${tr('見つからないファイルは該当行から再指定できます')}</p>` : ''}
    ${
      folders.length
        ? `<label class="repairFolder">${tr('移動前のフォルダー')}<select id="repairOldRoot">${folders.map((path, i) => `<option value="${i}">${esc(path)}</option>`).join('')}</select></label>
    <p class="repairNote">${tr('新しい場所で同じ階層と名前の音源を探します。外付けドライブは接続してから再確認してください。')}</p>`
        : ''
    }`
       : `<p role="status">${tr('参照切れはありません')}</p>`
   }`,
      button('repairCheck', tr('再確認')) +
        (missing.length && folders.length ? button('repairBrowse', tr('移転先を選択'), true) : ''),
    )
    r('#repairCheck').onclick = () => perform(scan)
    const browse = r('#repairBrowse')
    if (browse) {
      const root = r('#repairOldRoot')
      const update = () => (root.title = folders[root.value])
      root.onchange = update
      update()
      browse.onclick = () =>
        perform(async () => {
          await saveNow()
          const original = queue()
          const plan = await native.repair('preview', { queue: original, oldRoot: folders[root.value] })
          if (plan) preview(plan, undefined, original)
        })
      if (move)
        requestAnimationFrame(() => {
          if (dlg.open) root.focus()
        })
    }
  }
  return { dlg, perform, preview, scan, content }
}
export function checkFiles(move) {
  if (!native?.repair || $('dialog.fileRepair[open]')) return
  const view = modal()
  view.perform(() => view.scan(move))
}
export async function suggestRepair(t, other, one) {
  if (
    !native?.repair ||
    !t.id ||
    !other.id ||
    t.id === other.id ||
    document.body.classList.contains('compact')
  )
    return one()
  if ($('dialog.fileRepair[open]')) return
  const view = modal()
  await view.perform(async () => {
    view.content(`<p>${tr('音源の場所を確認しています…')}</p>`)
    await saveNow()
    const original = queue()
    const plan = await native.repair('preview', { queue: original, oldId: t.id, newId: other.id })
    if (
      !plan ||
      (plan.rows.length === 1 &&
        eligible(plan.rows[0]) &&
        plan.rows[0].uses === 1 &&
        !plan.rows[0].eq &&
        !plan.rows[0].lists.length &&
        !plan.rows[0].sets.length)
    ) {
      view.dlg.close()
      one()
    } else view.preview(plan, one, original)
  }, one)
}
