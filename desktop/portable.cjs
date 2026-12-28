const fs = require('node:fs/promises')
const path = require('node:path')
const { randomUUID } = require('node:crypto')
const { tr } = require('./i18n.cjs')

// portable.ini is an opt-in marker only. Never resolve paths from it or the working directory.
async function portableRoot(app) {
  const base = app.isPackaged ? path.dirname(app.getPath('exe')) : app.getAppPath()
  const marker = path.join(base, 'portable.ini')
  try {
    if (!(await fs.lstat(marker)).isFile()) throw Error('Invalid marker')
    return base
  } catch (cause) {
    if (cause.code === 'ENOENT') return null
    throw Error(
      tr('portable.ini を確認できません。Mimi.exe と同じ場所に通常のファイルとして置いてください。') +
        '\n' +
        marker,
      { cause },
    )
  }
}

async function preparePortableData(dir) {
  try {
    await fs.mkdir(dir, { recursive: true })
    if (!(await fs.lstat(dir)).isDirectory()) throw Error('Invalid Data directory')
    // Access checks alone can miss Windows ACL restrictions. Probe with a new file only.
    const probe = path.join(dir, '.mimi-' + randomUUID())
    const handle = await fs.open(probe, 'wx', 0o600)
    try {
      await handle.writeFile('1')
    } finally {
      try {
        await handle.close()
      } finally {
        await fs.unlink(probe)
      }
    }
  } catch (cause) {
    throw Error(
      tr(
        'ポータブル用の Data に書き込めません。Mimi のフォルダーを書き込み可能な場所へ移し、再起動してください。',
      ) +
        '\n' +
        dir,
      { cause },
    )
  }
}
module.exports = { portableRoot, preparePortableData }
