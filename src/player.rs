//! State shared by the full and mini players. Queue edits live in queue.rs.
//! The audio callback never handles file paths, waveforms or selection.
use crate::i18n::t as tr;
use crate::{
    companion::Companion,
    decode::Waveform,
    mixer::{Mixer, Params, Status},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};

mod durations;
pub(crate) mod pages;
mod queue;
mod remote;
mod waves;

pub use pages::{canonical, page, Web};
use remote::Remote;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Track {
    pub path: PathBuf,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub web: Option<Box<Web>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stamp: Option<Stamp>,
    pub alias: String,
    pub start: f64,
    /// Positive = absolute end, zero = whole track, negative = offset from end.
    pub end: f64,
    pub fade_in: f64,
    pub fade_out: f64,
    /// None is unity for existing queues and unedited rows.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub volume_pct: Option<u8>,
}

/// A size and timestamp are evidence for a folder repair, not a content hash.
/// Use integer microseconds so JSON round trips don't change the comparison.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stamp {
    size: u64,
    modified_us: u64,
}
impl Stamp {
    pub fn import(size: Option<u64>, mtime_ms: Option<f64>) -> Option<Self> {
        let size = size.filter(|n| *n > 0)?;
        let ms = mtime_ms.filter(|n| n.is_finite() && *n >= 0.)?;
        Some(Self {
            size,
            modified_us: (ms * 1000.).round() as u64,
        })
    }
    pub fn read(path: &Path) -> Option<Self> {
        let m = path.metadata().ok()?;
        if !m.is_file() {
            return None;
        }
        Self::new(m.len(), m.modified().ok()?)
    }
    pub(crate) fn new(size: u64, modified: std::time::SystemTime) -> Option<Self> {
        let t = modified.duration_since(std::time::UNIX_EPOCH).ok()?;
        let ms = t.as_secs() as f64 * 1000. + f64::from(t.subsec_nanos()) / 1e6;
        Self::import(Some(size), Some(ms))
    }
}
impl From<PathBuf> for Track {
    fn from(path: PathBuf) -> Self {
        Self {
            path,
            ..Self::default()
        }
    }
}
impl Track {
    pub const MAX_VOLUME: u8 = 150;
    pub fn volume(&self) -> u8 {
        self.volume_pct.unwrap_or(100).min(Self::MAX_VOLUME)
    }
    pub fn is_web(&self) -> bool {
        self.web.is_some()
    }
    pub fn url(&self) -> Option<&str> {
        self.web.as_ref().map(|web| web.url.as_str())
    }
    pub fn source(&self) -> String {
        self.url()
            .map_or_else(|| self.path.to_string_lossy().into_owned(), str::to_owned)
    }
    fn valid(&self) -> bool {
        match self.url() {
            Some(url) => self.path.as_os_str().is_empty() && canonical(url),
            None => !self.path.as_os_str().is_empty(),
        }
    }
    pub fn title(&self) -> String {
        if !self.alias.trim().is_empty() {
            return self.alias.trim().to_owned();
        }
        if let Some(web) = &self.web {
            return if web.name.is_empty() {
                web.url.clone()
            } else {
                web.name.clone()
            };
        }
        self.path
            .file_name()
            .unwrap_or(self.path.as_os_str())
            .to_string_lossy()
            .into_owned()
    }
    pub fn bounds(&self, duration: f64) -> (f64, f64) {
        let end = if self.end > 0. {
            if duration > 0. {
                self.end.min(duration)
            } else {
                self.end
            }
        } else {
            (duration + self.end).max(0.)
        };
        (self.start.max(0.), end)
    }
    fn sanitize(&mut self) {
        self.alias = self.alias.trim().chars().take(200).collect();
        if let Some(web) = &mut self.web {
            self.stamp = None;
            web.name = web.name.trim().chars().take(200).collect();
            if !web.seconds.is_finite() || web.seconds < 0. {
                web.seconds = 0.;
            }
        }
        for item in [
            &mut self.start,
            &mut self.end,
            &mut self.fade_in,
            &mut self.fade_out,
        ] {
            if !item.is_finite() {
                *item = 0.;
            }
        }
        self.start = self.start.max(0.);
        self.fade_in = self.fade_in.clamp(0., crate::mixer::MAX_TRACK_FADE);
        self.fade_out = self.fade_out.clamp(0., crate::mixer::MAX_TRACK_FADE);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Equalizer {
    pub gains: [f32; 10],
    pub on: bool,
}
impl Equalizer {
    fn safe(mut self) -> Self {
        if self.gains.iter().any(|n| !n.is_finite()) {
            return Self::default();
        }
        self.gains = self.gains.map(|n| (2. * n.clamp(-6., 6.)).round() * 0.5);
        self
    }
}

// Clip aliases and regions share a file's EQ. A replacement at the same
// path (or an external drive reusing its letter) must match the stamp, too.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct FileKey {
    path: PathBuf,
    size: u64,
    modified: std::time::SystemTime,
}
impl FileKey {
    fn read(path: &Path) -> Option<Self> {
        let info = path.metadata().ok()?;
        if !info.is_file() || info.len() == 0 {
            return None;
        }
        Some(Self {
            path: path.to_owned(),
            size: info.len(),
            modified: info.modified().ok()?,
        })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EqMemory {
    key: FileKey,
    value: Equalizer,
}

impl Drop for Pane {
    fn drop(&mut self) {
        self.id.store(true, Ordering::Relaxed);
    }
}
/// The queue is an independent copy. Its source only supplies the default
/// name and folder when saving it again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Collection {
    pub id: u64,
    pub name: String,
    pub folder: String,
}
#[derive(Default)]
pub struct Pane {
    pub queue: Vec<Track>,
    pub collection: Option<Collection>,
    pub index: usize,
    pub scroll: usize,
    pub selected: Vec<usize>,
    rows: Vec<queue::Row>,
    anchor: Option<queue::Row>,
    durations: durations::Durations,
    pub params: Params,
    pub muted: bool,
    pub demo: bool,
    pub remaining: bool,
    pub repeat: u8,
    pub eq: [f32; 10],
    pub eq_on: bool,
    pub eq_open: bool,
    pub remember: bool,
    pub base: Equalizer,
    before_track: Equalizer,
    last_eq: Equalizer,
    remembered_key: Option<FileKey>,
    pub state: Status,
    pub wave: Waveform,
    pub analyzing: bool,
    id: Arc<AtomicBool>,
    pub remote: Remote,
    closing: Option<remote::Closing>,
}

fn clock(seconds: f64) -> String {
    let s = seconds.max(0.) as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

impl Pane {
    pub fn current(&self) -> Option<&Path> {
        self.track()
            .filter(|t| !t.is_web())
            .map(|t| t.path.as_path())
    }
    pub fn is_web(&self) -> bool {
        self.track().is_some_and(Track::is_web)
    }
    pub fn track(&self) -> Option<&Track> {
        self.queue.get(self.index)
    }
    pub fn selection(&self) -> Option<usize> {
        self.selected.first().copied()
    }
    pub fn duration(&self) -> f64 {
        if self.wave.seconds > 0. {
            self.wave.seconds
        } else {
            self.state.seconds
        }
    }
    pub fn time(&self) -> String {
        // Show a saved video's last known length while Companion is offline.
        // Keep cached metadata out of the actual transport/seek calculations.
        let total = self.row_duration(self.index);
        let elapsed = self.state.position;
        if total <= 0. {
            return if self.remaining || self.track().is_none() {
                "--:-- / --:--".into()
            } else {
                format!("{} / --:--", clock(elapsed))
            };
        }
        if self.remaining {
            format!(
                "-{} / {}",
                clock(total.floor() - elapsed.floor()),
                clock(total)
            )
        } else {
            format!("{} / {}", clock(elapsed), clock(total))
        }
    }
    pub fn fraction(&self) -> f32 {
        if self.duration() > 0. {
            (self.state.position / self.duration()).clamp(0., 1.) as f32
        } else {
            0.
        }
    }
    fn cancel_wave(&mut self) {
        self.id.store(true, Ordering::Relaxed);
        self.id = Arc::default();
        self.wave = Waveform::default();
        self.analyzing = false;
    }
    fn set_eq(&mut self, value: Equalizer) {
        let value = value.safe();
        self.eq = value.gains;
        self.eq_on = value.on;
        self.last_eq = value;
    }
    fn settings(&self) -> Params {
        let mut s = self.params;
        if self.muted {
            s.gain = 0.;
        }
        s.repeat = self.repeat == 1;
        s.eq = if self.eq_on { self.eq } else { [0.; 10] };
        if let Some(track) = self.track() {
            s.gain *= f32::from(track.volume()) / 100.;
            s.start = track.start;
            s.end = track.end;
            s.fade_in = track.fade_in;
            s.fade_out = track.fade_out;
        }
        s
    }
    fn next(&self) -> Option<usize> {
        if self.queue.is_empty() {
            return None;
        }
        if self.repeat == 1 {
            Some(self.index)
        } else if self.index + 1 < self.queue.len() {
            Some(self.index + 1)
        } else if self.repeat == 2 {
            Some(0)
        } else {
            None
        }
    }
}

pub struct Player {
    pub panes: [Pane; 3],
    pub active: usize,
    pub count: usize,
    pub master: f32,
    pub error: Option<String>,
    pub output: String,
    pub output_error: Option<String>,
    pub resume: [bool; 3],
    pub eq_memory: Vec<EqMemory>,
    pub companion: Companion,
    pub request_pairing: bool,
    pub web_window: bool,
    pub video_art: bool,
    pub url_start: bool,
    web_sleep_update: Option<Instant>,
    sleep_gain: f32,
    fault: bool,
    reconnect: Option<(Instant, bool)>,
    last_reconnect: Option<Instant>,
    pub output_notice: Option<&'static str>,
    mixer: Option<Mixer>,
    waves: waves::Analyzer,
    history: VecDeque<queue::Undo>,
}
impl Player {
    pub fn new() -> Self {
        let mut player = Self::with_mixer(Mixer::new());
        if player.mixer.is_none() {
            // Playback can retry even if the system had no endpoint on launch.
            player.fault = true;
            player.reconnect = Some((Instant::now() + Duration::from_millis(450), true));
        }
        player
    }
    pub(crate) fn with_mixer(output: Result<Mixer, String>) -> Self {
        let (mixer, error) = match output {
            Ok(m) => (Some(m), None),
            Err(e) => (None, Some(trf!("音声出力エラー　{e}", e = e))),
        };
        let mut app = Self {
            panes: std::array::from_fn(|_| Pane::default()),
            active: 0,
            count: 2,
            master: 0.8,
            error: None,
            output_error: error,
            output: String::new(),
            resume: [false; 3],
            eq_memory: Vec::new(),
            companion: Companion::offline(),
            request_pairing: false,
            web_window: true,
            video_art: true,
            url_start: false,
            web_sleep_update: None,
            sleep_gain: 1.,
            fault: false,
            reconnect: None,
            last_reconnect: None,
            output_notice: None,
            mixer,
            waves: waves::Analyzer::new(),
            history: VecDeque::new(),
        };
        for i in 0..3 {
            app.panes[i].params.gain = if i == 0 { 0.65 } else { 0.35 };
            app.apply(i)
        }
        app.set_master(app.master);
        app
    }

    // Keep the per-pane baseline distinct from both a transient snapshot and
    // a file-specific EQ. Restoring a snapshot must never write a file EQ.
    fn select_eq(&mut self, i: usize) {
        let p = &mut self.panes[i];
        p.before_track = p.base;
        let remembered = p
            .current()
            .filter(|path| self.eq_memory.iter().any(|e| e.key.path == *path))
            .and_then(FileKey::read)
            .and_then(|key| self.eq_memory.iter().find(|e| e.key == key));
        p.remembered_key = remembered.map(|e| e.key.clone());
        p.remember = remembered.is_some();
        p.set_eq(remembered.map_or(p.base, |e| e.value));
    }
    pub fn restore_eq(&mut self, i: usize, base: Equalizer, current: Equalizer, remember: bool) {
        let p = &mut self.panes[i];
        p.base = base.safe();
        p.before_track = p.base;
        p.remember = remember && p.remembered_key.is_some();
        p.set_eq(current);
        self.apply(i)
    }
    fn save_eq(&mut self, i: usize) {
        let p = &self.panes[i];
        if let Some(key) = p.remembered_key.as_ref() {
            if let Some(item) = self.eq_memory.iter_mut().find(|e| e.key == *key) {
                item.value = p.last_eq;
            } else {
                self.eq_memory.push(EqMemory {
                    key: key.clone(),
                    value: p.last_eq,
                })
            }
        }
    }
    pub fn toggle_remember(&mut self, i: usize) {
        let p = &mut self.panes[i];
        if p.is_web() {
            return;
        }
        if p.remember {
            if let Some(key) = p.remembered_key.take() {
                self.eq_memory.retain(|e| e.key != key);
            }
            p.remember = false;
            p.set_eq(p.base);
        } else {
            let Some(key) = p.current().and_then(FileKey::read) else {
                self.error = Some(tr("音源が見つからないため EQ を保存できません").into());
                return;
            };
            p.remembered_key = Some(key);
            p.remember = true;
            p.base = p.before_track;
            self.save_eq(i);
        }
        self.apply(i)
    }
    pub fn apply(&mut self, i: usize) {
        let p = &mut self.panes[i];
        p.params.pan = (p.params.pan.clamp(-1., 1.) * 5.).round() / 5.;
        p.params.gain = p.params.gain.clamp(0., 1.);
        if p.is_web() {
            self.web_mix(i);
            return;
        }
        let eq = Equalizer {
            on: p.eq_on,
            gains: p.eq,
        }
        .safe();
        if eq != p.last_eq {
            p.set_eq(eq);
            if p.remember {
                self.save_eq(i)
            } else {
                p.base = eq
            }
        } else {
            p.set_eq(eq);
        }
        if let Some(m) = &self.mixer {
            m.set(i, self.panes[i].settings());
        }
    }
    pub fn set_master(&mut self, x: f32) {
        self.master = x.clamp(0., 1.);
        if let Some(m) = &self.mixer {
            m.master(self.master)
        }
        for i in 0..3 {
            self.web_volume(i, false);
        }
    }
    pub fn set_sleep(&mut self, gain: f32) {
        self.sleep_gain = gain.clamp(0., 1.);
        if let Some(m) = &self.mixer {
            m.set_sleep(self.sleep_gain)
        }
        self.web_fade();
    }
    pub fn devices() -> Vec<String> {
        Mixer::devices()
    }
    pub fn output_failed(&self) -> bool {
        self.fault || self.mixer.as_ref().is_none_or(Mixer::output_failed)
    }
    pub fn recover_output(&mut self) {
        self.change_output(None)
    }
    pub fn set_output(&mut self, name: &str) {
        self.change_output(Some(name))
    }
    fn change_output(&mut self, name: Option<&str>) {
        self.reconnect = None;
        self.output_notice = None;
        self.pause_all();
        if let Some(name) = name {
            self.output = name.to_owned();
        }
        let result = if let Some(m) = &mut self.mixer {
            if name.is_none() && !self.fault {
                m.recover()
            } else {
                m.select_device(&self.output)
            }
        } else {
            Mixer::for_device(&self.output).map(|m| {
                m.master(self.master);
                m.set_sleep(self.sleep_gain);
                for (i, p) in self.panes.iter().enumerate() {
                    if let Some(path) = p.current() {
                        m.load_with(i, path.to_owned(), p.settings());
                        if p.wave.seconds > 0. {
                            m.set_duration(i, p.wave.seconds);
                        }
                        if p.state.position > 0. {
                            m.seek(i, p.state.position);
                        }
                    }
                }
                self.mixer = Some(m);
            })
        };
        match result {
            Ok(()) => {
                self.fault = false;
                self.output_error = None;
                if let Some(m) = &self.mixer {
                    m.master(self.master);
                    m.set_sleep(self.sleep_gain);
                    for (i, p) in self.panes.iter_mut().enumerate() {
                        if p.is_web() {
                            continue;
                        }
                        if p.wave.seconds > 0. {
                            m.set_duration(i, p.wave.seconds);
                        }
                        p.state = m.status(i);
                    }
                }
            }
            Err(e) => {
                // An unavailable saved output must not fall back to an open
                // default device. Keep it paused until explicit confirmation.
                self.fault = true;
                self.output_error = Some(trf!("音声出力エラー　{e}", e = e));
            }
        }
    }

    // Give Windows a moment to finish changing endpoints. Only re-open the
    // selected route and never start playback implicitly. Bound retries even
    // if a driver accepts every new stream and then immediately fails it.
    fn poll_output(&mut self, now: Instant) -> bool {
        // A headset may return well after the two initial attempts. Consume
        // notifications even while healthy, so stale events cannot drive retries.
        #[cfg(windows)]
        if self.mixer.as_ref().is_some_and(Mixer::take_available)
            && self.fault
            && self.reconnect.is_none()
            && self
                .last_reconnect
                .is_none_or(|t| now.saturating_duration_since(t) >= Duration::from_secs(1))
        {
            self.reconnect = Some((now + Duration::from_millis(450), false));
        }
        if !self.fault && self.mixer.as_ref().is_some_and(Mixer::output_failed) {
            self.fault = true;
            self.pause_all();
            if self
                .last_reconnect
                .is_some_and(|last| now.saturating_duration_since(last) < Duration::from_secs(3))
            {
                self.output_error =
                    Some(tr("出力先に接続できません。クリックして出力先を確認").into());
            } else {
                self.reconnect = Some((now + Duration::from_millis(450), true));
            }
            return true;
        }
        let Some((due, retry)) = self.reconnect else {
            return false;
        };
        if now < due {
            return false;
        }
        self.last_reconnect = Some(now);
        self.recover_output();
        if !self.output_failed() {
            self.output_notice = Some(tr(
                "出力先に再接続しました。出力先を確認してから再生を押してください",
            ));
        } else if retry {
            self.reconnect = Some((now + Duration::from_secs(2), false));
        }
        true
    }

    fn start_wave(&mut self, i: usize) {
        if i >= self.count {
            return;
        }
        let p = &mut self.panes[i];
        if let Some(path) = p.current() {
            self.waves.request(i, path.to_owned(), p.id.clone());
            p.analyzing = true;
        }
    }
    pub fn set_count(&mut self, n: usize) {
        let n = n.clamp(1, 3);
        let old = self.count;
        for i in n..old {
            self.play(i, false);
            self.resume[i] = false;
            self.panes[i].cancel_wave();
        }
        self.count = n;
        if self.active >= n {
            self.active = 0;
        }
        for i in old..n {
            self.start_wave(i)
        }
    }
    pub fn select(&mut self, i: usize, k: usize, play: bool) {
        let released = self.release_web(i);
        self.resume[i] = false;
        let p = &mut self.panes[i];
        p.cancel_wave();
        if p.index != k {
            p.durations.cursor = p.durations.cursor.min(p.index);
        }
        p.index = k.min(p.queue.len().saturating_sub(1));
        if !(p.scroll..p.scroll.saturating_add(2)).contains(&p.index) {
            p.scroll = p.index;
        }
        p.state = Status::default();
        if let Some(track) = p.track().filter(|track| !track.is_web()) {
            p.state.position = track.start;
        }
        self.select_eq(i);
        let p = &mut self.panes[i];
        if let Some(m) = &self.mixer {
            if let Some(path) = p.current() {
                m.load_with(i, path.to_owned(), p.settings());
                p.state = m.status(i);
            } else {
                m.clear(i)
            }
        }
        self.start_wave(i);
        if play && released {
            self.play(i, true);
        }
    }
    pub fn activate(&mut self, i: usize, k: usize) {
        if k >= self.panes[i].queue.len() {
            return;
        }
        if self.panes[i].index == k && self.panes[i].state.error.is_none() {
            self.toggle(i)
        } else {
            self.select(i, k, true)
        }
    }
    pub fn step(&mut self, i: usize, offset: isize) {
        let p = &self.panes[i];
        if !p.queue.is_empty() {
            let k = (p.index as isize + offset).rem_euclid(p.queue.len() as isize) as usize;
            if k == p.index && !p.is_web() {
                self.seek(i, 0.);
                self.play(i, true);
            } else {
                self.select(i, k, true)
            }
        }
    }
    pub fn cycle_repeat(&mut self, i: usize) {
        let p = &mut self.panes[i];
        p.repeat = (p.repeat + 1) % 3;
        self.apply(i)
    }
    pub fn play(&mut self, i: usize, on: bool) {
        // A later, explicit play is also a retry after plugging a device back in.
        if on
            && self.fault
            && self.reconnect.is_none()
            && i < self.count
            && !self.panes[i].is_web()
            && self.panes[i].track().is_some()
        {
            self.recover_output();
        }
        let p = &mut self.panes[i];
        if on && (i >= self.count || p.track().is_none()) {
            return;
        }
        if let Some(closing) = &mut p.closing {
            closing.deferred = on;
            self.resume[i] &= !on;
            return;
        }
        if p.is_web() {
            if on {
                self.resume[i] = false;
                self.web_play(i)
            } else {
                self.web_pause(i)
            }
            return;
        }
        if on {
            if self.fault
                || p.state.error.is_some()
                || self.mixer.as_ref().is_some_and(Mixer::output_failed)
            {
                return;
            }
            self.resume[i] = false;
        }
        if let Some(m) = &self.mixer {
            m.play(i, on);
            p.state = m.status(i)
        } else {
            p.state.playing = false;
        }
    }
    pub fn seek(&mut self, i: usize, t: f64) {
        let p = &mut self.panes[i];
        let Some(track) = p.track() else { return };
        if !t.is_finite() {
            return;
        }
        let duration = p.duration();
        let (start, end) = track.bounds(duration);
        let pos = if duration > 0. || track.end > 0. {
            if end <= start {
                return;
            }
            t.clamp(start, end)
        } else {
            t.max(start)
        };
        if track.is_web() {
            if duration > 0. {
                self.web_seek(i, pos);
            }
            return;
        }
        if let Some(m) = &self.mixer {
            m.seek(i, pos);
            p.state = m.status(i)
        } else {
            p.state.position = pos;
        }
    }
    pub fn any_playing(&self) -> bool {
        self.panes[..self.count].iter().any(Pane::running)
    }
    pub fn pause_all(&mut self) {
        if self.any_playing() {
            self.resume = std::array::from_fn(|i| i < self.count && self.panes[i].running());
        }
        // Include pending opens and hidden panes. Refreshing state consumes a
        // queued ended notification so it cannot restart the next track.
        for i in 0..3 {
            self.play(i, false)
        }
    }
    pub fn toggle_all(&mut self) {
        if self.any_playing() {
            self.pause_all();
            return;
        }
        let resume = std::mem::take(&mut self.resume);
        let all = !resume[..self.count].contains(&true);
        for (i, target) in resume.into_iter().take(self.count).enumerate() {
            if all || target {
                self.play(i, true)
            }
        }
    }
    pub fn toggle(&mut self, i: usize) {
        self.play(i, !self.panes[i].running())
    }
    pub fn tick(&mut self) -> bool {
        let mut changed = self.poll_web();
        while let Some((i, id, data, stamp)) = self.waves.next() {
            let p = &mut self.panes[i];
            if Arc::ptr_eq(&p.id, &id) {
                if let Some(t) = p.queue.get_mut(p.index) {
                    if !t.is_web() && !p.demo && t.stamp.is_none() {
                        t.stamp = stamp;
                    }
                }
                // Without an output device the analyzer is the only reader
                // of the selected file, so it also supplies the row error.
                let data = data.unwrap_or_else(|message| {
                    if self.mixer.is_none() {
                        p.state.error = Some(message);
                    }
                    Waveform::default()
                });
                if let Some(m) = &self.mixer {
                    if data.seconds > 0. {
                        m.set_duration(i, data.seconds)
                    }
                } else if let Some(track) = p.track() {
                    let (start, end) = track.bounds(data.seconds);
                    if end > 0. && p.state.position >= end {
                        p.state.position = start;
                    }
                }
                p.wave = data;
                p.analyzing = false;
                changed = true;
            }
        }
        changed |= self.poll_output(Instant::now());
        for i in 0..self.count {
            changed |= self.panes[i].poll_durations();
            if self.panes[i].is_web() {
                continue;
            }
            let Some(m) = &self.mixer else { continue };
            let p = &mut self.panes[i];
            let s = m.status(i);
            changed |= s.playing
                || s.playing != p.state.playing
                || s.position != p.state.position
                || s.error != p.state.error
                || s.seconds != p.state.seconds
                || s.rate != p.state.rate
                || s.channels != p.state.channels;
            let finished =
                s.ended && !p.state.ended && p.state.playing && s.error.is_none() && !self.fault;
            p.state = s;
            if finished {
                if let Some(k) = p.next() {
                    if p.index == k {
                        self.play(i, true)
                    } else {
                        self.select(i, k, true)
                    }
                }
                changed = true;
            }
        }
        changed
    }
}
#[cfg(test)]
mod tests;
