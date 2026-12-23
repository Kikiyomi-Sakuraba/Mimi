// These edits change labels only. Never reopen or rewrite the media in a saved queue.
const inbox = '未分類'
const groupOf = (item) => (item.mix?.length || item.panes ? 'sets' : 'lists')
function foldersFor(lists, folders, kind) {
  return [
    ...new Set([
      inbox,
      ...(folders?.[kind] || []),
      ...lists.filter((l) => groupOf(l) === kind).map((l) => l.folder || inbox),
    ]),
  ]
}
function revise(lists, folders, action) {
  const { kind, id, from, type } = action
  if (!['sets', 'lists'].includes(kind)) throw Error('invalid category')
  const current = foldersFor(lists, folders, kind)
  const belongs = (l) => groupOf(l) === kind
  const name = action.name?.trim(),
    folder = action.folder?.trim() || inbox
  let names = current.slice()
  if (type === 'edit') {
    const existing = lists.find((l) => l.id === id && belongs(l))
    if (!existing || !name || name.length > 150 || folder.length > 80) throw Error('invalid name')
    if (lists.some((l) => belongs(l) && l.id !== id && l.name === name && (l.folder || inbox) === folder))
      throw Error('duplicate')
    lists = lists.map((l) => (l.id === id ? { ...l, name, folder } : l))
    if (!names.includes(folder)) names.push(folder)
  } else if (type === 'createFolder' || type === 'renameFolder') {
    if (!name || name.length > 80 || names.includes(name)) throw Error('duplicate')
    if (type === 'createFolder') names.push(name)
    else {
      if (from === inbox || !names.includes(from)) throw Error('invalid folder')
      names = names.map((n) => (n === from ? name : n))
      lists = lists.map((l) => (belongs(l) && l.folder === from ? { ...l, folder: name } : l))
    }
  } else if (type === 'removeFolder') {
    if (from === inbox || lists.some((l) => belongs(l) && l.folder === from)) throw Error('not empty')
    names = names.filter((n) => n !== from)
  } else throw Error('invalid operation')
  return { lists, folders: { ...folders, [kind]: names } }
}
module.exports = { foldersFor, revise }
