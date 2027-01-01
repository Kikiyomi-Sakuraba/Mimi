//! Native owns its data directory. Original Mimi profiles are never opened automatically.
use crate::i18n::t as tr;
pub mod catalog;
pub mod import;
pub(crate) mod palette;
pub mod repair;
use crate::{
    art,
    player::{EqMemory, Equalizer, Pane, Player, Track},
};
use serde::{Deserialize, Serialize};
use std::{
    env,
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Preferences {
    pub updates: crate::updates::Preferences,
    pub theme: u8,
    pub tray: bool,
    pub wallpaper: crate::wall::Options,
    pub colors: [u32; 3],
    pub custom: bool,
    pub base_color: Option<u32>,
    pub auto: Option<[bool; 3]>,
    pub restore: bool,
    pub mini_width: u32,
    pub covers: bool,
    pub width_mode: u8,
    pub widths: [u32; 3],
    pub preferred_pane: Option<f32>,
    pub height: u32,
    pub alarm_file: Option<PathBuf>,
    pub alarm_volume: u8,
    pub alarm_boost_confirmed: bool,
    pub alarm_fade: u32,
    pub sleep_fade: u32,
    pub output: String,
    pub open_target: String,
    pub open_mode: String,
    pub web_window: bool,
    pub video_art: bool,
    pub url_start: bool,
    pub tips: bool,
    pub language: u8,
    pub clock: crate::timers::Choices,
}
pub const DARK: [u32; 3] = [0xb9a2ff, 0x70ddc4, 0xffb482];
pub const LIGHT: [u32; 3] = [0x6643bc, 0x087666, 0xa45413];
impl Default for Preferences {
    fn default() -> Self {
        Self {
            updates: Default::default(),
            theme: 0,
            tray: false,
            wallpaper: Default::default(),
            colors: DARK,
            custom: false,
            base_color: None,
            auto: None,
            restore: true,
            mini_width: 460,
            covers: true,
            width_mode: 0,
            widths: [750, 1130, 1350],
            preferred_pane: None,
            height: 790,
            alarm_file: None,
            alarm_volume: 20,
            alarm_boost_confirmed: false,
            alarm_fade: 60,
            sleep_fade: 30,
            output: String::new(),
            open_target: "first".into(),
            open_mode: "play".into(),
            web_window: true,
            video_art: true,
            url_start: false,
            tips: true,
            language: 0,
            clock: Default::default(),
        }
    }
}
impl Preferences {
    /// The OS can skip Resized when only the number of panes changes. Record
    /// the new layout even in that case, so the next launch uses its width.
    pub fn layout_width(&mut self, old: usize, n: usize, current: f64, limit: f64) -> f64 {
        let width = match self.width_mode {
            1 => {
                let pane = *self
                    .preferred_pane
                    .get_or_insert_with(|| crate::view::pane_width(current as f32, old));
                crate::view::width_for_panes(pane, n) as f64
            }
            2 => self.widths[n - 1] as f64,
            _ => current,
        }
        .min(limit)
        .max(crate::min_size(n).width)
        .round();
        self.widths[n - 1] = width as u32;
        width
    }
    pub fn resized(&mut self, count: usize, width: u32) {
        // A programmatic resize may be constrained by the monitor or by
        // the minimum width. Only learn a new pane width on a manual resize.
        if self.width_mode == 1 && self.widths[count - 1].abs_diff(width) > 1 {
            self.preferred_pane = Some(crate::view::pane_width(width as f32, count));
        }
        self.widths[count - 1] = width;
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Lane {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    collection: Option<crate::player::Collection>,
    #[serde(default)]
    no_eq: bool,
    pub tracks: Vec<Track>,
    pub index: usize,
    position: f64,
    playing: bool,
    demo: bool,
    gain: f32,
    pan: f32,
    swap: bool,
    mono: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cut: Option<crate::mixer::Channel>,
    repeat: u8,
    muted: bool,
    remaining: bool,
    eq: Equalizer,
    base: Equalizer,
    remember: bool,
    open: bool,
}
impl Lane {
    pub fn from(p: &Pane, resume: bool) -> Self {
        Self {
            collection: None,
            no_eq: false,
            tracks: p.queue.clone(),
            index: p.index,
            position: if p.is_web() { 0. } else { p.state.position },
            playing: resume || p.state.playing,
            demo: p.demo,
            gain: p.params.gain,
            pan: p.params.pan,
            swap: p.params.swap,
            mono: p.params.mono,
            cut: p.params.cut,
            repeat: p.repeat,
            muted: p.muted,
            remaining: p.remaining,
            eq: Equalizer {
                gains: p.eq,
                on: p.eq_on,
            },
            base: p.base,
            remember: p.remember,
            open: p.eq_open,
        }
    }
    fn valid(&self) -> bool {
        self.index < self.tracks.len().max(1)
            && self.position >= 0.
            && self.position <= 1e9
            && (0.0..=1.).contains(&self.gain)
            && (-1.0..=1.).contains(&self.pan)
            && self.repeat < 3
            && self
                .eq
                .gains
                .iter()
                .chain(&self.base.gains)
                .all(|g| g.abs() <= 6.)
            && self.tracks.iter().all(|t| {
                (match t.url() {
                    None => !t.path.as_os_str().is_empty(),
                    Some(url) => t.path.as_os_str().is_empty() && crate::player::canonical(url),
                }) && t.start >= 0.
                    && t.start < 1e9
                    && t.end.abs() < 1e9
                    && (t.end <= 0. || t.end > t.start)
                    && t.volume_pct.is_none_or(|n| n <= Track::MAX_VOLUME)
                    && [t.fade_in, t.fade_out]
                        .iter()
                        .all(|s| (0.0..=crate::mixer::MAX_TRACK_FADE).contains(s))
            })
    }
    fn relocate(&mut self) {
        // Resolve demo-only queues against the executable after moving a portable build.
        if self.demo {
            for t in &mut self.tracks {
                if let Some(i) = art::NAMES
                    .iter()
                    .position(|&s| Some(s) == t.path.file_stem().and_then(|s| s.to_str()))
                {
                    t.path = art::demo(i)
                }
            }
        }
    }
    pub fn load(&self, app: &mut Player, i: usize, list: bool) {
        if list {
            // Playlist EQ supplies the baseline before selecting the first
            // row. A remembered EQ for that specific file still wins.
            if !self.no_eq {
                app.panes[i].base = self.eq;
            }
        } else {
            let p = &mut app.panes[i];
            p.params.gain = self.gain;
            p.params.pan = self.pan;
            p.params.swap = self.swap;
            p.params.mono = self.mono;
            p.params.cut = self.cut;
            p.repeat = self.repeat;
            p.muted = self.muted;
            p.remaining = self.remaining;
            p.eq_open = self.open;
        }
        app.set_queue(
            i,
            self.tracks.clone(),
            if list { 0 } else { self.index },
            if list { 0. } else { self.position },
            self.demo,
        );
        if !list {
            app.restore_eq(i, self.base, self.eq, self.remember);
        }
        app.apply(i);
        app.resume[i] = !list && i < app.count && self.playing && !self.tracks.is_empty();
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Snapshot {
    pub lanes: Vec<Lane>,
    pub count: usize,
    pub(super) master: Option<f32>,
}
impl Snapshot {
    pub fn from(app: &Player, session: bool) -> Self {
        let len = if session { 3 } else { app.count };
        Self {
            lanes: (0..len)
                .map(|i| {
                    let mut lane = Lane::from(&app.panes[i], session && app.resume[i]);
                    if session {
                        lane.collection = app.panes[i].collection.clone();
                    } else {
                        // Editing a set's snapshot must not overwrite file EQs.
                        lane.remember = false;
                    }
                    lane
                })
                .collect(),
            count: app.count,
            master: session.then_some(app.master),
        }
    }
    fn valid(&self) -> bool {
        (1..=3).contains(&self.lanes.len())
            && (1..=self.lanes.len()).contains(&self.count)
            && self.master.is_none_or(|v| (0.0..=1.).contains(&v))
            && self.lanes.iter().all(Lane::valid)
    }
    pub fn load(&self, app: &mut Player, session: bool) {
        app.pause_all();
        app.resume = [false; 3];
        app.set_count(self.count);
        if let Some(value) = self.master.filter(|_| session) {
            app.set_master(value)
        }
        let len = if session {
            self.lanes.len()
        } else {
            self.count
        };
        for (i, l) in self.lanes.iter().take(len).enumerate() {
            l.load(app, i, false);
            if !session {
                app.panes[i].remember = false;
            }
            if session && !app.panes[i].queue.is_empty() {
                app.panes[i].collection = l.collection.clone();
            }
        }
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Item {
    #[serde(default)]
    pub id: u64,
    pub name: String,
    pub folder: String,
    pub set: bool,
    pub data: Snapshot,
}
#[derive(Serialize, Deserialize)]
pub struct Data {
    pub version: u32,
    pub prefs: Preferences,
    pub items: Vec<Item>,
    #[serde(default)]
    pub eq_presets: Vec<(String, [f32; 10])>,
    #[serde(default)]
    pub folders: [Vec<String>; 2],
    memory: Vec<EqMemory>,
    session: Option<Snapshot>,
}
impl Default for Data {
    fn default() -> Self {
        Self {
            version: 1,
            prefs: Preferences::default(),
            items: Vec::new(),
            eq_presets: vec![],
            folders: Default::default(),
            memory: vec![],
            session: None,
        }
    }
}
impl Data {
    fn valid(&self) -> bool {
        let p = &self.prefs;
        self.version == 1
            && p.theme <= 2
            && (p.language as usize) < crate::i18n::NAMES.len()
            && p.clock.valid()
            && self.eq_presets.iter().all(|(name, values)| {
                !name.trim().is_empty()
                    && name.chars().count() <= 40
                    && values.iter().all(|x| x.abs() <= 6.)
            })
            && matches!(p.open_target.as_str(), "first" | "last" | "empty")
            && matches!(p.open_mode.as_str(), "play" | "append" | "next" | "replace")
            && p.wallpaper.fit <= 2
            && p.wallpaper.anchor <= 4
            && p.base_color.is_none_or(|v| v <= 0xffffff)
            && p.wallpaper.blur <= 32
            && p.wallpaper.transparency <= 100
            && p.wallpaper.opacity <= 100
            && p.width_mode <= 2
            && p.preferred_pane
                .is_none_or(|w| (100.0..=16384.0).contains(&w))
            && (380..=800).contains(&p.mini_width)
            && p.widths.iter().all(|&w| (480..=16384).contains(&w))
            && (440..=16384).contains(&p.height)
            && p.alarm_volume <= crate::timers::MAX_VOLUME
            && p.alarm_fade <= 3600
            && p.sleep_fade <= 3600
            && p.colors.iter().all(|&v| v <= 0xffffff)
            && self.session.as_ref().is_none_or(Snapshot::valid)
            && self
                .items
                .iter()
                .all(|i| !i.name.is_empty() && i.data.valid() && (i.set || i.data.lanes.len() == 1))
    }
}
const MAX: u64 = 32 << 20;
fn folder() -> io::Result<PathBuf> {
    Ok(env::current_exe()?.with_file_name("NativeData"))
}
fn legacy_folder() -> io::Result<PathBuf> {
    #[cfg(windows)]
    let root = env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(not(windows))]
    let root = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));
    Ok(root
        .filter(|p| p.is_absolute())
        .ok_or_else(|| io::Error::other(tr("保存先を取得できません")))?
        .join("Mimi-Native")
        .join("Data"))
}
fn read(path: &Path) -> io::Result<Data> {
    let file = match File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Data::default()),
        Err(e) => return Err(e),
    };
    let mut bytes = vec![];
    file.take(MAX + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX {
        return Err(io::Error::other(tr("保存データが大きすぎます")));
    }
    let data: Data = serde_json::from_slice(&bytes)?;
    if !data.valid() {
        return Err(io::Error::other(tr(
            "保存形式が不正か、新しいバージョンです",
        )));
    }
    Ok(data)
}
pub struct Store {
    pub dir: PathBuf,
    pub data: Data,
    lock: Option<File>,
    pub warning: Option<String>,
    pub legacy: bool,
    last: u64,
}
impl Store {
    pub fn open(temporary: bool) -> Self {
        let mut s = Self {
            dir: PathBuf::new(),
            data: Data::default(),
            lock: None,
            warning: None,
            legacy: false,
            last: 0,
        };
        if !temporary {
            if let Err(e) = s.initialize() {
                s.warning = Some(trf!("自動保存を停止しました　{e}", e = e));
            }
        }
        s
    }
    fn initialize(&mut self) -> io::Result<()> {
        self.dir = folder()?;
        fs::create_dir_all(&self.dir)?;
        let lock = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.dir.join("session.lock"))?;
        lock.try_lock()
            .map_err(|_| io::Error::other(tr("別の Mimi が保存先を使用中です")))?;
        let path = self.dir.join("native.v1.json");
        self.legacy = !path.try_exists()?
            && !self.dir.with_file_name("portable.ini").exists()
            && legacy_folder().is_ok_and(|f| f.join("native.v1.json").is_file());
        self.data = read(&path)?;
        self.data.sync_folders();
        self.lock = Some(lock);
        for item in &mut self.data.items {
            for lane in &mut item.data.lanes {
                lane.relocate()
            }
        }
        Ok(())
    }
    // A portable copy may be removable or shared. Only copy old profile data
    // after explicit consent, and never open the old file for writing.
    pub fn migrate(&mut self) -> io::Result<()> {
        let file = legacy_folder()?.join("native.v1.json");
        if !self.legacy || !file.is_file() || !self.available() {
            return Err(io::Error::other(tr("以前の保存先を確認してください")));
        }
        let mut data = read(&file)?;
        data.sync_folders();
        for lane in data.items.iter_mut().flat_map(|i| &mut i.data.lanes) {
            lane.relocate()
        }
        self.data = data;
        self.legacy = false;
        Ok(())
    }
    pub fn restore(&mut self, app: &mut Player) {
        app.web_window = self.data.prefs.web_window;
        app.video_art = self.data.prefs.video_art;
        app.url_start = self.data.prefs.url_start;
        app.eq_memory = std::mem::take(&mut self.data.memory);
        if !self.data.prefs.output.is_empty() {
            app.set_output(&self.data.prefs.output)
        }
        if self.data.prefs.restore {
            if let Some(mut session) = self.data.session.take() {
                for lane in &mut session.lanes {
                    lane.relocate()
                }
                session.load(app, true);
                self.data.sync_collections(app);
                return;
            }
        }
        demos(app);
    }
    pub fn available(&self) -> bool {
        self.lock.is_some()
    }
    pub fn save(&mut self, app: &Player) -> io::Result<()> {
        if self.lock.is_none() || self.legacy {
            return Ok(());
        }
        self.data.prefs.output = app.output.clone();
        self.data.session = self.data.prefs.restore.then(|| Snapshot::from(app, true));
        self.data.memory = app.eq_memory.clone();
        let result = self.write();
        self.data.session = None;
        self.data.memory = vec![];
        result
    }
    fn write(&mut self) -> io::Result<()> {
        use std::hash::{DefaultHasher, Hasher};
        if !self.data.valid() {
            return Err(io::Error::other(tr(
                "内容を確認できないため保存を中止しました",
            )));
        }
        let bytes = serde_json::to_vec(&self.data)?;
        if bytes.len() as u64 > MAX {
            return Err(io::Error::other(tr("データ容量が上限を超えました")));
        }
        let mut hash = DefaultHasher::new();
        hash.write(&bytes);
        if hash.finish() == self.last {
            return Ok(());
        }
        let path = self.dir.join("native.v1.json");
        let tmp = self.dir.join(format!(
            "native.{}.{}.tmp",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let mut file = File::options().create_new(true).write(true).open(&tmp)?;
        let result = (|| {
            file.write_all(&bytes)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&tmp, path)
        })();
        if result.is_err() {
            let _ = fs::remove_file(&tmp);
        }
        result?;
        self.last = hash.finish();
        Ok(())
    }
}
pub fn demos(app: &mut Player) {
    for (i, start) in [0, 4, 2].into_iter().enumerate() {
        if app.panes[i].queue.is_empty() {
            let tracks = (start..start + 4)
                .map(|n| Track {
                    path: art::demo(n),
                    ..Default::default()
                })
                .collect();
            app.set_queue(i, tracks, 0, 0., true)
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_display_language_round_trips() {
        let mut data = Data::default();
        for id in 0..=5 {
            data.prefs.language = id;
            let json = serde_json::to_vec(&data).unwrap();
            let loaded: Data = serde_json::from_slice(&json).unwrap();
            assert!(loaded.valid());
            assert_eq!(loaded.prefs.language, id);
        }
        data.prefs.language = 6;
        assert!(!data.valid());
    }
    use super::*;
    #[test]
    fn old_profile_defaults_and_new_preferences_round_trip() {
        let mut d:Data=serde_json::from_value(serde_json::json!({"version":1,"prefs":{"mini_width":620},"items":[],"memory":[],"session":null})).unwrap();
        assert!(d.valid());
        assert_eq!(d.prefs.open_target, "first");
        assert_eq!(d.prefs.open_mode, "play");
        assert_eq!(d.prefs.mini_width, 620);
        d.prefs.open_mode = "next".into();
        d.prefs.clock.values[0][2] = 112;
        d.prefs.clock.indices[0] = 2;
        d.folders[1].push("夜".into());
        d.eq_presets.push(("雨".into(), [2.; 10]));
        let encoded = serde_json::to_vec(&d).unwrap();
        let mut restored: Data = serde_json::from_slice(&encoded).unwrap();
        assert!(restored.valid());
        assert_eq!(restored.prefs.clock.value(0), 112);
        assert_eq!(restored.prefs.open_mode, "next");
        assert_eq!(restored.folders[1], ["夜"]);
        assert_eq!(restored.eq_presets[0].1, [2.; 10]);
        restored.prefs.open_mode = "typo".into();
        assert!(!restored.valid())
    }
    #[test]
    fn web_tracks_do_not_store_browser_positions() {
        let mut p = Pane::default();
        p.queue
            .push(crate::player::page("https://nico.ms/sm1?t=30").unwrap());
        p.state.position = 150.;
        let mut l = Lane::from(&p, false);
        assert!(l.valid());
        assert_eq!(l.position, 0.);
        assert_eq!(l.tracks[0].start, 30.);
        l.tracks[0].path = "audio.wav".into();
        assert!(!l.valid());
    }
    #[test]
    fn protects_unknown_data() {
        let mut data = Data::default();
        assert!(data.valid());
        data.version = 2;
        assert!(!data.valid());
        data.version = 1;
        data.prefs.alarm_volume = 151;
        assert!(!data.valid());
    }

    #[test]
    fn alarm_preferences_retain_opt_in_and_custom_volume() {
        let mut data = Data::default();
        assert!(!data.prefs.alarm_boost_confirmed);
        data.prefs.alarm_boost_confirmed = true;
        data.prefs.alarm_fade = 600;
        data.prefs.clock.fade_seconds = [600, 600];
        for volume in [0, 20, 100, 101, 150] {
            data.prefs.alarm_volume = volume;
            let mut saved = serde_json::to_value(&data).unwrap();
            let loaded: Data = serde_json::from_value(saved.clone()).unwrap();
            assert!(loaded.valid());
            assert_eq!(loaded.prefs.alarm_volume, volume);
            assert!(loaded.prefs.alarm_boost_confirmed);
            saved["prefs"]
                .as_object_mut()
                .unwrap()
                .remove("alarm_boost_confirmed");
            let old: Data = serde_json::from_value(saved).unwrap();
            assert!(!old.prefs.alarm_boost_confirmed);
        }
    }
    #[test]
    fn session_retains_hidden_lanes_and_set_skips_master() {
        let mut p = Pane::default();
        p.queue.push(Track {
            path: "voice.wav".into(),
            alias: "first".into(),
            ..Default::default()
        });
        p.queue.push(Track {
            path: "voice.wav".into(),
            alias: "second".into(),
            start: 5.,
            fade_in: 300.,
            fade_out: 246.5,
            volume_pct: Some(126),
            ..Default::default()
        });
        p.index = 1;
        p.params.cut = Some(crate::mixer::Channel::Left);
        let lane = Lane::from(&p, true);
        let session = Snapshot {
            lanes: vec![lane.clone(), Lane::from(&Pane::default(), false), lane],
            count: 1,
            master: Some(0.3),
        };
        let data: Snapshot =
            serde_json::from_slice(&serde_json::to_vec(&session).unwrap()).unwrap();
        assert!(data.valid());
        assert_eq!(data.lanes[2].index, 1);
        assert_eq!(data.lanes[2].tracks[1].fade_in, 300.);
        assert_eq!(data.lanes[2].tracks[1].fade_out, 246.5);
        assert_eq!(data.lanes[2].tracks[1].volume(), 126);
        assert_eq!(data.lanes[2].tracks[0].volume(), 100);
        assert_eq!(data.lanes[2].cut, Some(crate::mixer::Channel::Left));
        assert_eq!(data.lanes[1].cut, None);
        assert!(data.lanes[1].tracks.is_empty());
        assert!(data.lanes[0].playing);
        let mut invalid = data;
        invalid.count = 4;
        assert!(!invalid.valid());
    }
}

#[cfg(test)]
mod width_tests {
    use super::*;
    #[test]
    fn same_width_needs_no_resize_event_for_restore() {
        let mut p = Preferences::default();
        assert_eq!(p.layout_width(2, 3, 1130., 1720.), 1130.);
        let saved = serde_json::to_vec(&p).unwrap();
        let restored: Preferences = serde_json::from_slice(&saved).unwrap();
        assert_eq!(restored.widths[2], 1130);
    }
    #[test]
    fn preserve_pane_across_constrained_sizes_until_manual_resize() {
        let mut p = Preferences {
            width_mode: 1,
            ..Default::default()
        };
        assert_eq!(p.layout_width(2, 1, 1130., 1600.), 680.);
        p.resized(1, 680);
        assert_eq!(p.layout_width(1, 3, 680., 1600.), 1600.);
        p.resized(3, 1600);
        assert_eq!(p.layout_width(3, 2, 1600., 1600.), 1130.);
        p.resized(2, 1000);
        let new_width = p.layout_width(2, 3, 1000., 1720.);
        assert!(
            (crate::view::pane_width(new_width as f32, 3) - crate::view::pane_width(1000., 2))
                .abs()
                < 1.
        );
    }
    #[test]
    fn remember_mode_keeps_three_independent_widths() {
        let mut p = Preferences {
            width_mode: 2,
            ..Default::default()
        };
        p.resized(2, 901);
        assert_eq!(p.layout_width(2, 1, 901., 1750.), 750.);
        p.resized(1, 800);
        assert_eq!(p.layout_width(1, 3, 800., 1750.), 1350.);
        assert_eq!(p.layout_width(3, 2, 1350., 1750.), 901.);
        assert_eq!(p.widths, [800, 901, 1350]);
    }
}
