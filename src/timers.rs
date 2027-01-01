//! Only settings persist. Deadlines use wall time so we can check sleep first,
//! then ring once when the computer resumes. Audio progress uses a monotonic clock.
use crate::i18n::t as tr;
#[cfg(windows)]
mod awake;
pub mod choices;
pub mod fade;
use crate::{
    art,
    mixer::{Mixer, Params},
    player::Player,
    store::Preferences,
};
pub use choices::Choices;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const SNOOZE: f64 = 300.;
const ALARM_LIMIT: f64 = 600.;
const PREVIEW_LIMIT: f64 = 8.;
const STALL_LIMIT: f64 = 5.;
pub const MAX_VOLUME: u8 = 150;

fn alarm_limit(fade: f64) -> f64 {
    // Leave time at the requested level even with a ten-minute fade.
    ALARM_LIMIT.max(fade + 60.)
}

/// Preview and scheduled alarms share the same loudness permission, even
/// after restoring preferences from a profile created by an older version.
pub fn needs_confirmation(volume: u8, prefs: &Preferences) -> bool {
    volume > 100 && !prefs.alarm_boost_confirmed
}

pub fn now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64()
}

fn local(unix: i64) -> Option<libc::tm> {
    let t = unix as libc::time_t;
    // SAFETY: localtime_* writes a caller-owned tm, inspected only on success.
    unsafe {
        let mut out = std::mem::MaybeUninit::<libc::tm>::uninit();
        #[cfg(windows)]
        if libc::localtime_s(out.as_mut_ptr(), &t) != 0 {
            return None;
        }
        #[cfg(not(windows))]
        if libc::localtime_r(&t, out.as_mut_ptr()).is_null() {
            return None;
        }
        Some(out.assume_init())
    }
}

fn clock(unix: i64) -> Option<(i32, i32)> {
    local(unix).map(|tm| (tm.tm_hour, tm.tm_min))
}

/// An alarm can roll past local midnight even in relative-time mode.
pub fn scheduled(t: f64, end: f64) -> String {
    let day = |t: f64| local(t as i64).map(|tm| (tm.tm_year, tm.tm_yday));
    let prefix = if day(t) == day(end) {
        tr("今日")
    } else {
        tr("明日")
    };
    format!("{prefix} {}", display(end))
}

pub fn target(input: &str, alarm: bool, t: f64) -> Option<f64> {
    let s = input.trim().replace('：', ":");
    if !t.is_finite() || !s.bytes().all(|c| c.is_ascii_digit() || c == b':') {
        return None;
    }
    if let Some((h, m)) = s.split_once(':') {
        if !alarm || h.len() > 2 || m.len() != 2 {
            return None;
        }
        let hour = h.parse::<u32>().ok()?;
        let min = m.parse::<u32>().ok()?;
        if hour > 23 || min > 59 {
            return None;
        }
        let start = t as i64 / 60 * 60;
        return next_clock(start, (hour * 60 + min) as i32, |unix| {
            clock(unix).map(|(h, m)| h * 60 + m)
        })
        .map(|v| v as f64);
    }
    let minutes = s.parse::<u32>().ok()?;
    (1..=720)
        .contains(&minutes)
        .then_some(t + 60. * minutes as f64)
}

// Correct the wall-clock offset when a DST transition falls before the
// requested minute. For a missing spring-forward time, advance by the gap,
// as Date.setHours does. The setup panel calls this on every redraw.
fn next_clock(start: i64, goal: i32, minute: impl Fn(i64) -> Option<i32>) -> Option<i64> {
    let delta = (goal - minute(start)? - 1).rem_euclid(1440) + 1;
    let expected = start.checked_add(60 * i64::from(delta))?;
    let shift = (minute(expected)? - goal + 720).rem_euclid(1440) - 720;
    if shift == 0 {
        return Some(expected);
    }
    let adjusted = expected.checked_sub(60 * i64::from(shift))?;
    if adjusted > start && minute(adjusted) == Some(goal) {
        Some(adjusted)
    } else {
        Some(expected)
    }
}

pub fn display(t: f64) -> String {
    clock(t as i64)
        .map(|(h, m)| format!("{h:02}:{m:02}"))
        .unwrap_or_default()
}

// 'playing' can be true before a decoder returns a single sample. A moving
// playhead, including a loop wrap, counts as progress even for a silent file.
#[derive(Default)]
struct Progress {
    position: f64,
    last_move: f64,
    started: Option<f64>,
}

