//! Browser playback is controlled entirely by Companion. A job belongs to a
//! single pane and one open request, even if the next row has the same URL.
use super::{Pane, Player};
use crate::companion::{Event, Media};
use crate::i18n::t as tr;
use serde_json::{json, Value};
use std::time::{Duration, Instant};

const PAUSE_WARNING: &str = "ブラウザーの停止を確認できません。タブを確認してから再生してください";
const LOAD_TIMEOUT: Duration = Duration::from_secs(18);
const CLOSE_TIMEOUT: Duration = Duration::from_millis(3500);
const PAUSE_RETRY: Duration = Duration::from_millis(500);

pub(super) struct Closing {
    id: String,
    until: Instant,
    pub(super) deferred: bool,
}

struct SleepHold {
    until: Instant,
    warned: bool,
    settling: bool,
    paused: Option<Instant>,
}

#[derive(Default)]
pub struct Remote {
    pub id: Option<String>,
    pub mode: String,
    pub notice: String,
    pub confirm: String,
    pub image: Vec<u8>,
    loading_until: Option<Instant>,
    hold: Option<SleepHold>,
    paused: bool,
    next_pause: Option<Instant>,
    config: Option<Value>,
    volume: Option<f32>,
}

impl Remote {
    fn reset() -> Self {
        Self {
            mode: "idle".into(),
            ..Self::default()
        }
    }
}

fn new_id() -> Option<String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).ok()?;
    bytes[6] = (bytes[6] & 15) | 64;
    bytes[8] = (bytes[8] & 63) | 128;
    let hex = format!("{:032x}", u128::from_be_bytes(bytes));
    Some(format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    ))
}

impl Pane {
    pub fn running(&self) -> bool {
        self.state.playing || self.closing.as_ref().is_some_and(|job| job.deferred)
    }

    fn web_config(&self, thumbnail: bool) -> Value {
        let settings = self.settings();
        let clip = if settings.start == 0.
            && settings.end == 0.
            && settings.fade_in == 0.
            && settings.fade_out == 0.
        {
            Value::Null
        } else {
            json!({"start":settings.start,"end":settings.end.max(0.),"tail":(-settings.end).max(0.),
                "fadeIn":settings.fade_in,"fadeOut":settings.fade_out})
        };
        json!({"thumbnail":thumbnail,"clip":clip,"mono":settings.mono,"flip":settings.swap,"pan":settings.pan})
    }
}

impl Player {
    fn web_command(&mut self, i: usize, op: &str, mut message: Value) -> bool {
        let Some(id) = &self.panes[i].remote.id else {
            return false;
        };
        message["id"] = json!(id);
        message["pane"] = json!(i);
        message["op"] = json!(op);
        if self.companion.send(message) {
            true
        } else {
            self.error = Some(tr("ブラウザーとの接続を確認してください").into());
            false
        }
    }
    pub fn web_focus(&mut self, i: usize) {
        if self.panes[i].remote.id.is_some() {
            self.web_command(i, "focus", json!({}));
        } else {
            self.request_pairing = true;
        }
    }

