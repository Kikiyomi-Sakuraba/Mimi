import subprocess
"""Package both a clean Windows installation and an overlay on Mimi 0.2.0."""
from pathlib import Path
import hashlib
import json
import os
import shutil
import tempfile
import urllib.request
import zipfile

root = Path(__file__).resolve().parent
release = json.loads((root / 'package.json').read_text(encoding='utf-8'))['version']
version = '45.8.2'
digest = '995589212d0daceb6e37e828dcc565765c343aba9bf2b7acbc4f912c8b1be3b3'
name = f'electron-v{version}-win32-x64.zip'
cache = Path(os.environ.get('MIMI_ARCHIVES', tempfile.gettempdir()))
archive = cache / name
output = root / 'dist' / f'Mimi-{release}-Windows-x64.zip'
update = root / 'dist' / f'Mimi-{release}-update.zip'
assets = [
    'package.json', 'desktop/mimi.png',
    'desktop/i18n.cjs','desktop/language.cjs','desktop/locales.json','desktop/site.cjs','desktop/entry.cjs','desktop/companion.cjs','desktop/main.cjs','desktop/releases.cjs', 'desktop/windows.cjs', 'desktop/width.cjs', 'desktop/media.cjs', 'desktop/preload.cjs',
    'desktop/profile.cjs', 'desktop/files.cjs', 'desktop/catalog.cjs',
    'dist/index.html', 'dist/styles.css', 'dist/app.js', 'dist/NOTICE.txt', 'dist/ws.cjs',
]
items = {f'resources/app/{item}': root / item for item in assets}
items['Mimi-LICENSE.txt'] = root / 'LICENSE'
items['Privacy.html'] = root / 'docs/privacy/index.html'
items['SOURCE.md'] = root / 'SOURCE.md'
for item in ['CHANGELOG.md','README.txt', 'DESIGN.md', 'Mimi-preview.png', 'BROWSER.txt'] + [folder+'/' + file for folder in ('firefox','chrome') for file in ('manifest.json','background.js','popup.html','popup.css','popup.js','player.js')]:
    items[item] = root / item

for folder in ('firefox','chrome'):
    for icon in (root/folder).glob('icon*.png'):
        items[folder+'/'+icon.name]=icon
    for locale in (root/folder/'_locales').glob('*/messages.json'):
        items[locale.relative_to(root).as_posix()]=locale

def write_app(dest, prefix):
    for relative, source in items.items():
        dest.write(source, prefix + relative)

def verify(file, prefix):
    with zipfile.ZipFile(file) as check:
        if check.testzip() is not None or len(check.namelist()) != len(set(check.namelist())):
            raise ValueError('Broken ZIP')
        for relative, source in items.items():
            if check.read(prefix + relative) != source.read_bytes():
                raise ValueError('Incorrect app content: ' + relative)
    print(file, file.stat().st_size)

if not archive.is_file():
    cache.mkdir(parents=True, exist_ok=True)
    urllib.request.urlretrieve(f'https://github.com/electron/electron/releases/download/v{version}/' + name, archive)
with archive.open('rb') as stream:
    if hashlib.file_digest(stream, 'sha256').hexdigest() != digest:
        raise ValueError('Incorrect Electron archive checksum')
with tempfile.TemporaryDirectory() as tmp:
    with zipfile.ZipFile(archive) as src:
        original = src.extract('electron.exe', tmp)
    branded = root / 'dist' / 'Mimi.exe'
    subprocess.run(['node','brand.mjs',original,branded], cwd=root, check=True)
items['Mimi.exe']=branded
with zipfile.ZipFile(update, 'w', zipfile.ZIP_DEFLATED, compresslevel=8) as dest:
    write_app(dest, '')
verify(update, '')
if os.environ.get('MIMI_UPDATE_ONLY'):
    raise SystemExit(0)
with zipfile.ZipFile(archive) as src, zipfile.ZipFile(output, 'w', zipfile.ZIP_DEFLATED, compresslevel=6) as dest:
    for item in src.infolist():
        if item.is_dir() or item.filename in ('resources/default_app.asar','electron.exe'):
            continue
        filename = item.filename
        with src.open(item) as stream, dest.open('Mimi/' + filename, 'w') as out:
            shutil.copyfileobj(stream, out, length=1024*1024)
    write_app(dest, 'Mimi/')
verify(output, 'Mimi/')
with zipfile.ZipFile(output) as package:
    with package.open('Mimi/Mimi.exe') as exe:
        assert exe.read(2) == b'MZ'