impl Progress {
    fn observe(&mut self, elapsed: f64, position: f64) -> bool {
        if position.is_finite() && position != self.position {
            self.position = position;
            self.last_move = elapsed;
            self.started.get_or_insert(elapsed);
        }
        elapsed - self.last_move < STALL_LIMIT
    }
}

struct Envelope {
    from: f32,
    level: f32,
    fade: f64,
    start: f64,
}

impl Envelope {
    fn new(volume: u8, fade: f64) -> Self {
        Self {
            from: 0.,
            level: volume.min(MAX_VOLUME) as f32 / 100.,
            fade,
            start: 0.,
        }
    }

    fn gain(&self, elapsed: f64) -> f32 {
        if self.fade <= 0. {
            return self.level;
        }
        let fraction = ((elapsed - self.start) / self.fade).clamp(0., 1.) as f32;
        self.from + (self.level - self.from) * fraction
    }

    fn retarget(&mut self, elapsed: f64, volume: u8) {
        if volume == 0 {
            *self = Self::new(0, 0.);
            return;
        }
        let next = Self::new(volume, 0.1);
        if next.level == self.level {
            return;
        }
        let from = self.gain(elapsed);
        *self = Self {
            from,
            start: elapsed,
            ..next
        };
    }
}

struct Ring {
    mixer: Mixer,
    output: String,
    since: Instant,
    wall_start: f64,
    preview: bool,
    builtin: bool,
    name: Option<String>,
    progress: Progress,
    envelope: Envelope,
}

impl Ring {
    fn start(t: f64, app: &Player, p: &Preferences, preview: bool) -> Result<Self, String> {
        if needs_confirmation(p.alarm_volume, p) || p.alarm_volume > MAX_VOLUME {
            return Err(tr("目覚ましの音量を確認してください").into());
        }
        if app.output_failed() {
            return Err(tr("出力先を確認してください").into());
        }
        let mixer = Mixer::for_device(&app.output)?;
        if app.output_failed() || mixer.output_failed() {
            return Err(tr("出力先を確認してください").into());
        }
        let r = Self {
            mixer,
            output: app.output.clone(),
            since: Instant::now(),
            wall_start: t,
            preview,
            builtin: p.alarm_file.is_none(),
            name: p
                .alarm_file
                .as_ref()
                .and_then(|path| path.file_name())
                .map(|s| s.to_string_lossy().into_owned()),
            progress: Progress::default(),
            envelope: Envelope::new(
                p.alarm_volume,
                if preview {
                    0.5
                } else {
                    p.alarm_fade.min(u32::from(fade::MAX_SECONDS)) as f64
                },
            ),
        };
        // Let the decoder open the file. Even a metadata check can hang on a
        // disconnected drive, so the UI must not do a synchronous is_file().
        r.load(p.alarm_file.clone());
        Ok(r)
    }

    // Set the voice gain atomically with each source. Even the first sample
    // after a stalled file falls back must start at the new fade's level.
    fn params(&self, elapsed: f64) -> Params {
        Params {
            gain: self.envelope.gain(elapsed),
            repeat: true,
            ..Params::default()
        }
    }

    fn load(&self, file: Option<std::path::PathBuf>) {
        let voice = usize::from(self.builtin);
        self.mixer.load_with(
            voice,
            file.unwrap_or_else(|| art::directory().join("alarm.wav")),
            self.params(0.),
        );
        self.mixer.play(voice, true);
    }

    fn elapsed(&self) -> f64 {
        self.since.elapsed().as_secs_f64()
    }

    fn status(&self) -> &str {
        if self.builtin && self.name.is_some() {
            tr("音源を再生できないため、内蔵音を鳴らしています。")
        } else if self.progress.started.is_none() {
            tr("読み込み中")
        } else {
            self.name.as_deref().unwrap_or(tr("内蔵アラーム音"))
        }
    }

    fn expired(&self, t: f64) -> bool {
        let limit = if self.preview {
            PREVIEW_LIMIT
        } else {
            alarm_limit(self.envelope.fade)
        };
        t - self.wall_start >= limit || self.elapsed() >= limit
    }