    // The dialog captures the current token. A changed token invalidates
    // approval, even when the viewer is still looking at the same URL.
    pub fn web_confirm(&mut self, i: usize, token: &str) {
        if !token.is_empty()
            && self.panes[i].remote.confirm == token
            && self.web_command(i, "confirm", json!({"confirm":token}))
        {
            self.panes[i].remote.confirm.clear();
        }
    }
    pub(super) fn web_seek(&mut self, i: usize, pos: f64) {
        self.web_command(i, "seek", json!({"time":pos}));
    }
    pub fn configure_web(&mut self) {
        for i in 0..3 {
            if !self.video_art {
                self.panes[i].remote.image = Vec::new();
            }
            self.web_mix(i);
        }
    }
    fn browser_gain(&self, i: usize) -> f32 {
        let p = &self.panes[i];
        if p.muted || p.remote.hold.is_some() {
            0.
        } else {
            (p.settings().gain * self.master * self.sleep_gain).clamp(0., 1.)
        }
    }
    pub(super) fn web_volume(&mut self, i: usize, force: bool) {
        let remote = &self.panes[i].remote;
        if remote.id.is_none() {
            return;
        }
        let volume = self.browser_gain(i);
        if (force || remote.volume != Some(volume))
            && self.web_command(i, "volume", json!({"volume":volume}))
        {
            self.panes[i].remote.volume = Some(volume);
        }
    }
    pub(super) fn web_fade(&mut self) {
        if self.sleep_gain > 0.
            && self.sleep_gain < 1.
            && self
                .web_sleep_update
                .is_some_and(|t| t.elapsed() < Duration::from_millis(250))
        {
            return;
        }
        self.web_sleep_update = Some(Instant::now());
        for i in 0..3 {
            // A site can change its volume independently of the last level
            // we sent. Always request silence when the timer expires.
            self.web_volume(i, self.sleep_gain == 0.)
        }
    }
    pub(super) fn web_mix(&mut self, i: usize) {
        let p = &self.panes[i];
        if p.remote.id.is_none() {
            return;
        }
        let config = p.web_config(self.video_art);
        if p.remote.config.as_ref() != Some(&config)
            && self.web_command(i, "configure", json!({"config":config}))
        {
            self.panes[i].remote.config = Some(config);
            self.panes[i].remote.confirm.clear();
        }
        self.web_volume(i, false);
    }

    pub(super) fn web_play(&mut self, i: usize) {
        if !self.companion.ready() {
            self.request_pairing = true;
            return;
        }
        let p = &mut self.panes[i];
        p.remote.paused = false;
        if p.remote.id.is_some() {
            if p.remote.hold.take().is_some() {
                self.web_volume(i, false);
            }
            if self.panes[i].remote.mode == "blocked" {
                self.web_focus(i);
            }
            self.web_command(i, "play", json!({}));
            return;
        }
        let Some(id) = new_id() else {
            self.error = Some(tr("ブラウザーを開けませんでした").into());
            return;
        };
        let config = p.web_config(self.video_art);
        let volume = self.browser_gain(i);
        let p = &mut self.panes[i];
        let Some(url) = p.track().and_then(|track| track.url()) else {
            return;
        };
        if !self.companion.send(
            json!({"op":"open","pane":i,"id":id,"web":url,"volume":volume,
            "config":config,"separate":self.web_window}),
        ) {
            p.remote.mode = "openFailed".into();
            return;
        }
        p.remote = Remote {
            id: Some(id),
            mode: "loading".into(),
            loading_until: Some(Instant::now() + LOAD_TIMEOUT),
            config: Some(config),
            volume: Some(volume),
            ..Remote::default()
        };
        p.state.playing = true;
        p.state.ended = false;
    }

    pub(super) fn web_pause(&mut self, i: usize) {
        let p = &mut self.panes[i];
        if p.remote.id.is_none() {
            return;
        }
        let now = Instant::now();
        if self.sleep_gain == 0. && p.remote.hold.is_none() {
            p.remote.hold = Some(SleepHold {
                until: now + Duration::from_secs(4),
                warned: false,
                settling: matches!(
                    p.remote.mode.as_str(),
                    "loading" | "wait" | "buffer" | "blocked"
                ),
                paused: None,
            });
        }
        p.remote.paused = true;
        p.state.playing = false;
        p.remote.mode = "paused".into();
        p.remote.next_pause = Some(now + PAUSE_RETRY);
        self.web_command(i, "pause", json!({}));
    }

    /// Load the next row locally, but withhold playback until the previous
    /// browser tab really closed. A second selection supersedes the first.
    pub(super) fn release_web(&mut self, i: usize) -> bool {
        let p = &mut self.panes[i];
        if let Some(job) = &mut p.closing {
            job.deferred = false;
        }
        let remote = std::mem::replace(&mut p.remote, Remote::reset());
        let Some(id) = remote.id else { return true };
        if !self.companion.send(json!({"op":"close","id":id,"pane":i})) {
            self.error = Some(tr(PAUSE_WARNING).into());
            return false;
        }
        p.closing = Some(Closing {
            id,
            until: Instant::now() + CLOSE_TIMEOUT,
            deferred: false,
        });
        true
    }

