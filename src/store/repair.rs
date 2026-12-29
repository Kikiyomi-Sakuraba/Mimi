//! Relocate known paths only. All media probes run off the UI thread, and
//! neither a preview nor its verification changes a queue or a file.
use super::{art, Snapshot, Store, Track, MAX};
use crate::i18n::t as tr;
use crate::player::{Player, Stamp};
use std::{
    collections::{HashMap, HashSet},
    fs::{self, File},
    hash::{DefaultHasher, Hasher},
    io::{self, Read, Write},
    path::{Component, Path, PathBuf},
    sync::mpsc::{channel, Receiver},
    time::{SystemTime, UNIX_EPOCH},
};

const STALE: &str = "確認中に対象が変わりました。参照先をもう一度確認してください。";
type Changes = HashMap<PathBuf, (PathBuf, Stamp)>;
type Inventory = HashMap<PathBuf, Usage>;

#[derive(Default, PartialEq)]
struct Usage {
    queue: Vec<(usize, usize)>,
    saved: Vec<(usize, usize, usize)>,
    expected: Option<Stamp>,
    conflict: bool,
}

pub struct Plan {
    pub old: PathBuf,
    pub new: PathBuf,
    pub count: usize,
    pub queue: usize,
    pub saved: usize,
    pub skipped: usize,
    /// Candidates without a recorded size/mtime require explicit confirmation.
    pub unknown: usize,
    root: PathBuf,
    references: Inventory,
    changes: Changes,
    verified: bool,
}

impl Plan {
    /// Before confirmation the user can restrict a batch to stamped files.
    /// Return the number omitted so the preview can explain the difference.
    pub fn exclude_unknown(&mut self) -> usize {
        let omitted = std::mem::take(&mut self.unknown);
        self.references.retain(|path, usage| {
            if usage.expected.is_some() {
                return true;
            }
            self.changes.remove(path);
            self.queue -= usage.queue.len();
            self.saved -= usage.saved.len();
            false
        });
        self.count = self.changes.len();
        self.skipped += omitted;
        omitted
    }
}

fn local(path: &Path) -> bool {
    if !path.is_absolute() || path.components().any(|c| c == Component::ParentDir) {
        return false;
    }
    #[cfg(windows)]
    {
        use std::path::Prefix;
        if !matches!(path.components().next(),Some(Component::Prefix(p)) if matches!(p.kind(),Prefix::Disk(_)|Prefix::VerbatimDisk(_)))
        {
            return false;
        }
        for c in path.components() {
            if let Component::Normal(part) = c {
                let Some(name) = part.to_str() else {
                    return false;
                };
                if name.ends_with(['.', ' ']) || name.contains([':', '/', '\\']) {
                    return false;
                }
                let stem = name
                    .split('.')
                    .next()
                    .unwrap_or_default()
                    .trim_end()
                    .to_ascii_uppercase();
                if matches!(
                    stem.as_str(),
                    "CON" | "NUL" | "PRN" | "AUX" | "CONIN$" | "CONOUT$"
                ) || ["COM", "LPT"].iter().any(|prefix| {
                    stem.strip_prefix(prefix)
                        .is_some_and(|n| n.chars().count() == 1 && "0123456789¹²³".contains(n))
                }) {
                    return false;
                }
            }
        }
    }
    true
}

fn inventory(p: &Player, s: &Store, saved: bool) -> Inventory {
    let mut files = Inventory::new();
    let mut add = |t: &Track, item: Option<usize>, pane: usize, k: usize| {
        if t.is_web()
            || !local(&t.path)
            || art::demo_index(&t.path).is_some()
            || !crate::supported(&t.path)
        {
            return;
        }
        let usage = files.entry(t.path.clone()).or_default();
        if let Some(stamp) = t.stamp {
            usage.conflict |= usage
                .expected
                .replace(stamp)
                .is_some_and(|old| old != stamp);
        }
        if let Some(item) = item {
            if saved {
                usage.saved.push((item, pane, k));
            }
        } else {
            usage.queue.push((pane, k));
        }
    };
    for (i, pane) in p.panes.iter().enumerate().filter(|(_, p)| !p.demo) {
        for (k, track) in pane.queue.iter().enumerate() {
            add(track, None, i, k);
        }
    }
    for (item, list) in s.data.items.iter().enumerate() {
        for (i, lane) in list.data.lanes.iter().enumerate().filter(|(_, l)| !l.demo) {
            for (k, track) in lane.tracks.iter().enumerate() {
                add(track, Some(item), i, k);
            }
        }
    }
    files.retain(|_, u| !u.queue.is_empty() || !u.saved.is_empty());
    files
}