    fn update(&mut self, app: &Player) -> Result<(), String> {
        let s = self.mixer.status(usize::from(self.builtin));
        if self.output != app.output || app.output_failed() || self.mixer.output_failed() {
            return Err(tr("出力機器を確認してください").into());
        }
        let elapsed = self.elapsed();
        if s.error.is_some() || !s.playing || !self.progress.observe(elapsed, s.position) {
            if self.builtin {
                return Err(tr("内蔵の目覚まし音を再生できません").into());
            }
            // Invalidate pending work and give the fallback its own decoder,
            // even if the old one is stuck inside read(). Keep the same device
            // and the original auto-stop deadline. Only the fade starts over.
            self.mixer.clear(0);
            self.builtin = true;
            self.progress = Progress {
                last_move: elapsed,
                ..Progress::default()
            };
            if self.preview {
                self.envelope.from = 0.;
                self.envelope.start = 0.;
                self.envelope.fade = 0.5;
            }
            self.load(None);
        } else if let Some(start) = self.progress.started {
            self.mixer
                .set(usize::from(self.builtin), self.params(elapsed - start));
        }
        Ok(())
    }
}

#[derive(Default)]
pub struct Timers {
    pub sleep: Option<f64>,
    sleep_start: Option<f64>,
    pub alarm: Option<f64>,
    pub alarm_setting: Option<(usize, u16)>,
    pub snoozing: bool,
    #[cfg(windows)]
    awake: Option<awake::Awake>,
    // This timestamp survives snoozes and audio-only edits. It is not a
    // recurring deadline and is never saved when the app exits.
    armed_at: Option<f64>,
    last_alarm_minutes: Option<u64>,
    displayed_minutes: Option<u64>,
    silent_end: Option<f64>,
    pub sleep_label: String,
    pub alarm_label: String,
    pub ring_time: String,
    pub ringing: bool,
    pub error: Option<String>,
    ring: Option<Ring>,
    minute: i64,
}

impl Timers {
    #[cfg(windows)]
    pub fn keeping_awake(&self) -> bool {
        self.awake.is_some()
    }
    #[cfg(windows)]
    pub fn set_keep_awake(&mut self, on: bool) -> bool {
        if !on {
            self.awake = None;
        } else if self.awake.is_none() {
            self.awake = awake::Awake::request();
        }
        self.keeping_awake() == on
    }

    pub fn schedule_alarm(&mut self, t: f64, end: f64, setting: (usize, u16)) {
        if self.alarm != Some(end) || self.alarm_setting != Some(setting) || self.armed_at.is_none()
        {
            self.armed_at = Some(t);
            self.snoozing = false;
        }
        self.alarm = Some(end);
        self.alarm_setting = Some(setting);
        self.alarm_label = display(end);
    }

    fn minutes_since_arming(&self, t: f64) -> Option<u64> {
        self.armed_at
            .map(|start| ((t - start).max(0.) / 60.) as u64)
    }

    pub fn alarm_elapsed(&self, t: f64) -> Option<String> {
        let minutes = self.minutes_since_arming(t).or(self.last_alarm_minutes)?;
        Some(trf!("{} 時間 {} 分", minutes / 60, minutes % 60))
    }

    pub fn stop(&mut self) {
        self.stop_at(now());
    }

    fn stop_at(&mut self, t: f64) {
        #[cfg(windows)]
        self.set_keep_awake(false);
        if self.ringing || self.snoozing {
            self.last_alarm_minutes = self.minutes_since_arming(t);
        }
        self.snoozing = false;
        self.armed_at = None;
        self.silent_end = None;
        self.ring = None;
        self.ringing = false;
        self.error = None;
        self.alarm = None;
        self.alarm_setting = None;
        self.alarm_label.clear();
        self.ring_time.clear();
    }

    pub fn snooze(&mut self) {
        self.snooze_at(now())
    }

    fn snooze_at(&mut self, t: f64) {
        if self.ringing {
            self.last_alarm_minutes = self.minutes_since_arming(t);
            self.silent_end = None;
            self.ring = None;
            self.ringing = false;
            self.snoozing = true;
            self.ring_time.clear();
            let next = t + SNOOZE;
            self.alarm = Some(next);
            self.alarm_label = display(next);
        }
    }

    pub fn sound_status(&self) -> Option<&str> {
        if self.silent_end.is_some() {
            Some(tr("音量 0% のため、音は鳴りません。"))
        } else {
            self.ring.as_ref().map(Ring::status)
        }
    }

    pub fn schedule_sleep(&mut self, start: f64, end: f64) {
        self.sleep_start = Some(start);
        self.sleep = Some(end);
        self.sleep_label = crate::view::time((end - start).ceil());
    }

    pub fn remaining_fraction(&self, t: f64) -> f32 {
        match (self.sleep_start, self.sleep) {
            (Some(start), Some(end)) if end > start => {
                ((end - t) / (end - start)).clamp(0., 1.) as f32
            }
            _ => 0.,
        }
    }

