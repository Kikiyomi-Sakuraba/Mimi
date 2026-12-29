"""Package a previously built Windows executable with its sources and demo files."""
import argparse
import hashlib
from html.parser import HTMLParser
from pathlib import Path
from zipfile import ZipFile, ZIP_DEFLATED


class RustCopyright(HTMLParser):
    """Keep license blocks verbatim and expand all <details> in the text copy."""

    def __init__(self):
        super().__init__()
        self.parts = []
        self.body = False
        self.pre = False
        self.link = None

    def handle_starttag(self, tag, attrs):
        if tag == "body":
            self.body = True
        if tag == "pre":
            self.pre = True
        if tag == "a":
            url = dict(attrs).get("href", "")
            if url.startswith(("http://", "https://")):
                self.link = (url, len(self.parts))
        if tag in ("p", "summary", "li", "h1", "h2", "h3", "pre", "br"):
            self.parts.append("\n")

    def handle_endtag(self, tag):
        if tag == "body":
            self.body = False
        if tag == "pre":
            self.pre = False
        if tag == "a" and self.link:
            url, start = self.link
            if "".join(self.parts[start:]) != url:
                self.parts.append(f" ({url})")
            self.link = None
        if tag in ("h1", "h2", "h3", "pre", "div"):
            self.parts.append("\n")

    def handle_data(self, text):
        if self.body:
            if self.pre:
                self.parts.append(text)
            elif text.strip() or "\n" not in text:
                self.parts.append(text.strip() if "\n" in text else text)


def windows_text(text):
    return text.replace("\r\n", "\n").replace("\n", "\r\n").encode("utf-8-sig")


def write_documents(archive, prefix, rust_licenses, mingw_notice):
    for name, source in {
        "LICENSE": "LICENSE", "README": "README.md", "README.en": "README.en.md", "BENCHMARK": "BENCHMARK.md",
        "MIGRATION": "docs/parity.md", "BROWSER": "docs/BROWSER.md",
        "CHANGELOG": "docs/CHANGELOG.md", "PRIVACY": "docs/PRIVACY.md",
    }.items():
        text = (ROOT / source).read_text(encoding="utf-8-sig")
        archive.writestr(prefix + name + ".txt", windows_text(text))

    original = rust_licenses / "COPYRIGHT-library.html"
    parser = RustCopyright()
    parser.feed(original.read_text(encoding="utf-8"))
    parser.close()
    rust_text = "".join(parser.parts).strip() + "\n"
    if "Rust Standard Library" not in rust_text or "LICENSE" not in rust_text:
        raise ValueError("Unrecognized Rust standard library copyright format")
    archive.write(original, prefix + "licenses/COPYRIGHT-library.html")
    archive.writestr(prefix + "licenses/COPYRIGHT-library.txt", windows_text(rust_text))
    archive.write(mingw_notice, prefix + "licenses/mingw-w64.txt")


ROOT = Path(__file__).resolve().parents[1]
version = next(line.split('"')[1] for line in (ROOT/'Cargo.toml').read_text(encoding='utf-8').splitlines() if line.startswith('version = '))
NAME = f"Mimi-{version}"
parser = argparse.ArgumentParser()
parser.add_argument("exe", type=Path)
parser.add_argument("--rust-licenses", type=Path, required=True, help="rustc sysroot/share/doc/rust")
parser.add_argument("--mingw-notice", type=Path, required=True)
args = parser.parse_args()
output=ROOT/"dist"
output.mkdir(exist_ok=True)
sources = [ROOT / f for f in [
    "README.md", "README.en.md", "LICENSE", "THIRD-PARTY.txt", "BENCHMARK.md", "Cargo.lock", "Cargo.toml", "build.rs",
    ".gitignore", ".gitattributes", "Measure-Mimi.cmd", "Measure-Mimi.ps1"]]
for folder in ["tools", "src", "docs"]:
    sources += [f for f in sorted((ROOT/folder).rglob("*"))
                if f.is_file() and f.suffix in {".rs", ".rc", ".ico", ".otf", ".py", ".sh", ".txt", ".md", ".png", ".cjs",
                                               ".json", ".log", ".conf"}
                and (f.relative_to(ROOT).parts[:2] != ("tools","benchmark") or
                    f.parent.name in {"benchmark","results","sink","basetest"})]
from demo import NAMES
demos=[ROOT/"demo"/(f+".wav") for f in NAMES+["alarm"]]
packages=[]
for windows in [False,True]:
    base = NAME + ('-Portable-Windows-x64' if windows else '-source')
    path=output/(base+'.zip')
    with ZipFile(path,'w',compression=ZIP_DEFLATED,compresslevel=8) as z:
        prefix=base+'/'
        if windows:
            z.write(args.exe, prefix+"Mimi.exe")
            for f in demos:
                z.write(f, prefix+"demo/"+f.name)
            for f in ["Measure-Mimi.cmd","Measure-Mimi.ps1","LICENSE","THIRD-PARTY.txt"]:
                z.write(ROOT/f,prefix+f)
            write_documents(z, prefix, args.rust_licenses, args.mingw_notice)
            prefix+='source/'
        for f in sources:
            z.write(f,prefix+str(f.relative_to(ROOT).as_posix()))
    packages.append(path)
    with ZipFile(path) as z:
        assert z.testzip() is None
        if windows:
            assert z.read(base+'/Mimi.exe')==args.exe.read_bytes()
            for name in ("LICENSE.txt", "THIRD-PARTY.txt", "licenses/COPYRIGHT-library.txt",
                         "licenses/mingw-w64.txt", "README.txt", "README.en.txt", "BROWSER.txt",
                         "CHANGELOG.txt", "PRIVACY.txt"):
                text = z.read(base + "/" + name).decode("utf-8-sig")
                assert text.strip() and "\0" not in text, name
            assert z.read(base + "/LICENSE.txt").decode("utf-8-sig").splitlines() == \
                z.read(base + "/LICENSE").decode("utf-8-sig").splitlines()
            assert z.read(base + "/licenses/COPYRIGHT-library.html") == \
                (args.rust_licenses / "COPYRIGHT-library.html").read_bytes()
            for f in demos:
                assert z.read(base+'/demo/'+f.name)==f.read_bytes()
for package in packages:
    print(package.name, package.stat().st_size)
(output/'SHA256SUMS.txt').write_text(''.join(hashlib.sha256(f.read_bytes()).hexdigest()+'  '+f.name+'\n'
                                             for f in packages),encoding='ascii')
