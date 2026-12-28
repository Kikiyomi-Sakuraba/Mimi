const repo = 'https://github.com/Kikiyomi-Sakuraba/Mimi'
const site = 'https://kikiyomi-sakuraba.github.io/Mimi/'
const links = {
  repo,
  firefox: 'https://addons.mozilla.org/firefox/addon/mimi-companion/',
  chrome: 'https://chromewebstore.google.com/detail/mimi-companion/mmhfmoblkiahndlcaedelicofjcpdlbn',
  site,
  issues: repo + '/issues',
  releases: repo + '/releases',
  privacy: site + 'privacy/',
}
const parts = (v) => v.split('.').map(Number)
function compare(a, b) {
  const x = parts(a),
    y = parts(b)
  return x[0] - y[0] || x[1] - y[1] || x[2] - y[2]
}
function select(rows, current, preview) {
  if (!Array.isArray(rows)) throw Error('invalid')
  const candidates = rows
    .filter(
      (r) => !r.draft && (preview || !r.prerelease) && /^v\d{1,8}\.\d{1,8}\.\d{1,8}$/.test(r.tag_name),
    )
    .map((r) => ({
      version: r.tag_name.slice(1),
      notes: String(r.body || '').slice(0, 5000),
      preview: !!r.prerelease,
    }))
    .sort((a, b) => compare(b.version, a.version))
  return candidates.find((r) => compare(r.version, current) > 0) || null
}
function releaseHandlers(dir) {
  const { shell, app, clipboard } = require('electron')
  const fs = require('node:fs/promises'),
    path = require('node:path')
  const file = path.join(dir, 'updates.json'),
    version = require('../package.json').version
  const files = {
    guide: 'README.txt',
    browser: 'BROWSER.txt',
    license: 'Mimi-LICENSE.txt',
    credits: 'resources/app/dist/NOTICE.txt',
    history: 'CHANGELOG.md',
  }
  const prefs = { auto: false, preview: false, last: 0 }
  const ready = fs
    .readFile(file, 'utf8')
    .then(JSON.parse)
    .then((p) => {
      prefs.auto = p.auto === true
      prefs.preview = p.preview === true
      prefs.last = Number(p.last) || 0
    })
    .catch(() => {})
  let busy = false
  return {
    async about(action, arg) {
      await ready
      if (action === 'prefs') return { ...prefs }
      if (action === 'save') {
        const next = { ...prefs, auto: arg.auto === true, preview: arg.preview === true }
        await fs.writeFile(file, JSON.stringify(next))
        Object.assign(prefs, next)
        return true
      }
      if (action === 'copy') {
        clipboard.writeText(
          [
            'Mimi ' + version,
            process.platform + ' ' + process.arch + ' ' + require('node:os').release(),
            'Electron ' + process.versions.electron,
            'Chromium ' + process.versions.chrome,
            app.getLocale(),
          ].join('\n'),
        )
        return true
      }
      if (action === 'open' && typeof arg === 'string') {
        if (Object.hasOwn(links, arg)) return shell.openExternal(links[arg])
        if (Object.hasOwn(files, arg)) {
          const fileName = app.isPackaged
            ? files[arg]
            : { license: 'LICENSE', credits: 'dist/NOTICE.txt' }[arg] || files[arg]
          return shell.openPath(
            path.join(app.isPackaged ? path.dirname(process.execPath) : app.getAppPath(), fileName),
          )
        }
      }
      if (action !== 'check' || busy) return
      if (arg === true && (!prefs.auto || Date.now() - prefs.last < 86400000)) return
      busy = true
      try {
        prefs.last = Date.now()
        await fs.writeFile(file, JSON.stringify(prefs))
        const res = await fetch(
          'https://api.github.com/repos/Kikiyomi-Sakuraba/Mimi/releases?per_page=100',
          {
            headers: { 'User-Agent': 'Mimi-Update' },
            redirect: 'error',
            signal: AbortSignal.timeout(10000),
          },
        )
        if (!res.ok) throw Error('offline')
        return { latest: select(await res.json(), version, prefs.preview) }
      } finally {
        busy = false
      }
    },
  }
}
module.exports = { select, releaseHandlers }