    pub fn previewing(&self) -> bool {
        self.ring.is_some() && !self.ringing
    }
    pub fn stop_preview(&mut self) {
        if self.previewing() {
            self.ring = None
        }
    }
    fn end_sound(&mut self, t: f64) {
        if self.ringing {
            self.stop_at(t)
        } else {
            self.stop_preview()
        }
    }
    pub fn preview(&mut self, app: &Player, p: &Preferences) {
        if !self.ringing {
            self.stop_preview();
            self.error = None;
            match Ring::start(now(), app, p, true) {
                Ok(r) => self.ring = Some(r),
                Err(e) => self.error = Some(e),
            }
        }
    }
    pub fn preview_volume(&mut self, volume: u8) {
        if let Some(r) = self.ring.as_mut().filter(|r| r.preview) {
            let elapsed = r.progress.started.map_or(0., |start| r.elapsed() - start);
            r.envelope.retarget(elapsed, volume)
        }
    }

    // Cancellation and extension must both honor an already expired sleep.
    fn finish_sleep(&mut self, t: f64, app: &mut Player) {
        let Some(end) = self.sleep.take() else { return };
        self.sleep_start = None;
        self.sleep_label.clear();
        if t >= end {
            app.set_sleep(0.);
            // This also cancels pending opens and consumes queued EOF events
            // in hidden panes before restoring gain for the next manual play.
            app.pause_all();
        }
        app.set_sleep(1.);
    }

    pub fn cancel_sleep(&mut self, app: &mut Player) {
        self.finish_sleep(now(), app)
    }

    pub fn extend_sleep(&mut self, app: &mut Player) {
        let t = now();
        if let Some(end) = self.sleep {
            if t >= end {
                return self.finish_sleep(t, app);
            }
            self.sleep = Some(end + 600.);
            self.sleep_label = crate::view::time((end + 600. - t).ceil());
            app.set_sleep(1.);
        }
    }

    fn update_sleep(&mut self, t: f64, app: &mut Player, fade: u32) -> bool {
        let Some(end) = self.sleep else { return false };
        if t >= end {
            self.finish_sleep(t, app);
            return true;
        }
        let left = end - t;
        app.set_sleep(sleep_gain(left, fade));
        let label = crate::view::time(left.ceil());
        if label == self.sleep_label {
            return false;
        }
        self.sleep_label = label;
        true
    }

    pub fn tick(&mut self, t: f64, app: &mut Player, p: &Preferences) -> bool {
        let mut changed = self.update_sleep(t, app, p.sleep_fade);
        // Refresh the prospective time in an open setup panel, even when all
        // players are paused and neither timer is running.
        let minute = t as i64 / 60;
        changed |= self.minute != minute;
        self.minute = minute;
        let elapsed = self.minutes_since_arming(t);
        changed |= self.displayed_minutes != elapsed;
        self.displayed_minutes = elapsed;
        if let Some(end) = self.alarm {
            if t >= end {
                self.alarm = None; // Consume the deadline exactly once.
                self.stop_preview();
                self.error = None;
                // A visual-only alarm must not open the file or require an
                // output device. A muted preview may still be turned up.
                let start = if p.alarm_volume == 0 {
                    self.silent_end = Some(t + ALARM_LIMIT);
                    Ok(None)
                } else {
                    Ring::start(t, app, p, false).map(Some)
                };
                match start {
                    Ok(r) => {
                        self.ring = r;
                        self.ringing = true;
                        self.snoozing = false;
                        self.ring_time = display(end);
                        self.alarm_label = tr("鳴動中").into();
                    }
                    Err(e) => {
                        self.stop_at(t);
                        self.error = Some(e);
                    }
                }
                changed = true;
            } else {
                let label = display(end);
                if self.alarm_label != label {
                    self.alarm_label = label;
                    changed = true
                }
            }
        }
        if self.silent_end.is_some_and(|end| t >= end) {
            self.stop_at(t);
            return true;
        }
        if let Some(r) = &mut self.ring {
            if r.expired(t) {
                self.end_sound(t);
                return true;
            }
            let previous = (r.builtin, r.progress.started);
            if let Err(e) = r.update(app) {
                self.end_sound(t);
                self.error = Some(e);
                return true;
            }
            changed |= previous != (r.builtin, r.progress.started);
        }
        changed
    }
}

