"""Collect license text for the dependency set resolved by Cargo for Windows."""
import json
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
target = 'x86_64-pc-windows-gnu'
meta = json.loads(subprocess.check_output(
    ['cargo','metadata','--format-version','1','--locked','--filter-platform',target],cwd=ROOT))
groups = {}
version = next(p['version'] for p in meta['packages'] if p['name']=='mimi')
names = [f'Mimi {version} — Windows x64 third-party notices',
         'Mimi and Symphonia are distributed under MPL 2.0. See LICENSE.',
         'Mimi source accompanies the binary in the source folder.',
         'For each crate below, the URL identifies the corresponding unmodified source.',
         'Cargo.lock gives the dependency versions and crate checksums.','']
for crate in meta['packages']:
    name, version = crate['name'], crate['version']
    if name == 'mimi':
        continue
    label = name + ' ' + version
    names.append(f"{label}    {crate['license']}    https://crates.io/crates/{name}/{version}")
    folder = Path(crate['manifest_path']).parent
    for p in sorted(folder.iterdir()):
        if p.is_file() and p.name.upper().startswith(('LICENSE','LICENCE','NOTICE','COPYING')):
            groups.setdefault('\n'.join(line.rstrip() for line in p.read_text().strip().splitlines()), []).append(label+' / '+p.name)
names.extend(['', 'dasp_sample was written by Mitchell Nordine and contributors. See Apache License 2.0 below.',
              'The Rust standard library is copyright the Rust Project Developers and available under MIT or Apache-2.0.',
              'See also licenses/COPYRIGHT-library.html and licenses/mingw-w64.txt in the Windows package.'])
names.extend(["", (ROOT / "src/fonts/OFL.txt").read_text(encoding="utf-8").strip()])
for body, titles in groups.items():
    names += ['', '-' * 72, *titles, '', body]
(ROOT / 'THIRD-PARTY.txt').write_text('\n'.join(names)+'\n', encoding='utf-8')