    fn web_disconnected(&mut self) {
        for p in &mut self.panes {
            if p.closing.take().is_some()
                || p.remote.hold.is_some()
                || (p.remote.id.is_some() && (p.state.playing || p.remote.mode == "wait"))
            {
                self.error = Some(tr(PAUSE_WARNING).into());
            }
            if p.is_web() {
                p.state = Default::default();
                p.remote = Remote::reset();
            }
        }
    }

    pub(super) fn poll_web(&mut self) -> bool {
        let mut changed = false;
        let now = Instant::now();
        for p in &mut self.panes {
            if p.closing.as_ref().is_some_and(|job| now >= job.until) {
                p.closing = None;
                self.error = Some(tr(PAUSE_WARNING).into());
                changed = true;
            }
            let r = &mut p.remote;
            if r.mode == "loading" && r.loading_until.is_some_and(|t| now >= t) {
                r.mode = "wait".into();
                p.state.playing = false;
                changed = true;
            }
            if let Some(hold) = &mut r.hold {
                if !hold.warned && now >= hold.until {
                    hold.warned = true;
                    self.error = Some(tr(PAUSE_WARNING).into());
                    changed = true;
                }
            }
        }
        // A burst of browser activity must not monopolize winit's UI thread.
        for _ in 0..128 {
            let Some(event) = self.companion.poll() else {
                break;
            };
            match event {
                Event::Connection if !self.companion.ready() => self.web_disconnected(),
                Event::Connection => {}
                Event::Media(report) => self.web_report(report),
            }
            changed = true;
        }
        changed
    }

    /// While sleep is stopping a video, keep volume zero until stable pause
    /// reports arrive. A timeout warns the user without releasing the mute.
    fn settled(&mut self, i: usize, state: &str) -> bool {
        let now = Instant::now();
        let r = &mut self.panes[i].remote;
        let Some(hold) = &mut r.hold else { return true };
        match state {
            "ended" => {}
            "paused" => {
                if hold.settling
                    && hold.paused.get_or_insert(now).elapsed() < Duration::from_millis(650)
                {
                    return false;
                }
            }
            _ => {
                hold.settling = true;
                hold.paused = None;
                if matches!(state, "playing" | "buffer") && r.next_pause.is_none_or(|t| now >= t) {
                    self.web_volume(i, true);
                    self.web_pause(i);
                }
                return false;
            }
        }
        r.hold = None;
        self.web_volume(i, false);
        true
    }