fn missing(path: &Path) -> bool {
    // Broken links, directories, empty files and denied access are not
    // evidence that the user moved this recording.
    matches!(fs::symlink_metadata(path),Err(e) if matches!(e.kind(),io::ErrorKind::NotFound|io::ErrorKind::NotADirectory))
}

fn candidate(path: &Path, root: &Path) -> Option<Stamp> {
    // A nested junction can resolve outside the chosen directory.
    let actual = path.canonicalize().ok()?;
    if !actual.starts_with(root) || !actual.is_file() {
        return None;
    }
    let file = File::open(&actual).ok()?;
    let m = file.metadata().ok()?;
    if !m.is_file() {
        return None;
    }
    Stamp::new(m.len(), m.modified().ok()?)
}

fn worker<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Receiver<T> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    rx
}

pub fn roots(p: &Player, s: &Store) -> Receiver<Vec<PathBuf>> {
    let files = inventory(p, s, true);
    worker(move || {
        let mut seen = HashSet::new();
        for file in files.keys().filter(|file| missing(file)) {
            for parent in file.ancestors().skip(1) {
                if !seen.insert(parent.to_owned()) {
                    break;
                }
            }
        }
        let mut folders: Vec<_> = seen.into_iter().collect();
        folders.sort_by(|a, b| {
            b.components()
                .count()
                .cmp(&a.components().count())
                .then_with(|| a.cmp(b))
        });
        folders
    })
}

pub fn preview(
    p: &Player,
    s: &Store,
    old: PathBuf,
    new: PathBuf,
    saved: bool,
) -> Receiver<Result<Plan, String>> {
    let files = inventory(p, s, saved);
    worker(move || {
        if !local(&old) || !local(&new) || !new.is_dir() {
            return Err(tr("移転先のローカルフォルダーを確認してください").into());
        }
        let root = new.canonicalize().map_err(|e| e.to_string())?;
        let mut plan = Plan {
            old,
            new,
            count: 0,
            queue: 0,
            saved: 0,
            skipped: 0,
            unknown: 0,
            root,
            references: Inventory::new(),
            changes: Changes::new(),
            verified: false,
        };
        for (file, usage) in files {
            let Ok(rel) = file.strip_prefix(&plan.old) else {
                continue;
            };
            if rel.as_os_str().is_empty()
                || rel.components().any(|c| !matches!(c, Component::Normal(_)))
                || !missing(&file)
            {
                continue;
            }
            let target = plan.new.join(rel);
            let Some(stamp) = candidate(&target, &plan.root) else {
                plan.skipped += 1;
                continue;
            };
            if usage.conflict || usage.expected.is_some_and(|s| s != stamp) {
                plan.skipped += 1;
                continue;
            }
            plan.unknown += usize::from(usage.expected.is_none());
            plan.count += 1;
            plan.queue += usage.queue.len();
            plan.saved += usage.saved.len();
            plan.changes.insert(file.clone(), (target, stamp));
            plan.references.insert(file, usage);
        }
        Ok(plan)
    })
}

/// Run only after the user confirms the preview. A single stale item cancels
/// the entire batch, including copies in other panes and saved sets.
pub fn verify(mut plan: Plan) -> Receiver<Result<Plan, String>> {
    worker(move || {
        if plan.changes.is_empty() || plan.new.canonicalize().ok().as_ref() != Some(&plan.root) {
            return Err(tr(STALE).into());
        }
        for (file, (target, stamp)) in &plan.changes {
            if !missing(file) || candidate(target, &plan.root) != Some(*stamp) {
                return Err(tr(STALE).into());
            }
        }
        plan.verified = true;
        Ok(plan)
    })
}

fn replace(track: &mut Track, changes: &Changes) {
    if let Some((path, stamp)) = changes.get(&track.path) {
        track.path = path.clone();
        track.stamp = Some(*stamp);
    }
}

