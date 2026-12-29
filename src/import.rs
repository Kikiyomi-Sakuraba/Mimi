//! Shared local input handling for the picker and drag-and-drop.
use crate::i18n::t as tr;
use std::{
    fs::{self, Metadata},
    path::{Path, PathBuf},
};

#[cfg(windows)]
mod picker;
#[cfg(windows)]
pub(crate) use picker::pick;

const MAX_DEPTH: u8 = 8;
const NONLOCAL: &str = "この PC に保存したファイルを選択してください。";
const UNREADABLE: &str = "フォルダーを読み込めません。アクセス権を確認してください。";

fn linked(meta: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // Directory junctions are reparse points but not Rust symlinks.
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return true;
        }
    }
    meta.is_symlink()
}

/// Keep the input order. Each selected folder contributes local audio in
/// relative name order. A playlist or shortcut must be selected explicitly.
pub(crate) fn expand(files: Vec<PathBuf>) -> Result<Vec<PathBuf>, &'static str> {
    let mut result = Vec::new();
    for path in files {
        if !crate::player::pages::local_path(&path) {
            return Err(tr(NONLOCAL));
        }
        if path.is_dir() {
            walk(&path, 0, &mut result)?;
        } else {
            // Direct files retain the normal file/playlist validation. Their
            // parent folders may be cloud-backed or intentionally linked.
            result.push(path);
        }
    }
    Ok(result)
}

fn walk(dir: &Path, depth: u8, result: &mut Vec<PathBuf>) -> Result<(), &'static str> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(_) if depth > 0 => return Ok(()),
        Err(_) => return Err(tr(UNREADABLE)),
    };
    let mut children = Vec::new();
    for entry in entries.flatten() {
        // DirEntry::metadata does not follow symbolic links.
        let Ok(meta) = entry.metadata() else { continue };
        if linked(&meta) {
            continue;
        }
        let folder = meta.is_dir();
        let name = entry.file_name();
        if (folder && depth < MAX_DEPTH) || (meta.is_file() && crate::supported(Path::new(&name))) {
            children.push((name, folder));
        }
    }
    // Break case-folding ties with the original native name. No dependence
    // on directory enumeration order, locale or UTF-8 conversion of paths.
    children.sort_by_cached_key(|(name, _)| (name.to_string_lossy().to_lowercase(), name.clone()));
    for (name, folder) in children {
        let path = dir.join(name);
        if folder {
            walk(&path, depth + 1, result)?;
        } else {
            result.push(path);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Tree(PathBuf);
    impl Tree {
        fn new(name: &str) -> Self {
            let path =
                std::env::temp_dir().join(format!("mimi-import-{name}-{}", std::process::id()));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
        fn file(&self, name: &str) -> PathBuf {
            let path = self.0.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, b"test").unwrap();
            path
        }
    }
    impl Drop for Tree {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn mixed_selection_preserves_order_and_does_not_scan_for_links() {
        let tree = Tree::new("mixed");
        let explicit = tree.file("動画.csv");
        let first = tree.file("音源/a.wav");
        let last = tree.file("音源/Z.mp3");
        let second = tree.file("音源/BOOK/01.flac");
        let third = tree.file("音源/BOOK/02.AAC");
        let fourth = tree.file("音源/BOOK/朗読/第1章.m4a");
        let shortcut = tree.file("音源/BOOK/test.url");
        for name in ["playlist.csv", "video.htm", "video.HTML", "cover.png"] {
            tree.file(&format!("音源/BOOK/{name}"));
        }
        let input = vec![explicit.clone(), tree.0.join("音源"), shortcut.clone()];
        assert_eq!(
            expand(input).unwrap(),
            [explicit, first, second, third, fourth, last, shortcut]
        );
        assert_eq!(expand(vec![r"\\host\music".into()]), Err(NONLOCAL));
    }

    #[test]
    fn recursion_stops_below_eight_subdirectories() {
        let tree = Tree::new("deep");
        let allowed = tree.file("a/b/c/d/e/f/g/h/song.wav");
        tree.file("a/b/c/d/e/f/g/h/i/skip.wav");
        assert_eq!(expand(vec![tree.0.clone()]).unwrap(), [allowed]);
    }

    #[cfg(unix)]
    #[test]
    fn recursive_walk_skips_directory_file_and_cycle_symlinks() {
        use std::os::unix::fs::symlink;
        let tree = Tree::new("links");
        let outside = tree.file("outside/test.ogg");
        let inside = tree.file("inside/real.mp3");
        let dir = tree.0.join("inside");
        symlink(tree.0.join("outside"), dir.join("alias")).unwrap();
        symlink(&dir, dir.join("loop")).unwrap();
        symlink(&outside, dir.join("alias.ogg")).unwrap();
        assert_eq!(expand(vec![dir.clone()]).unwrap(), [inside]);
        let chosen = dir.join("alias/test.ogg");
        assert_eq!(expand(vec![chosen.clone()]).unwrap(), [chosen]);
    }
}
