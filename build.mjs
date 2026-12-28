import { build } from 'esbuild'
import { readFile, writeFile, mkdir } from 'node:fs/promises'
const read = (file) => readFile(file, 'utf8')
async function bundle(entry, define = {}) {
  const { outputFiles } = await build({
    entryPoints: ['src/' + entry],
    bundle: true,
    write: false,
    minify: true,
    target: 'chrome116',
    define,
    legalComments: 'inline',
  })
  return outputFiles[0].text
}
await mkdir('dist', { recursive: true })
const helper = (await read('desktop/site.cjs')).split('module.exports')[0].trim()
if (!(await read('firefox/background.js')).includes(helper))
  throw Error('Sync site matching in firefox/background.js')
const messages = JSON.parse(await read('desktop/locales.json'))
const popupSource =
  (await read('firefox/popup.html')) +
  (await read('firefox/background.js')) +
  (await read('src/popup.js'))
const popupMessages = Object.fromEntries(
  Object.entries(messages).filter(([key]) => popupSource.includes(key)),
)
await build({
  entryPoints: ['src/popup.js'],
  outfile: 'firefox/popup.js',
  bundle: true,
  format: 'iife',
  target: 'firefox115',
  define: { POPUP_MESSAGES: JSON.stringify(popupMessages) },
})
for (const [locale, message] of Object.entries({
  ja: 'Mimiで選んだ動画をブラウザーの専用タブで再生します。',
  en: 'Play videos selected in Mimi in dedicated browser tabs.',
  zh_CN: '在浏览器专用标签页中播放 Mimi 选择的视频。',
  zh_TW: '在瀏覽器專用分頁中播放 Mimi 選取的影片。',
  ko: 'Mimi에서 선택한 동영상을 브라우저 전용 탭에서 재생합니다.',
})) {
  for (const folder of ['firefox', 'chrome']) {
    const path = folder + '/_locales/' + locale
    await mkdir(path, { recursive: true })
    await writeFile(path + '/messages.json', JSON.stringify({ description: { message } }, null, 2))
  }
}
await build({
  entryPoints: ['src/firefox.js'],
  outfile: 'firefox/player.js',
  bundle: true,
  format: 'iife',
  target: 'firefox115',
  legalComments: 'none',
})
const worker = await bundle('peaks.worker.js')
const app = await bundle('app.js', { WORKER_SOURCE: JSON.stringify(worker) })
const styles = ['styles', 'update', 'personal', 'sleep', 'menu', 'help', 'repair', 'alarm', 'companion-setup', 'toolbar']
const style = (await Promise.all(styles.map(name => read('src/' + name + '.css')))).join('\n')
const template = await read('src/template.html')
const notice =
  'Mediabunny 1.66.8 © Vanilagy and contributors, MPL-2.0. Source: https://registry.npmjs.org/mediabunny/-/mediabunny-1.66.8.tgz\n' +
  (await read('node_modules/mediabunny/LICENSE'))
const browser = template
  .replace('/*STYLE*/', () => style)
  .replace('/*PROGRAM*/', () => app.replaceAll(/<\/script/gi, '<\\/script'))
await writeFile('dist/Mimi.html', browser + '\n<!-- ' + notice.replaceAll('--', '—') + ' -->\n')
await writeFile('dist/NOTICE.txt', notice)
await writeFile(
  'dist/index.html',
  template
    .replace('<style>/*STYLE*/</style>', '<link rel="stylesheet" href="/styles.css">')
    .replace('<script>/*PROGRAM*/</script>', '<script src="/app.js"></script>'),
)
await writeFile('dist/styles.css', style)
await writeFile('dist/app.js', app)
await build({
  entryPoints: ['node_modules/ws/index.js'],
  platform: 'node',
  target: 'node22',
  bundle: true,
  format: 'cjs',
  external: ['bufferutil', 'utf-8-validate'],
  outfile: 'dist/ws.cjs',
})
await writeFile('dist/NOTICE.txt', notice + '\n\nws 8.23.4\n' + (await read('node_modules/ws/LICENSE')))
await import('./chrome.mjs')
