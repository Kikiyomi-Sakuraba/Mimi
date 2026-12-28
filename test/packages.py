"""Verify built Windows releases without unpacking or launching the executables."""
import hashlib
import json
from pathlib import Path
import sys
from zipfile import ZipFile

root = Path(__file__).resolve().parents[1]
out = Path(sys.argv[1]) if len(sys.argv) > 1 else root / 'dist'
release = json.loads((root / 'package.json').read_text(encoding='utf8'))['version']
companion = json.loads((root / 'chrome/manifest.json').read_text(encoding='utf8'))['version']


def hashes(archive, prefix='', include=None):
    values = {}
    total = 0
    with ZipFile(archive) as z:
        for entry in z.infolist():
            name = entry.filename
            assert name.startswith(prefix) and '..' not in name.split('/')
            key = name[len(prefix):]
            assert not key.startswith('/') and '\\' not in key
            if entry.is_dir() or (include is not None and key not in include):
                continue
            assert key.casefold() not in values, name
            total += entry.file_size
            with z.open(entry) as f:
                values[key.casefold()] = hashlib.file_digest(f, 'sha256').digest()
    print(archive.name, len(values), 'files,', round(total / 2**20, 2), 'MiB inspected')
    return values


full_zip = out / f'Mimi-{release}-Windows-x64.zip'
patch_zip = out / f'Mimi-{release}-update.zip'
chrome_zip = out / f'Mimi-Companion-{companion}-Chrome.zip'
full = hashes(full_zip, 'Mimi/')
patch = hashes(patch_zip)
chrome = hashes(chrome_zip)
for k, v in patch.items():
    assert full[k] == v, k
for k in full:
    assert k.split('/')[0] not in {'data', 'portable.ini', 'firefox', 'chrome', 'node_modules'}
    assert k.split('/')[-1] not in {'firefox-pair.v1', 'updates.json', 'settings.v1.json'}
for path in ['Mimi.exe', 'README.txt', 'BROWSER.txt', 'Mimi-LICENSE.txt', 'CHANGELOG.md',
             'resources/app/desktop/portable.cjs', 'resources/app/dist/NOTICE.txt']:
    assert path.lower() in patch, path
assert {k for k in full if k.startswith('locales/')} == {
    f'locales/{lang}.pak' for lang in ('en-us', 'en-gb', 'ja', 'ko', 'zh-cn', 'zh-tw')
}
with ZipFile(full_zip) as z:
    prefix = 'Mimi/resources/app/'
    assert json.loads(z.read(prefix + 'package.json'))['version'] == release
    for path in ['desktop/portable.cjs', 'desktop/main.cjs', 'desktop/locales.json',
                 'dist/index.html', 'dist/app.js', 'dist/styles.css']:
        assert z.read(prefix + path) == (root / path).read_bytes(), path
    assert z.read('Mimi/README.txt') == (root / 'README.txt').read_bytes()
    assert z.read('Mimi/Mimi-LICENSE.txt') == (root / 'LICENSE').read_bytes()
    assert release in z.read('Mimi/CHANGELOG.md').decode().splitlines()[0]
    for name in ['LICENSE', 'LICENSES.chromium.html']:
        assert 'Mimi/' + name in z.namelist()
with ZipFile(chrome_zip) as z:
    assert 'chrome/manifest.json' in chrome
    for name in z.namelist():
        if name.startswith('chrome/'):
            assert z.read(name) == (root / name).read_bytes()
    manifest = json.loads(z.read('chrome/manifest.json'))
    assert manifest['version'] == companion
    for name in [manifest['background']['service_worker'], manifest['action']['default_popup'],
                 *manifest['icons'].values(), 'player.js', '_locales/en/messages.json']:
        assert 'chrome/' + name in z.namelist()
if len(sys.argv) > 2:
    with ZipFile(full_zip) as z:
        unchanged = {k.removeprefix('Mimi/') for k in z.namelist()
                     if k.removeprefix('Mimi/').casefold() not in patch}
    base = hashes(Path(sys.argv[2]), 'Mimi/', unchanged)
    # Old locales and manually loaded extensions can safely remain alongside the new release.
    assert base | patch == full
    print('Previous version + update matches all files in the clean release.')
print('PASS package checks')