// Use the store's normal atomic writer. A failed backup or write leaves
// current readers and pending edits untouched. Do not back up audio files.
fn persist(plan: &Plan, p: &Player, s: &mut Store) -> io::Result<()> {
    let path = s.dir.join("native.v1.json");
    if s.last != 0 {
        let mut bytes = Vec::new();
        File::open(&path)?.take(MAX + 1).read_to_end(&mut bytes)?;
        let mut hash = DefaultHasher::new();
        hash.write(&bytes);
        if hash.finish() != s.last {
            return Err(io::Error::other(tr(STALE)));
        }
    } else if path.try_exists()? {
        let mut disk = super::read(&path)?;
        disk.sync_folders();
        for lane in disk.items.iter_mut().flat_map(|item| &mut item.data.lanes) {
            lane.relocate();
        }
        if disk.folders != s.data.folders
            || serde_json::to_vec(&disk.items)? != serde_json::to_vec(&s.data.items)?
        {
            return Err(io::Error::other(tr(STALE)));
        }
    }
    s.save(p)?;
    let backups = s.dir.join("Backups");
    fs::create_dir_all(&backups)?;
    if !backups.canonicalize()?.starts_with(s.dir.canonicalize()?) {
        return Err(io::Error::other(tr(
            "バックアップの保存先を確認してください",
        )));
    }
    let dir = backups.join(format!(
        "repair-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    fs::create_dir(&dir)?;
    let mut backup = File::options()
        .create_new(true)
        .write(true)
        .open(dir.join("native.v1.json"))?;
    let mut bytes = Vec::new();
    File::open(&path)?.take(MAX + 1).read_to_end(&mut bytes)?;
    let mut hash = DefaultHasher::new();
    hash.write(&bytes);
    if hash.finish() != s.last {
        return Err(io::Error::other(tr(STALE)));
    }
    backup.write_all(&bytes)?;
    backup.sync_all()?;
    drop(bytes);

    // Record only changed paths and stamps. A large unrelated library does
    // not need to be duplicated in memory to make a writer failure reversible.
    let mut originals = Vec::with_capacity(plan.saved);
    s.data.session = s.data.prefs.restore.then(|| Snapshot::from(p, true));
    s.data.memory = p.eq_memory.clone();
    for usage in plan.references.values() {
        for &(k, i, j) in &usage.saved {
            let track = &mut s.data.items[k].data.lanes[i].tracks[j];
            originals.push((k, i, j, track.path.clone(), track.stamp));
            replace(track, &plan.changes);
        }
        if let Some(session) = &mut s.data.session {
            for &(i, j) in &usage.queue {
                let lane = &mut session.lanes[i];
                replace(&mut lane.tracks[j], &plan.changes);
                if lane.index == j {
                    lane.playing = false;
                }
            }
        }
    }
    let result = s.write();
    s.data.session = None;
    s.data.memory.clear();
    if result.is_err() {
        for (k, i, j, path, stamp) in originals {
            let track = &mut s.data.items[k].data.lanes[i].tracks[j];
            track.path = path;
            track.stamp = stamp;
        }
    }
    result
}

pub fn apply(plan: Plan, p: &mut Player, s: &mut Store) -> Result<usize, String> {
    if !plan.verified || plan.changes.is_empty() {
        return Err(tr(STALE).into());
    }
    let files = inventory(p, s, plan.saved > 0);
    for (file, usage) in &plan.references {
        if files.get(file) != Some(usage) {
            return Err(tr(STALE).into());
        }
        if usage
            .queue
            .iter()
            .any(|&(i, k)| p.panes[i].index == k && p.panes[i].running())
        {
            return Err(tr("修正対象を停止してからもう一度確認してください").into());
        }
    }
    if s.available() && !s.legacy {
        persist(&plan, p, s).map_err(|e| e.to_string())?;
    } else if plan.saved > 0 {
        return Err(tr("保存先を確認できないためライブラリを修正できません").into());
    }
    if plan.queue > 0 {
        p.repair_paths(&plan.changes);
    }
    Ok(plan.count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        player::page,
        store::{read, Item, Lane},
    };

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let time = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let root =
                std::env::temp_dir().join(format!("mimi-repair-{}-{time}", std::process::id()));
            fs::create_dir(&root).unwrap();
            fs::create_dir_all(root.join("new/album")).unwrap();
            fs::write(root.join("new/album/01.flac"), b"recording").unwrap();
            Self(root)
        }
        fn file(&self, name: &str) -> PathBuf {
            self.0.join(name)
        }
        fn old(&self) -> PathBuf {
            self.file("old/album/01.flac")
        }
        fn new_file(&self) -> PathBuf {
            self.file("new/album/01.flac")
        }
        fn plan(&self, p: &Player, s: &Store, saved: bool) -> Plan {
            preview(p, s, self.file("old"), self.file("new"), saved)
                .recv()
                .unwrap()
                .unwrap()
        }
        fn model(&self) -> (Player, Store) {
            let mut p = Player::with_mixer(Err("test".into()));
            let first = Track {
                path: self.old(),
                stamp: Stamp::read(&self.new_file()),
                alias: "first".into(),
                start: 1.,
                end: 9.,
                fade_in: 2.,
                ..Default::default()
            };
            let second = Track {
                alias: "second".into(),
                start: 3.,
                ..first.clone()
            };
            p.set_queue(0, vec![first, second], 1, 4., false);
            p.add_tracks(1, vec![page("https://nico.ms/sm1").unwrap()]);
            p.panes[1].state.playing = true;
            let mut s = Store::open(true);
            s.data.items.push(Item {
                id: 1,
                name: "set".into(),
                folder: "".into(),
                set: true,
                data: Snapshot {
                    count: 1,
                    master: None,
                    lanes: vec![Lane::from(&p.panes[0], false)],
                },
            });
            (p, s)
        }
        fn storage(&self, s: &mut Store) {
            s.dir = self.file("NativeData");
            fs::create_dir(&s.dir).unwrap();
            s.lock = Some(File::create(s.dir.join("session.lock")).unwrap());
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn roots_are_from_missing_local_references_only_and_preview_is_read_only() {
        let f = Fixture::new();
        let (mut p, s) = f.model();
        p.add_tracks(
            0,
            vec![
                Track::from(f.file("old/album/02.flac")),
                Track::from(f.file("old/album/../01.flac")),
                Track::from(f.file("old/sub/04.flac")),
            ],
        );
        fs::create_dir_all(f.file("old/sub")).unwrap();
        fs::write(f.file("old/sub/04.flac"), b"").unwrap();
        fs::create_dir_all(f.file("new/sub")).unwrap();
        fs::write(f.file("new/sub/04.flac"), b"recording").unwrap();
        fs::write(f.file("new/02.flac"), b"wrong folder").unwrap();
        let options = roots(&p, &s).recv().unwrap();
        assert!(options.contains(&f.file("old/album")));
        assert!(options.contains(&f.file("old")));
        assert!(!options.contains(&f.file("old/sub")));
        let summary = f.plan(&p, &s, true);
        assert_eq!((summary.count, summary.unknown, summary.skipped), (1, 0, 1));
        assert_eq!((summary.queue, summary.saved), (2, 2));
        assert_eq!(p.panes[0].queue[1].path, f.old());
        assert!(!f.file("NativeData").exists());
    }

    #[test]
    fn repair_requires_verification_and_keeps_unrelated_playback_and_clips() {
        let f = Fixture::new();
        let (mut p, mut s) = f.model();
        let unverified = f.plan(&p, &s, false);
        assert!(apply(unverified, &mut p, &mut s).is_err());
        let plan = verify(f.plan(&p, &s, false)).recv().unwrap().unwrap();
        assert_eq!(apply(plan, &mut p, &mut s), Ok(1));
        let lane = &p.panes[0];
        assert!(lane.queue.iter().all(|t| t.path == f.new_file()));
        assert_eq!(lane.index, 1);
        assert_eq!(lane.state.position, 4.);
        assert_eq!(lane.queue[1].alias, "second");
        assert_eq!(lane.queue[1].fade_in, 2.);
        assert!(p.panes[1].running());
        assert_eq!(s.data.items[0].data.lanes[0].tracks[0].path, f.old());
        assert_eq!(fs::read(f.new_file()).unwrap(), b"recording");
    }

    #[test]
    fn unknown_and_conflicting_stamps_are_distinguished() {
        let f = Fixture::new();
        let (mut p, s) = f.model();
        let unknown = f.file("old/album/other.wav");
        fs::write(f.file("new/album/other.wav"), b"other").unwrap();
        p.add_tracks(0, vec![Track::from(unknown)]);
        p.panes[0].queue[1].stamp = Stamp::import(Some(88888), Some(123.));
        let mut plan = f.plan(&p, &s, false);
        assert_eq!((plan.count, plan.unknown, plan.skipped), (1, 1, 1));
        assert_eq!(plan.exclude_unknown(), 1);
        assert_eq!((plan.count, plan.skipped, plan.queue), (0, 2, 0));
        assert!(verify(plan).recv().unwrap().is_err());
        p.panes[0].queue[0].stamp = None;
        p.panes[0].queue[1].stamp = None;
        let mut replacement = p.panes[0].queue[2].clone();
        replacement.stamp = Stamp::read(&f.new_file());
        replacement.path = f.file("old/somethingelse.wav");
        p.edit(0, 2, replacement);
        assert_eq!(p.panes[0].queue[2].stamp, None);
    }

    #[test]
    fn removing_unknown_targets_retains_only_known_matching_rows() {
        let f = Fixture::new();
        let (mut p, mut s) = f.model();
        f.storage(&mut s);
        let old = f.file("old/album/other.wav");
        fs::write(f.file("new/album/other.wav"), b"recording").unwrap();
        p.add_tracks(0, vec![Track::from(old.clone())]);
        s.data.items[0].data.lanes[0]
            .tracks
            .push(Track::from(old.clone()));
        let mut plan = f.plan(&p, &s, true);
        assert_eq!(
            (plan.count, plan.unknown, plan.queue, plan.saved),
            (2, 1, 3, 3)
        );
        assert_eq!(plan.exclude_unknown(), 1);
        assert_eq!(
            (plan.count, plan.unknown, plan.queue, plan.saved),
            (1, 0, 2, 2)
        );
        let verified = verify(plan).recv().unwrap().unwrap();
        assert_eq!(apply(verified, &mut p, &mut s), Ok(1));
        assert_eq!(p.panes[0].queue[0].path, f.new_file());
        assert_eq!(p.panes[0].queue[2].path, old);
        assert_eq!(s.data.items[0].data.lanes[0].tracks[2].path, old);
    }

    #[test]
    fn stale_source_candidate_and_queue_cancel_the_batch() {
        let f = Fixture::new();
        let (mut p, mut s) = f.model();
        let present = f.plan(&p, &s, false);
        let changed = f.plan(&p, &s, false);
        let reordered = verify(f.plan(&p, &s, false)).recv().unwrap().unwrap();
        p.add_tracks(0, vec![Track::from(f.old())]);
        assert!(apply(reordered, &mut p, &mut s).is_err());
        fs::write(f.new_file(), b"changed in preview").unwrap();
        assert!(verify(changed).recv().unwrap().is_err());
        fs::create_dir_all(f.file("old/album")).unwrap();
        fs::write(f.old(), b"restored").unwrap();
        assert!(verify(present).recv().unwrap().is_err());
        assert_eq!(f.plan(&p, &s, false).count, 0);
        assert!(p.panes[0].queue.iter().all(|t| t.path == f.old()));
    }

    #[cfg(unix)]
    #[test]
    fn symlink_cannot_escape_selected_root() {
        let f = Fixture::new();
        let (mut p, s) = f.model();
        fs::create_dir_all(f.file("outside")).unwrap();
        fs::write(f.file("outside/extra.wav"), b"outside").unwrap();
        std::os::unix::fs::symlink(f.file("outside"), f.file("new/link")).unwrap();
        p.add_tracks(0, vec![Track::from(f.file("old/link/extra.wav"))]);
        let plan = f.plan(&p, &s, false);
        assert_eq!((plan.count, plan.skipped), (1, 1));
    }

    #[test]
    fn save_backs_up_prior_library_and_session_before_atomic_replacement() {
        let f = Fixture::new();
        let (mut p, mut s) = f.model();
        f.storage(&mut s);
        let plan = verify(f.plan(&p, &s, true)).recv().unwrap().unwrap();
        assert_eq!(apply(plan, &mut p, &mut s), Ok(1));
        let saved = read(&s.dir.join("native.v1.json")).unwrap();
        assert_eq!(saved.items[0].data.lanes[0].tracks[1].path, f.new_file());
        assert_eq!(saved.session.unwrap().lanes[0].tracks[0].path, f.new_file());
        let folder = fs::read_dir(s.dir.join("Backups"))
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        let original = read(&folder.join("native.v1.json")).unwrap();
        assert_eq!(original.items[0].data.lanes[0].tracks[1].path, f.old());
        assert_eq!(original.session.unwrap().lanes[0].tracks[0].path, f.old());
    }

    #[test]
    fn changed_profile_or_failed_backup_keeps_original_references() {
        for changed in [true, false] {
            let f = Fixture::new();
            let (mut p, mut s) = f.model();
            f.storage(&mut s);
            s.save(&p).unwrap();
            let plan = verify(f.plan(&p, &s, true)).recv().unwrap().unwrap();
            let profile = s.dir.join("native.v1.json");
            if changed {
                fs::write(&profile, b"externally changed").unwrap();
            } else {
                fs::write(s.dir.join("Backups"), b"not a folder").unwrap();
            }
            let before = fs::read(&profile).unwrap();
            assert!(apply(plan, &mut p, &mut s).is_err());
            assert_eq!(fs::read(&profile).unwrap(), before);
            assert_eq!(p.panes[0].queue[1].path, f.old());
            assert_eq!(s.data.items[0].data.lanes[0].tracks[0].path, f.old());
        }
    }
}
