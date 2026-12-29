//! A row is distinct from its file. Only row identities and removed tracks
//! enter history. Moving a row keeps its identity and later edits survive undo.
use super::{Collection, Pane, Player, Stamp, Track};
use crate::i18n::t as tr;
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct Row {
    id: u64,
    pub(super) demo: bool,
}
impl Row {
    fn new(demo: bool) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            demo,
        }
    }
}
struct Change {
    pane: usize,
    collection: Option<Collection>,
    before: Vec<Row>,
    after: Vec<Row>,
    index: usize,
}
#[derive(Default)]
pub(super) struct Undo {
    changed: Vec<Change>,
    removed: HashMap<Row, Track>,
}
type Layout = (usize, Vec<Row>, usize);
impl Pane {
    fn append(&mut self, mut tracks: Vec<Track>, demo: bool) {
        for item in &mut tracks {
            item.sanitize();
            // Built-in names are translated when drawn. Never persist the
            // file stem as a user alias for those tracks.
            if demo && item.alias.is_empty() && crate::art::demo_index(&item.path).is_none() {
                item.alias = item
                    .path
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
            }
        }
        self.rows.extend(tracks.iter().map(|_| Row::new(demo)));
        self.queue.extend(tracks);
        self.demo = !self.rows.is_empty() && self.rows.iter().all(|row| row.demo);
    }
    fn reset_rows(&mut self) {
        self.collection = None;
        self.queue.clear();
        self.rows.clear();
        self.durations.reset();
        self.anchor = None;
        self.selected.clear();
        self.scroll = 0;
    }
    fn idle(&self) -> bool {
        !self.running() && (self.queue.is_empty() || self.demo)
    }
}
impl Player {
    /// Include the undo history, so undoing a clear cannot resurrect the
    /// old name or a link to an item which has since been deleted.
    pub fn sync_sources(&mut self, lookup: impl Fn(u64) -> Option<Collection>) {
        for entry in self.panes.iter_mut().map(|p| &mut p.collection).chain(
            self.history
                .iter_mut()
                .flat_map(|u| u.changed.iter_mut().map(|c| &mut c.collection)),
        ) {
            if let Some(source) = entry {
                *entry = lookup(source.id);
            }
        }
    }
    pub fn add(&mut self, i: usize, files: Vec<PathBuf>, demo: bool) {
        self.add_rows(i, files.into_iter().map(Track::from).collect(), demo)
    }
    pub fn add_tracks(&mut self, i: usize, mut tracks: Vec<Track>) {
        self.prepare_new(&mut tracks);
        self.add_rows(i, tracks, false)
    }
    // Apply this preference only to new links. Restoring a playlist, undoing
    // a change or copying an edited region must keep explicit clip times.
    fn prepare_new(&self, tracks: &mut Vec<Track>) {
        tracks.retain(Track::valid);
        if !self.url_start {
            for track in tracks.iter_mut().filter(|t| t.is_web()) {
                track.start = 0.;
            }
        }
    }
    fn add_rows(&mut self, i: usize, tracks: Vec<Track>, demo: bool) {
        if tracks.is_empty() {
            return;
        }
        let p = &mut self.panes[i];
        if p.demo {
            p.reset_rows();
        }
        let load = p.queue.is_empty();
        p.append(tracks, demo);
        if load {
            self.select(i, 0, false)
        }
    }
    /// Shell "Open with" requests can arrive while another pane is playing.
    /// Unlike a drop on a specific pane, never discard an active demo unless
    /// the requested mode explicitly replaces the queue.
    pub fn external(&mut self, mut files: Vec<Track>, target: &str, mode: &str) -> Option<usize> {
        self.prepare_new(&mut files);
        if self.count == 0 || files.is_empty() {
            return None;
        }
        let i = match target {
            "last" if self.active < self.count => self.active,
            "empty" => self.panes[..self.count]
                .iter()
                .position(Pane::idle)
                .unwrap_or(0),
            _ => 0,
        };
        let p = &mut self.panes[i];
        if mode == "replace" || p.idle() {
            p.reset_rows();
        }
        let play = !matches!(mode, "append" | "next");
        let n = p.queue.len();
        let added = files.len();
        p.append(files, false);
        if n == 0 || play {
            self.select(i, n, play);
        } else if mode == "next" && p.index + 1 < n {
            let at = p.index + 1;
            p.queue[at..].rotate_right(added);
            p.rows[at..].rotate_right(added);
            for k in &mut p.selected {
                if *k >= at {
                    *k += added;
                }
            }
            p.durations.cursor = p.durations.cursor.min(at);
        }
        Some(i)
    }
    pub fn set_queue(
        &mut self,
        i: usize,
        mut tracks: Vec<Track>,
        index: usize,
        position: f64,
        demo: bool,
    ) {
        self.history.clear();
        tracks.retain(Track::valid);
        let p = &mut self.panes[i];
        p.reset_rows();
        p.append(tracks, demo);
        self.select(i, index, false);
        if position > 0. && !self.panes[i].is_web() {
            if let Some(track) = self.panes[i].track() {
                let (start, end) = track.bounds(self.panes[i].duration());
                self.seek(
                    i,
                    if end > 0. && position >= end {
                        start
                    } else {
                        position
                    },
                )
            }
        }
    }
    pub fn choose(&mut self, i: usize, k: usize, ctrl: bool, shift: bool) {
        if i >= self.count || k >= self.panes[i].queue.len() {
            return;
        }
        for (j, p) in self.panes.iter_mut().enumerate() {
            if i != j {
                p.selected.clear()
            }
        }
        self.active = i;
        let p = &mut self.panes[i];
        if shift {
            let a = p
                .anchor
                .and_then(|row| p.rows.iter().position(|&r| r == row))
                .unwrap_or(0);
            p.selected = (a.min(k)..=a.max(k)).collect();
        } else {
            p.anchor = Some(p.rows[k]);
            if !ctrl {
                p.selected.clear();
            }
            if let Some(n) = p.selected.iter().position(|&x| x == k) {
                p.selected.remove(n);
            } else {
                p.selected.push(k)
            }
        }
    }
    pub fn deselect(&mut self) {
        for p in &mut self.panes {
            p.selected.clear();
        }
    }
    pub fn select_all(&mut self, i: usize) {
        self.deselect();
        self.active = i;
        self.panes[i].selected = (0..self.panes[i].queue.len()).collect();
    }

