//! Local help and notices. The UI can only select a predefined document.
#[cfg(windows)]
use crate::i18n::t as tr;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Document {
    License,
    ThirdParty,
    Rust,
    MinGW,
    Guide,
    Browser,
    History,
    Privacy,
}

impl Document {
    fn file(self) -> &'static str {
        match self {
            Self::License => "LICENSE.txt",
            Self::ThirdParty => "THIRD-PARTY.txt",
            Self::Rust => "licenses/COPYRIGHT-library.txt",
            Self::MinGW => "licenses/mingw-w64.txt",
            Self::Guide if crate::i18n::current() == 2 => "README.en.txt",
            Self::Guide => "README.txt",
            Self::Browser => "BROWSER.txt",
            Self::History => "CHANGELOG.txt",
            Self::Privacy => "PRIVACY.txt",
        }
    }

    fn resolve(self, dir: &Path) -> Option<PathBuf> {
        if let Some(file) = local_file(dir, self.file()) {
            return Some(file);
        }
        // Unpackaged Windows debug builds can show the original UTF-8 sources
        // in Notepad. Never look in the launch directory or follow shell links.
        #[cfg(all(debug_assertions, windows))]
        {
            let source = match self {
                Self::License => "LICENSE",
                Self::ThirdParty => "THIRD-PARTY.txt",
                Self::Guide if crate::i18n::current() == 2 => "README.en.md",
                Self::Guide => "README.md",
                Self::Browser => "docs/BROWSER.md",
                Self::History => "docs/CHANGELOG.md",
                Self::Privacy => "docs/PRIVACY.md",
                Self::Rust | Self::MinGW => return None,
            };
            local_file(Path::new(env!("CARGO_MANIFEST_DIR")), source)
        }
        #[cfg(not(all(debug_assertions, windows)))]
        None
    }

    pub fn open(self) -> Result<(), String> {
        let path = std::env::current_exe()
            .ok()
            .and_then(|exe| self.resolve(exe.parent()?))
            .ok_or_else(|| {
                trf!(
                    "{} が見つかりません。配布 ZIP を展開し直してください",
                    self.file()
                )
            })?;
        let mut child = Command::new(viewer()?)
            .arg(&path)
            .spawn()
            .map_err(|_| trf!("{} を開けませんでした", self.file()))?;
        // xdg-open may keep running until its viewer closes.
        let _ = std::thread::Builder::new().spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }
}

fn local_file(root: &Path, name: &str) -> Option<PathBuf> {
    if !root.is_absolute() {
        return None;
    }
    let mut path = root.to_owned();
    for component in Path::new(name).components() {
        let std::path::Component::Normal(part) = component else {
            return None;
        };
        path.push(part);
        let meta = path.symlink_metadata().ok()?;
        if meta.is_symlink() {
            return None;
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            // Includes directory junctions (FILE_ATTRIBUTE_REPARSE_POINT).
            if meta.file_attributes() & 0x400 != 0 {
                return None;
            }
        }
    }
    if !path.is_file() {
        return None;
    }
    #[cfg(not(windows))]
    {
        use std::os::unix::fs::PermissionsExt;
        if path.extension()? != "txt"
            || path.metadata().ok()?.permissions().mode() & 0o111 != 0
            || std::fs::read_to_string(&path).ok()?.contains('\0')
        {
            return None;
        }
    }
    Some(path)
}

#[cfg(not(windows))]
fn viewer() -> Result<PathBuf, String> {
    Ok(PathBuf::from("/usr/bin/xdg-open"))
}

#[cfg(windows)]
fn viewer() -> Result<PathBuf, String> {
    use std::os::windows::ffi::OsStringExt;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetSystemDirectoryW(buffer: *mut u16, size: u32) -> u32;
    }
    // An absolute system path avoids searching the portable folder, CWD,
    // PATH or a user-supplied SystemRoot for an executable.
    let mut buffer = vec![0u16; 32768];
    // SAFETY: buffer has room for size writable UTF-16 code units.
    let n = unsafe { GetSystemDirectoryW(buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
    if n == 0 || n >= buffer.len() {
        return Err(tr("Windows のシステムフォルダーを取得できません").into());
    }
    let path = PathBuf::from(std::ffi::OsString::from_wide(&buffer[..n])).join("notepad.exe");
    if !path.is_absolute() {
        return Err(tr("メモ帳の場所を確認できません").into());
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn document_allowlist_is_unique_and_plain_text() {
        use Document::*;
        let docs = [
            License, ThirdParty, Rust, MinGW, Guide, Browser, History, Privacy,
        ];
        let mut names = std::collections::HashSet::new();
        for doc in docs {
            let path = Path::new(doc.file());
            assert!(names.insert(path));
            assert!(path
                .components()
                .all(|c| matches!(c, std::path::Component::Normal(_))));
            assert_eq!(path.extension().unwrap(), "txt");
        }
        assert!(viewer().unwrap().is_absolute());
    }

    #[test]
    fn resolve_only_regular_files_under_package() {
        let root = std::env::temp_dir().join(format!("mimi docs テスト {}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let rust = root.join(Document::Rust.file());
        std::fs::create_dir(rust.parent().unwrap()).unwrap();
        assert!(Document::Rust.resolve(&root).is_none());
        std::fs::write(&rust, "日本語").unwrap();
        assert_eq!(Document::Rust.resolve(&root), Some(rust.clone()));
        assert!(local_file(&root, "licenses").is_none());
        assert!(local_file(&root, "licenses/../licenses/COPYRIGHT-library.txt").is_none());
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&rust, root.join(Document::Guide.file())).unwrap();
            assert!(Document::Guide.resolve(&root).is_none());
            std::fs::write(&rust, b"MZ\0").unwrap();
            assert!(Document::Rust.resolve(&root).is_none());
        }
        std::fs::remove_dir_all(root).unwrap();
    }
}