pub(crate) fn sleep_gain(left: f64, fade: u32) -> f32 {
    if fade == 0 {
        1.
    } else {
        (left / fade.min(u32::from(fade::MAX_SECONDS)) as f64).clamp(0., 1.) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_alarm_follows_clock_changes_including_the_missing_hour() {
        let forward = |s: i64| Some((s / 60) as i32 + if s >= 7200 { 60 } else { 0 });
        let backward = |s: i64| Some((s / 60) as i32 - if s >= 7200 { 60 } else { 0 });
        assert_eq!(next_clock(0, 420, forward), Some(6 * 3600));
        assert_eq!(next_clock(0, 420, backward), Some(8 * 3600));
        assert_eq!(next_clock(0, 150, forward), Some(150 * 60));
        assert_eq!(next_clock(0, 90, backward), Some(90 * 60));
    }

    #[test]
    fn bounds_and_clock_rollover() {
        let t = 1_700_000_000.;
        assert_eq!(target("720", false, t), Some(t + 43200.));
        for s in ["0", "721", "24:00", "00:60", "-1", "+1", "07:00:00"] {
            assert_eq!(target(s, true, t), None)
        }
        assert_eq!(target("07:00", false, t), None);
        let next = target(&display(t), true, t).unwrap();
        assert!(next > t + 22. * 3600. && next < t + 26. * 3600.);
    }

    #[test]
    fn watchdog_catches_stalled_loading_and_later_stalls() {
        let mut w = Progress::default();
        assert!(w.observe(4.99, 0.));
        assert!(w.started.is_none());
        assert!(!w.observe(5., 0.));
        let mut w = Progress::default();
        assert!(w.observe(1., 2.));
        assert!(w.observe(5.9, 0.2)); // wrap
        assert_eq!(w.started, Some(1.));
        assert!(w.observe(10.89, 0.2));
        assert!(!w.observe(10.91, 0.2));
    }

    #[test]
    fn separate_fades_and_safe_preview_levels() {
        assert_eq!(sleep_gain(15., 30), 0.5);
        assert_eq!(sleep_gain(615., 30), 1.);
        assert_eq!(sleep_gain(0.1, 0), 1.);
        let mut e = Envelope::new(20, 0.5);
        assert_eq!(e.gain(0.), 0.);
        assert_eq!(e.gain(0.25), 0.1);
        assert_eq!(e.gain(0.5), 0.2);
        e.retarget(1., 50);
        assert_eq!(e.gain(1.), 0.2);
        assert!((e.gain(1.05) - 0.35).abs() < 1e-6);
        assert_eq!(e.gain(1.1), 0.5);
        assert_eq!(Envelope::new(20, 0.).gain(0.), 0.2);
        e.retarget(1.2, 150);
        assert_eq!(e.gain(1.4), 1.5);
        e.retarget(1.4, 0);
        assert_eq!(e.gain(1.4), 0.);
    }

    #[test]
    fn amplification_requires_explicit_consent_and_caps_at_150() {
        let mut p = Preferences::default();
        assert!(!needs_confirmation(100, &p));
        assert!(needs_confirmation(101, &p));
        assert!(needs_confirmation(150, &p));
        p.alarm_boost_confirmed = true;
        assert!(!needs_confirmation(150, &p));
        assert_eq!(Envelope::new(255, 0.).gain(1.), 1.5);
    }

    #[test]
    fn ten_minute_fades_keep_their_full_range() {
        let e = Envelope::new(150, 600.);
        assert_eq!(e.gain(0.), 0.);
        assert_eq!(e.gain(300.), 0.75);
        assert_eq!(e.gain(600.), 1.5);
        assert_eq!(sleep_gain(300., 600), 0.5);
        assert_eq!(sleep_gain(300., 601), 0.5);
        assert_eq!(alarm_limit(0.), 600.);
        assert_eq!(alarm_limit(540.), 600.);
        assert_eq!(alarm_limit(541.), 601.);
        assert_eq!(alarm_limit(600.), 660.);
    }

    #[test]
    fn snooze_is_from_click_and_only_while_ringing() {
        let mut tm = Timers {
            ringing: true,
            sleep: Some(1800.),
            alarm_setting: Some((choices::DELAY, 30)),
            ..Timers::default()
        };
        tm.snooze_at(1000.);
        assert_eq!(tm.alarm, Some(1300.));
        assert_eq!(tm.alarm_setting, Some((choices::DELAY, 30)));
        assert!(!tm.ringing);
        tm.snooze_at(1010.);
        assert_eq!(tm.alarm, Some(1300.));
        tm.stop();
        assert_eq!(tm.alarm, None);
        assert_eq!(tm.sleep, Some(1800.));
    }

    #[test]
    fn silent_alarm_snoozes_and_auto_stops_without_an_audio_device() {
        let mut app = Player::with_mixer(Err("offline".into()));
        let prefs = Preferences {
            alarm_volume: 0,
            ..Preferences::default()
        };
        let mut tm = Timers::default();
        tm.schedule_alarm(100., 160., (choices::DELAY, 1));
        assert!(tm.tick(160., &mut app, &prefs));
        assert!(tm.ringing && tm.ring.is_none() && tm.error.is_none());
        tm.snooze_at(170.);
        assert!(!tm.ringing && tm.snoozing);
        assert!(tm.tick(470., &mut app, &prefs));
        assert!(tm.ringing && !tm.snoozing);
        tm.tick(760., &mut app, &prefs);
        assert!(tm.ringing);
        assert!(tm.tick(1070., &mut app, &prefs));
        assert!(!tm.ringing && tm.error.is_none());
        assert_eq!(tm.alarm_elapsed(1500.).as_deref(), Some("0 時間 16 分"));
    }

    #[test]
    fn preview_and_alarm_refuse_unconfirmed_boost_before_opening_audio() {
        let mut app = Player::with_mixer(Err("offline".into()));
        let prefs = Preferences {
            alarm_volume: 101,
            ..Preferences::default()
        };
        let mut tm = Timers::default();
        tm.preview(&app, &prefs);
        assert!(!tm.previewing());
        assert!(tm.error.take().unwrap().contains("音量"));
        tm.schedule_alarm(100., 160., (choices::DELAY, 1));
        tm.tick(160., &mut app, &prefs);
        assert!(!tm.ringing);
        assert!(tm.error.take().unwrap().contains("音量"));
    }

    #[test]
    fn elapsed_counts_snoozes_and_freezes_at_manual_or_automatic_stop() {
        let mut tm = Timers::default();
        let setting = (choices::DELAY, 450);
        tm.schedule_alarm(100., 27_100., setting);
        assert_eq!(tm.alarm_elapsed(99.).as_deref(), Some("0 時間 0 分"));
        // Updating only the source or loudness keeps the original start.
        tm.schedule_alarm(3_700., 27_100., setting);
        tm.alarm = None;
        tm.ringing = true;
        assert_eq!(tm.alarm_elapsed(27_100.).as_deref(), Some("7 時間 30 分"));
        tm.snooze_at(27_100.);
        assert_eq!(tm.alarm_elapsed(27_250.).as_deref(), Some("7 時間 32 分"));
        tm.alarm = None;
        tm.ringing = true;
        tm.snooze_at(27_400.);
        tm.alarm = None;
        tm.ringing = true;
        tm.stop_at(27_705.);
        assert_eq!(tm.alarm_elapsed(60_000.).as_deref(), Some("7 時間 40 分"));
        tm.schedule_alarm(60_000., 60_060., (choices::DELAY, 1));
        assert_eq!(tm.minutes_since_arming(60_059.), Some(0));
        tm.alarm = None;
        tm.ringing = true;
        tm.end_sound(60_660.);
        assert_eq!(tm.alarm_elapsed(70_000.).as_deref(), Some("0 時間 11 分"));
    }

    #[cfg(windows)]
    #[test]
    fn sleep_prevention_lasts_through_snooze_and_ends_on_stop() {
        let mut tm = Timers::default();
        assert!(!tm.keeping_awake());
        assert!(tm.set_keep_awake(true));
        tm.schedule_alarm(0., 60., (choices::DELAY, 1));
        tm.alarm = None;
        tm.ringing = true;
        tm.snooze_at(65.);
        assert!(tm.keeping_awake());
        tm.stop_at(90.);
        assert!(!tm.keeping_awake());
        tm.schedule_alarm(100., 160., (choices::DELAY, 1));
        assert!(!tm.keeping_awake());
    }

    #[test]
    fn sleep_fraction_uses_original_start_even_after_extension() {
        let mut tm = Timers::default();
        tm.schedule_sleep(1000., 1600.);
        assert_eq!(tm.remaining_fraction(999.), 1.);
        assert_eq!(tm.remaining_fraction(1300.), 0.5);
        tm.sleep = Some(2200.);
        assert_eq!(tm.remaining_fraction(1300.), 0.75);
        assert_eq!(tm.remaining_fraction(2250.), 0.);
    }
}
