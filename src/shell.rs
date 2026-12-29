//! Explorer integration. Application startup can only forward file names.
//! Changing the Open With list requires a separate explicit settings action.
use crate::i18n::t as tr;
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
    time::{Duration, Instant},
};

#[cfg(windows)]
mod instance;
#[cfg(windows)]
mod registry;
#[cfg(windows)]
pub use registry::{defaults, register, unregister};

#[cfg(not(windows))]
pub fn register() -> Result<(), String> {
    Err(tr("Windows 版でのみ使用できます。").into())
}
#[cfg(not(windows))]
pub use register as unregister;
#[cfg(not(windows))]
pub use register as defaults;

// Explorer can launch a separate process for each member of a multi-selection.
const BATCH_DELAY: Duration = Duration::from_millis(420);
const LIMIT: usize = 4096;
#[derive(Default)]
struct Inbox {
    files: Vec<PathBuf>,
    due: Option<Instant>,
}
impl Inbox {
    fn push(&mut self, files: Vec<PathBuf>, now: Instant) -> bool {
        if files.len() > LIMIT.saturating_sub(self.files.len()) {
            return false;
        }
        self.files.extend(files);
        self.due = Some(if self.files.is_empty() {
            now
        } else {
            now + BATCH_DELAY
        });
        true
    }
    fn take(&mut self, now: Instant) -> Option<Vec<PathBuf>> {
        if now < self.due? {
            return None;
        }
        self.due = None;
        Some(std::mem::take(&mut self.files))
    }
}

pub struct Instance {
    inbox: Rc<RefCell<Inbox>>,
    #[cfg(windows)]
    _guard: instance::Guard,
}

fn absolute(file: &Path) -> Option<PathBuf> {
    if !crate::supported(file) {
        return None;
    }
    std::path::absolute(file).ok()
}

impl Instance {
    /// Call on the window thread before opening the profile or starting audio.
    /// A secondary launch returns None only after the first instance accepted it.
    pub fn start(files: &[PathBuf]) -> Result<Option<Self>, String> {
        let files: Vec<_> = files.iter().filter_map(|p| absolute(p)).collect();
        if files.len() > LIMIT {
            return Err(tr("一度に開けるファイルは 4096 件までです。").into());
        }
        let inbox = Rc::new(RefCell::new(Inbox::default()));
        #[cfg(windows)]
        let Some(guard) = instance::Guard::start(&inbox, &files)?
        else {
            return Ok(None);
        };
        if !files.is_empty() {
            inbox.borrow_mut().push(files, Instant::now());
        }
        Ok(Some(Self {
            inbox,
            #[cfg(windows)]
            _guard: guard,
        }))
    }
    /// Empty batch: restore the already running window. Do filesystem work here
    /// instead of blocking the sender inside the Windows message callback.
    pub fn poll(&mut self) -> Option<Vec<PathBuf>> {
        let mut batch = self.inbox.borrow_mut().take(Instant::now())?;
        batch.retain(|p| p.metadata().is_ok_and(|m| m.is_file() && m.len() != 0));
        Some(batch)
    }
}

#[cfg(any(windows, test))]
const AUDIO_EXTENSIONS: &[&str] = &[
    "wav", "wave", "flac", "mp3", "mp2", "mp1", "ogg", "oga", "m4a", "aac", "aiff", "aif", "mka",
    "caf", "alac",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn batch_uses_first_file_and_preserves_the_arrival_order() {
        let mut inbox = Inbox::default();
        let now = Instant::now();
        assert!(inbox.take(now).is_none());
        let first = PathBuf::from("雨 (01).flac");
        let next = PathBuf::from("02.wav");
        assert!(inbox.push(vec![first.clone()], now));
        let last = now + Duration::from_millis(300);
        assert!(inbox.push(vec![next.clone()], last));
        assert!(inbox.take(now + BATCH_DELAY).is_none());
        assert_eq!(inbox.take(last + BATCH_DELAY), Some(vec![first, next]));
        assert!(inbox.take(last + BATCH_DELAY).is_none());
        assert!(inbox.push(vec![], last));
        assert_eq!(inbox.take(last), Some(vec![]));
    }

    #[test]
    fn candidates_are_supported_audio_types_only() {
        for ext in AUDIO_EXTENSIONS {
            assert!(crate::supported(Path::new(&format!("a.{ext}"))), "{ext}");
            assert!(!["mov", "m4v", "mp4", "webm", "mkv", "opus"].contains(ext));
        }
        assert!(absolute(Path::new("folder/音声 (01).WAV"))
            .unwrap()
            .is_absolute());
        assert_eq!(absolute(Path::new("list.txt")), None);
    }
}