    fn web_report(&mut self, report: Media) {
        let i = report.pane;
        let Some(p) = self.panes.get_mut(i) else {
            return;
        };
        let state = report.state.as_str();
        if let Some(close) = &p.closing {
            if close.id == report.id && matches!(state, "closed" | "lost") {
                let play = close.deferred;
                p.closing = None;
                if state == "lost" {
                    self.error = Some(tr(PAUSE_WARNING).into());
                } else if play {
                    self.play(i, true);
                }
            }
            return;
        }
        if p.remote.id.as_deref() != Some(&report.id) || !p.is_web() {
            return;
        }
        if state == "thumbnail" {
            if self.video_art {
                p.remote.image = report.image;
            }
            return;
        }
        if matches!(state, "lost" | "closed" | "openFailed") {
            if state == "lost" && p.remote.hold.is_some() {
                self.error = Some(tr(PAUSE_WARNING).into());
            }
            p.remote = Remote::reset();
            p.remote.mode = if state == "openFailed" {
                "openFailed"
            } else {
                "lost"
            }
            .into();
            p.state = Default::default();
            return;
        }
        if !self.settled(i, state) {
            return;
        }
        let p = &mut self.panes[i];
        let now = Instant::now();
        if i >= self.count && matches!(state, "playing" | "buffer" | "loading") {
            if p.remote.next_pause.is_none_or(|t| now >= t) {
                self.web_pause(i);
            }
            return;
        }
        if state == "ended" {
            if p.state.ended || p.remote.paused || i >= self.count {
                return;
            }
            p.state.ended = true;
            p.state.playing = false;
            let next = p.next();
            let index = next.unwrap_or(p.index);
            self.select(i, index, next.is_some());
            return;
        }
        let mode = if state == "loading" && p.remote.loading_until.is_some_and(|t| now >= t) {
            "wait"
        } else {
            state
        };
        if mode == "playing" {
            p.remote.paused = false;
        }
        p.remote.mode = mode.into();
        p.remote.notice = report.notice;
        p.remote.confirm = report.confirm;
        p.state.playing = matches!(mode, "playing" | "buffer" | "loading");
        p.state.position = report.current.max(0.);
        p.state.seconds = report.duration.max(0.);
        if let Some(web) = p.queue[p.index].web.as_mut() {
            if !report.title.trim().is_empty() {
                web.name = report.title.trim().to_owned();
            }
            if p.state.seconds > 0. {
                web.seconds = p.state.seconds;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{companion::Companion, player::page};

    fn opening() -> (Player, String) {
        let mut p = Player::with_mixer(Err("no device".into()));
        p.error = None;
        p.companion = Companion::mock();
        p.add_tracks(
            0,
            vec![
                page("https://nico.ms/sm1").unwrap(),
                page("https://nico.ms/sm2").unwrap(),
            ],
        );
        p.play(0, true);
        let commands = p.companion.take_commands();
        assert_eq!(commands.len(), 1);
        let open = &commands[0];
        assert_eq!(open["op"], "open");
        assert_eq!(open["web"], "https://www.nicovideo.jp/watch/sm1");
        assert_eq!(open["pane"], 0);
        assert_eq!(open["separate"], true);
        assert_eq!(open["config"]["clip"], Value::Null);
        assert!((open["volume"].as_f64().unwrap() - 0.52).abs() < 0.0001);
        let id = open["id"].as_str().unwrap().to_owned();
        assert_eq!(id.len(), 36);
        assert!(p.panes[0].running());
        (p, id)
    }
    #[test]
    fn queue_volume_updates_browser_within_media_limits() {
        let (mut p, _) = opening();
        let mut t = p.panes[0].track().unwrap().clone();
        t.volume_pct = Some(50);
        p.edit(0, 0, t);
        let volume = p.companion.take_commands();
        assert!((volume[0]["volume"].as_f64().unwrap() - 0.26).abs() < 1e-5);
        p.panes[0].params.gain = 1.;
        p.panes[0].queue[0].volume_pct = Some(150);
        p.apply(0);
        assert_eq!(p.companion.take_commands()[0]["volume"], 1.);
    }

    fn report(p: &mut Player, id: &str, state: &str) {
        let m = Media {
            id: id.into(),
            state: state.into(),
            ..Media::default()
        };
        p.companion.inject(Event::Media(m));
        assert!(p.tick());
    }
    fn operations(p: &mut Player) -> Vec<String> {
        p.companion
            .take_commands()
            .into_iter()
            .map(|m| m["op"].as_str().unwrap().to_string())
            .collect()
    }

    #[test]
    fn only_current_job_updates_metadata_and_confirmation_is_explicit() {
        let (mut p, id) = opening();
        p.companion.inject(Event::Media(Media {
            state: "playing".into(),
            id: id.clone(),
            current: 2.,
            duration: 33.,
            title: "video".into(),
            confirm: "current".into(),
            notice: "notice".into(),
            ..Media::default()
        }));
        p.companion.inject(Event::Media(Media {
            state: "thumbnail".into(),
            id: id.clone(),
            image: vec![1, 2, 3],
            ..Media::default()
        }));
        report(&mut p, "stale", "ended");
        let pane = &p.panes[0];
        assert_eq!(pane.time(), "0:02 / 0:33");
        assert_eq!(pane.track().unwrap().title(), "video");
        assert_eq!(pane.remote.image, [1, 2, 3]);
        assert_eq!(pane.remote.notice, "notice");
        p.web_confirm(0, "previous");
        assert!(operations(&mut p).is_empty());
        p.web_confirm(0, "current");
        p.web_confirm(0, "current");
        assert_eq!(operations(&mut p), ["confirm"]);
        p.video_art = false;
        p.configure_web();
        assert!(p.panes[0].remote.image.is_empty());
        assert_eq!(operations(&mut p), ["configure"]);
        let mut updated = p.panes[0].track().unwrap().clone();
        updated.start = 4.;
        updated.end = -1.;
        updated.fade_in = 2.;
        p.panes[0].params.swap = true;
        p.panes[0].params.pan = -0.4;
        p.edit(0, 0, updated);
        p.seek(0, 34.);
        let sent = p.companion.take_commands();
        assert_eq!(sent.len(), 2);
        assert_eq!(
            sent[0]["config"]["clip"],
            json!({"start":4.,"end":0.,"tail":1.,"fadeIn":2.,"fadeOut":0.})
        );
        assert_eq!(sent[0]["config"]["flip"], true);
        assert_eq!(sent[0]["config"]["thumbnail"], false);
        assert_eq!(sent[1]["time"], 32.);
        p.panes[0].muted = true;
        p.apply(0);
        assert_eq!(p.companion.take_commands()[0]["volume"], 0.);
        report(&mut p, &id, "blocked");
        p.play(0, true);
        assert_eq!(operations(&mut p), ["focus", "play"]);
    }

    #[test]
    fn switch_waits_for_closed_and_ignores_stale_duplicate_and_wrong_pane() {
        let (mut p, id) = opening();
        report(&mut p, &id, "ended");
        assert_eq!(p.panes[0].index, 1);
        assert!(p.any_playing());
        report(&mut p, &id, "ended");
        report(&mut p, "stale", "closed");
        p.companion.inject(Event::Media(Media {
            pane: 1,
            id: id.clone(),
            state: "closed".into(),
            ..Media::default()
        }));
        p.tick();
        assert_eq!(operations(&mut p), ["close"]);
        report(&mut p, &id, "closed");
        let opened = p.companion.take_commands();
        assert_eq!(opened.len(), 1);
        assert_eq!(opened[0]["web"], "https://www.nicovideo.jp/watch/sm2");
        assert_ne!(opened[0]["id"], id);
        report(&mut p, &id, "lost");
        assert_eq!(p.panes[0].remote.mode, "loading");
    }

    #[test]
    fn hidden_reports_cannot_start_or_advance_playback() {
        let (mut p, _) = opening();
        p.add_tracks(
            1,
            vec![
                page("https://nico.ms/55").unwrap(),
                page("https://nico.ms/56").unwrap(),
            ],
        );
        p.play(1, true);
        let id = p.panes[1].remote.id.clone().unwrap();
        p.set_count(1);
        p.panes[1].remote.next_pause = Some(Instant::now());
        for state in ["playing", "ended"] {
            p.companion.inject(Event::Media(Media {
                pane: 1,
                id: id.clone(),
                state: state.into(),
                ..Media::default()
            }));
        }
        p.tick();
        assert_eq!(operations(&mut p), ["open", "pause", "pause"]);
        assert!(!p.panes[1].running());
        assert_eq!(p.panes[1].index, 0);
        assert!(p.panes[0].running());
    }

    #[test]
    fn repeat_opens_a_new_job_and_canceled_handoffs_never_restart() {
        let (mut p, id) = opening();
        p.cycle_repeat(0);
        report(&mut p, &id, "ended");
        assert_eq!(p.panes[0].index, 0);
        report(&mut p, &id, "closed");
        assert_eq!(operations(&mut p), ["close", "open"]);
        let new_id = p.panes[0].remote.id.clone().unwrap();
        assert_ne!(new_id, id);
        p.step(0, 1);
        p.pause_all();
        assert!(p.resume[0]);
        report(&mut p, &new_id, "closed");
        assert_eq!(operations(&mut p), ["close"]);
        assert!(!p.any_playing());
        p.toggle_all();
        assert_eq!(operations(&mut p), ["open"]);
    }

    #[test]
    fn timeout_or_lost_aborts_switch_without_stopping_other_panes() {
        for failed in ["lost", "timeout", "disconnect"] {
            let (mut p, id) = opening();
            p.add_tracks(1, vec![page("https://nico.ms/sm3").unwrap()]);
            p.play(1, true);
            report(&mut p, &id, "ended");
            if failed == "lost" {
                report(&mut p, &id, "lost");
            } else if failed == "disconnect" {
                p.companion.close();
                p.companion.inject(Event::Connection);
                p.tick();
            } else {
                p.panes[0].closing.as_mut().unwrap().until = Instant::now();
                p.tick();
                report(&mut p, &id, "closed");
            }
            assert!(!p.panes[0].running());
            assert_eq!(p.panes[1].running(), failed != "disconnect");
            assert_eq!(p.error.as_deref(), Some(PAUSE_WARNING));
            assert_eq!(operations(&mut p), ["open", "close"]);
        }
    }

    #[test]
    fn switching_to_local_then_skipping_again_keeps_one_close_barrier() {
        let (mut p, id) = opening();
        p.add(0, vec!["local.wav".into()], false);
        p.select(0, 2, true);
        assert!(p.panes[0].analyzing);
        assert!(p.panes[0].running());
        p.select(0, 1, true);
        assert!(!p.panes[0].analyzing);
        assert_eq!(operations(&mut p), ["close"]);
        report(&mut p, &id, "closed");
        assert_eq!(operations(&mut p), ["open"]);
        assert_eq!(p.panes[0].index, 1);
    }

    #[test]
    fn sleep_keeps_mute_until_stable_pause_including_delayed_autoplay() {
        let (mut p, id) = opening();
        p.set_sleep(0.5);
        p.set_sleep(0.4);
        assert_eq!(operations(&mut p), ["volume"]);
        p.set_sleep(0.);
        p.pause_all();
        p.set_sleep(1.);
        let sent = p.companion.take_commands();
        assert_eq!(sent.len(), 2);
        assert_eq!(sent[0]["volume"], 0.);
        assert_eq!(sent[1]["op"], "pause");
        report(&mut p, &id, "paused");
        assert!(operations(&mut p).is_empty());
        p.panes[0].remote.next_pause = Some(Instant::now());
        report(&mut p, &id, "playing");
        assert_eq!(operations(&mut p), ["volume", "pause"]);
        report(&mut p, &id, "paused");
        assert!(operations(&mut p).is_empty());
        p.panes[0].remote.hold.as_mut().unwrap().paused =
            Some(Instant::now() - Duration::from_secs(1));
        report(&mut p, &id, "paused");
        assert_eq!(operations(&mut p), ["volume"]);
        report(&mut p, &id, "ended");
        assert!(!p.any_playing());
        assert_eq!(p.panes[0].index, 0);
        assert!(operations(&mut p).is_empty());
    }

    #[test]
    fn load_timeout_waits_and_sleep_timeout_warns_without_auto_unmute() {
        let (mut p, id) = opening();
        p.panes[0].remote.loading_until = Some(Instant::now());
        assert!(p.tick());
        report(&mut p, &id, "loading");
        assert_eq!(p.panes[0].remote.mode, "wait");
        assert!(!p.any_playing());
        p.set_sleep(0.);
        p.pause_all();
        p.set_sleep(1.);
        p.panes[0].remote.hold.as_mut().unwrap().until = Instant::now();
        p.tick();
        p.set_master(0.6);
        assert_eq!(p.error.as_deref(), Some(PAUSE_WARNING));
        assert_eq!(operations(&mut p), ["volume", "pause"]);
        p.toggle(0);
        assert_eq!(operations(&mut p), ["volume", "play"]);
    }
}