    // Resolve all affected panes together so a playing track which merely
    // changes index needs neither a fresh reader nor another waveform.
    fn rearrange(&mut self, layouts: Vec<Layout>, mut tracks: HashMap<Row, Track>, record: bool) {
        if layouts
            .iter()
            .all(|(i, rows, _)| self.panes[*i].rows == *rows)
        {
            return;
        }
        for (i, _, _) in &layouts {
            let p = &mut self.panes[*i];
            tracks.extend(p.rows.iter().copied().zip(std::mem::take(&mut p.queue)));
        }
        let mut changed = Vec::new();
        for (i, rows, fallback) in layouts {
            let p = &mut self.panes[i];
            let indices: HashMap<_, _> = rows.iter().copied().zip(0..).collect();
            p.durations.reorder(&indices);
            let current = p
                .rows
                .get(p.index)
                .and_then(|row| indices.get(row))
                .copied();
            p.selected = p
                .selected
                .iter()
                .filter_map(|k| indices.get(p.rows.get(*k)?).copied())
                .collect();
            p.queue = rows.iter().map(|row| tracks.remove(row).unwrap()).collect();
            p.scroll = p.scroll.min(rows.len().saturating_sub(1));
            p.demo = !rows.is_empty() && rows.iter().all(|r| r.demo);
            let before = std::mem::replace(&mut p.rows, rows);
            if record {
                changed.push(Change {
                    pane: i,
                    collection: p.collection.clone(),
                    before,
                    after: p.rows.clone(),
                    index: p.index,
                });
            }
            if p.queue.is_empty() {
                p.collection = None;
            }
            if let Some(index) = current {
                p.index = index;
            } else {
                self.select(i, fallback, false);
            }
        }
        if record {
            if self.history.len() == 20 {
                self.history.pop_front();
            }
            self.history.push_back(Undo {
                changed,
                removed: tracks,
            });
        }
    }
    pub fn undo(&mut self) {
        let Some(record) = self.history.back() else {
            return;
        };
        if record
            .changed
            .iter()
            .any(|c| c.pane >= self.count || self.panes[c.pane].rows != c.after)
        {
            // A hidden pane may return. Do not discard or skip a blocked edit.
            return;
        }
        let record = self.history.pop_back().unwrap();
        let edits = record
            .changed
            .into_iter()
            .map(|c| {
                self.panes[c.pane].collection = c.collection;
                (c.pane, c.before, c.index)
            })
            .collect();
        self.rearrange(edits, record.removed, false);
    }
    pub fn transfer(&mut self, src: usize, dst: usize, at: usize, copy: bool) {
        if src >= self.count || dst >= self.count {
            return;
        }
        let source = &self.panes[src];
        let target = &self.panes[dst];
        if source.selected.is_empty() {
            return;
        }
        let mut at = at.min(target.rows.len());
        let mut selected = vec![false; source.rows.len()];
        for &k in &source.selected {
            if k >= selected.len() {
                return;
            }
            selected[k] = true;
        }
        let mut inserted = Vec::new();
        let mut extra = HashMap::new();
        let mut kept = Vec::new();
        // Insertion order follows the source queue, not Ctrl-click order.
        for (k, &row) in source.rows.iter().enumerate() {
            if selected[k] {
                if copy {
                    let id = Row::new(row.demo);
                    extra.insert(id, source.queue[k].clone());
                    inserted.push(id);
                } else {
                    inserted.push(row);
                }
            } else if !copy {
                kept.push(row);
            }
        }
        let mut edits = Vec::new();
        let mut rows = if src == dst && !copy {
            at -= selected[..at].iter().filter(|&&x| x).count();
            kept
        } else {
            if !copy {
                edits.push((src, kept, source.index));
            }
            target.rows.clone()
        };
        let n = inserted.len();
        rows.splice(at..at, inserted);
        edits.push((dst, rows, target.index));
        self.rearrange(edits, extra, true);
        self.deselect();
        self.active = dst;
        let p = &mut self.panes[dst];
        p.selected = (at..at + n).collect();
        p.anchor = p.rows.get(at).copied();
        if at < p.scroll || at >= p.scroll + 2 {
            p.scroll = at;
        }
    }
    pub fn duplicate(&mut self, i: usize) {
        if let Some(last) = self.panes[i].selected.iter().copied().max() {
            self.transfer(i, i, last + 1, true)
        }
    }
    fn exclude(&mut self, i: usize, indices: &[usize]) {
        let p = &self.panes[i];
        if indices.is_empty() {
            return;
        }
        let mut remove = vec![false; p.rows.len()];
        for &k in indices {
            if k < remove.len() {
                remove[k] = true;
            }
        }
        let keep = p
            .rows
            .iter()
            .zip(remove)
            .filter_map(|(&r, del)| (!del).then_some(r))
            .collect();
        self.rearrange(vec![(i, keep, p.index)], HashMap::new(), true);
        self.deselect();
    }
    pub fn remove(&mut self, i: usize, k: usize) {
        self.exclude(i, &[k])
    }
    pub fn delete_selected(&mut self, i: usize) {
        let selected = std::mem::take(&mut self.panes[i].selected);
        self.exclude(i, &selected);
    }
    pub fn clear(&mut self, i: usize) {
        self.rearrange(
            vec![(i, Vec::new(), self.panes[i].index)],
            HashMap::new(),
            true,
        );
    }
    pub fn shuffle(&mut self, i: usize) {
        let p = &self.panes[i];
        let first = p.index + 1;
        if p.rows.len() <= first + 1 {
            return;
        }
        let mut rows = p.rows.clone();
        // Fisher-Yates over the remaining queue only.
        let mut seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64
            | 1;
        for k in (first + 1..rows.len()).rev() {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let j = first + seed as usize % (k - first + 1);
            rows.swap(j, k);
        }
        self.rearrange(vec![(i, rows, p.index)], HashMap::new(), false);
    }
    pub fn edit(&mut self, i: usize, k: usize, mut track: Track) {
        if !track.valid() {
            return;
        }
        let p = &mut self.panes[i];
        let Some(old) = p.queue.get(k) else {
            return;
        };
        track.sanitize();
        let current = k == p.index;
        let replaced = old.path != track.path || old.url() != track.url();
        track.stamp = if replaced { None } else { old.stamp };
        if !replaced && old.is_web() {
            // Metadata may have advanced while the clip editor was open.
            track.web = old.web.clone();
        }
        let duration = if !replaced { p.row_duration(k) } else { 0. };
        let (start, end) = track.bounds(duration);
        if (track.start != 0. || track.end != 0.)
            && (duration > 0. || track.end > 0.)
            && end - start < 0.1 - 1e-9
        {
            self.error = Some(tr("再生範囲は0.1秒以上にしてください").into());
            return;
        }
        if replaced {
            p.durations.invalidate(p.rows[k]);
            if p.rows[k].demo {
                p.rows[k] = Row::new(false);
                p.demo = false;
                p.anchor = None;
                if old
                    .path
                    .file_stem()
                    .is_some_and(|name| name == std::ffi::OsStr::new(&track.alias))
                {
                    track.alias.clear()
                }
            }
        }
        p.queue[k] = track;
        if current {
            if replaced {
                self.select(i, k, false);
            } else {
                let reset = duration > 0. && (p.state.position < start || p.state.position >= end);
                self.apply(i);
                if reset && !self.panes[i].is_web() {
                    self.seek(i, start);
                }
            }
        }
    }
    pub fn copy_edit(&mut self, i: usize, k: usize, mut track: Track) {
        if !track.valid() {
            return;
        }
        let p = &self.panes[i];
        let Some(old) = p.rows.get(k) else { return };
        track.sanitize();
        track.stamp = if p.queue[k].path == track.path {
            p.queue[k].stamp
        } else {
            None
        };
        let id = Row::new(old.demo);
        let mut rows = p.rows.clone();
        rows.insert(k + 1, id);
        self.rearrange(
            vec![(i, rows, p.index)],
            HashMap::from([(id, track)]),
            false,
        );
    }

    /// The caller checked that affected current rows are stopped and the
    /// profile was saved. Reopen only these readers, always paused.
    pub fn repair_paths(&mut self, changes: &HashMap<PathBuf, (PathBuf, Stamp)>) {
        for i in 0..self.panes.len() {
            let p = &mut self.panes[i];
            let mut current = false;
            for (k, t) in p.queue.iter_mut().enumerate() {
                if t.is_web() || p.rows[k].demo {
                    continue;
                }
                if let Some((new, stamp)) = changes.get(&t.path) {
                    t.path = new.clone();
                    t.stamp = Some(*stamp);
                    p.durations.invalidate(p.rows[k]);
                    current |= k == p.index;
                }
            }
            if current {
                let index = p.index;
                let position = p.state.position;
                self.select(i, index, false);
                if position > 0. {
                    self.seek(i, position);
                }
            }
        }
        // Removed rows in older undo records can still contain obsolete paths.
        self.history.clear();
    }
}
