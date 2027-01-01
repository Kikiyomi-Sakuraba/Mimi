use super::*;

fn model() -> Player {
    Player::with_mixer(Err("no device".into()))
}
fn add(p: &mut Player, i: usize, names: &[&str]) {
    p.add(i, names.iter().map(PathBuf::from).collect(), false)
}
fn names(p: &Player, i: usize) -> Vec<String> {
    p.panes[i].queue.iter().map(Track::title).collect()
}

#[test]
fn a_drop_replaces_only_the_selected_demo() {
    let mut p = model();
    for i in 0..3 {
        p.add(i, vec!["demo.wav".into()], true);
    }
    let previous = p.panes[1].id.clone();
    add(&mut p, 1, &["rain.flac", "rain2.flac"]);
    add(&mut p, 1, &["rain3.flac"]);
    assert!(previous.load(Ordering::Relaxed));
    assert_eq!(names(&p, 1), ["rain.flac", "rain2.flac", "rain3.flac"]);
    assert_eq!(p.panes[1].current().unwrap(), Path::new("rain.flac"));
    assert!(p.panes[0].demo && p.panes[2].demo && !p.panes[1].demo);
}

#[test]
fn defaults_and_hidden_resume_are_per_pane() {
    let mut p = model();
    assert_eq!(p.count, 2);
    assert_eq!(p.master, 0.8);
    assert_eq!(
        p.panes.each_ref().map(|x| x.params.gain),
        [0.65, 0.35, 0.35]
    );
    p.set_count(3);
    for i in 0..3 {
        add(&mut p, i, &["a", "b"]);
    }
    p.panes[0].state.playing = true;
    p.panes[1].state.playing = true;
    p.pause_all();
    assert_eq!(p.resume, [true, true, false]);
    p.toggle(0);
    assert_eq!(p.resume, [false, true, false]);
    p.resume = [true, true, true];
    p.select(0, 1, false);
    let old = p.panes[2].id.clone();
    p.set_count(2);
    assert_eq!(p.resume, [false, true, false]);
    assert!(old.load(Ordering::Relaxed));
    assert!(!p.panes[2].analyzing);
    p.set_count(3);
    assert_eq!(names(&p, 2), ["a", "b"]);
    assert!(!p.panes[2].state.playing);
    assert!(p.panes[2].analyzing);
}

#[test]
fn ctrl_selection_order_shift_and_escape_do_not_switch_tracks() {
    let mut p = model();
    add(&mut p, 0, &["a", "b", "c", "d"]);
    add(&mut p, 1, &["e"]);
    let original = p.panes[0].id.clone();
    p.choose(0, 3, false, false);
    p.choose(0, 1, true, false);
    assert_eq!(p.panes[0].selected, [3, 1]);
    assert_eq!(p.panes[0].selection(), Some(3));
    p.deselect();
    p.choose(0, 3, true, true);
    assert_eq!(p.panes[0].selected, [1, 2, 3]);
    p.choose(0, 2, true, false);
    assert_eq!(p.panes[0].selected, [1, 3]);
    p.choose(0, 0, false, true);
    assert_eq!(p.panes[0].selected, [0, 1, 2]);
    p.choose(1, 0, false, false);
    assert!(p.panes[0].selected.is_empty());
    assert!(Arc::ptr_eq(&original, &p.panes[0].id));
}

#[test]
fn drag_same_queue_adjusts_index_and_preserves_current() {
    let mut p = model();
    add(&mut p, 0, &["A", "B", "C", "D"]);
    let original = p.panes[0].id.clone();
    p.choose(0, 2, false, false);
    p.choose(0, 0, true, false);
    p.transfer(0, 0, 4, false);
    assert_eq!(names(&p, 0), ["B", "D", "A", "C"]);
    assert_eq!(p.panes[0].index, 2);
    assert_eq!(p.panes[0].selected, [2, 3]);
    assert!(Arc::ptr_eq(&original, &p.panes[0].id));
    p.undo();
    assert_eq!(p.panes[0].index, 0);
    assert_eq!(p.panes[0].selected, [0, 2]);
}

#[test]
fn cross_pane_move_keeps_other_reader_and_undo_keeps_later_edits() {
    let mut p = model();
    add(&mut p, 0, &["a", "b", "c"]);
    p.add(1, vec!["rain.wav".into()], true);
    let old = p.panes[0].id.clone();
    let rain = p.panes[1].id.clone();
    p.panes[0].state.playing = true;
    p.panes[1].state.playing = true;
    p.choose(0, 2, false, false);
    p.choose(0, 0, true, false);
    p.transfer(0, 1, 0, false);
    assert!(old.load(Ordering::Relaxed));
    assert!(!p.panes[0].state.playing);
    assert_eq!(names(&p, 1), ["a", "c", "rain"]);
    assert!(Arc::ptr_eq(&rain, &p.panes[1].id));
    assert!(p.panes[1].state.playing);
    assert!(!p.panes[1].demo);
    let mut edited = p.panes[1].queue[0].clone();
    edited.alias = "part one".into();
    p.edit(1, 0, edited);
    p.undo();
    assert_eq!(names(&p, 0), ["part one", "b", "c"]);
    assert_eq!(p.panes[0].index, 1);
    assert!(p.panes[1].demo);
    assert!(p.panes[1].state.playing);
}

#[test]
fn deleting_a_track_before_current_keeps_reader_and_undo_never_resumes() {
    let mut p = model();
    add(&mut p, 0, &["one", "two", "three"]);
    p.select(0, 1, false);
    let id = p.panes[0].id.clone();
    p.remove(0, 0);
    assert!(Arc::ptr_eq(&id, &p.panes[0].id));
    assert_eq!(p.panes[0].current(), Some(Path::new("two")));
    p.remove(0, 0);
    assert!(id.load(Ordering::Relaxed));
    p.undo();
    assert_eq!(p.panes[0].current(), Some(Path::new("three")));
    assert!(!p.panes[0].state.playing);
    p.select_all(0);
    p.delete_selected(0);
    assert!(p.panes[0].current().is_none());
    p.undo();
    assert_eq!(p.panes[0].current(), Some(Path::new("three")));
}

#[test]
fn same_file_rows_and_copies_have_independent_regions() {
    let mut p = model();
    let a = Track {
        path: "same.wav".into(),
        start: 1.,
        end: -2.,
        fade_in: 3.,
        ..Track::default()
    };
    let b = Track {
        alias: "second".into(),
        start: 3.,
        ..a.clone()
    };
    p.set_queue(0, vec![a, b], 1, 8., false);
    let id = p.panes[0].id.clone();
    p.choose(0, 0, false, false);
    p.duplicate(0);
    assert_eq!(p.panes[0].index, 2);
    assert_eq!(p.panes[0].state.position, 8.);
    assert!(Arc::ptr_eq(&id, &p.panes[0].id));
    assert_eq!(p.panes[0].queue[0], p.panes[0].queue[1]);
    assert_ne!(p.panes[0].rows[0], p.panes[0].rows[1]);
    let mut c = p.panes[0].queue[1].clone();
    c.start = 2.;
    p.edit(0, 1, c);
    assert_eq!(p.panes[0].queue[0].start, 1.);
    p.undo();
    assert_eq!(p.panes[0].index, 1);
    assert_eq!(p.panes[0].queue[0].fade_in, 3.);
    p.copy_edit(0, 0, p.panes[0].queue[0].clone());
    assert!(p.history.is_empty());
    assert_eq!(p.panes[0].index, 2);
}

#[test]
fn undo_is_global_bounded_and_checks_only_changed_visible_queues() {
    let mut p = model();
    add(&mut p, 0, &["a"]);
    p.choose(0, 0, false, false);
    p.transfer(0, 1, 0, true);
    add(&mut p, 0, &["b"]);
    p.set_count(1);
    p.undo();
    assert_eq!(p.history.len(), 1);
    p.set_count(2);
    p.undo();
    assert!(p.panes[1].queue.is_empty());
    assert_eq!(names(&p, 0), ["a", "b"]);
    p.clear(0);
    add(&mut p, 0, &["different"]);
    p.undo();
    assert_eq!(names(&p, 0), ["different"]);
    p.choose(0, 0, false, false);
    for _ in 0..22 {
        p.duplicate(0);
    }
    assert_eq!(p.history.len(), 20);
    for _ in 0..22 {
        p.undo();
    }
    assert_eq!(p.panes[0].queue.len(), 3);
}

#[test]
fn manual_skip_wraps_and_natural_end_obeys_three_loop_modes() {
    let mut p = model();
    add(&mut p, 0, &["a", "b", "c"]);
    p.step(0, -1);
    assert_eq!(p.panes[0].next(), None);
    p.cycle_repeat(0);
    assert_eq!(p.panes[0].next(), Some(2));
    p.step(0, 1);
    assert_eq!(p.panes[0].index, 0);
    p.step(0, -1);
    p.cycle_repeat(0);
    assert_eq!(p.panes[0].next(), Some(0));
    p.cycle_repeat(0);
    assert_eq!(p.panes[0].repeat, 0);
}

#[test]
fn shuffle_changes_only_the_tail_and_keeps_selection_identity() {
    let mut p = model();
    add(&mut p, 0, &["a", "b", "c", "d", "e"]);
    p.select(0, 1, false);
    p.choose(0, 3, false, false);
    let id = p.panes[0].id.clone();
    p.shuffle(0);
    assert_eq!(names(&p, 0)[..2], ["a", "b"]);
    let mut all = names(&p, 0);
    all.sort();
    assert_eq!(all, ["a", "b", "c", "d", "e"]);
    assert_eq!(
        p.panes[0].queue[p.panes[0].selection().unwrap()].title(),
        "d"
    );
    assert!(Arc::ptr_eq(&id, &p.panes[0].id));
    assert!(p.history.is_empty());
}

#[test]
fn pane_clock_matches_the_queue_before_companion_reconnects() {
    let mut p = model();
    let mut video = page("https://youtu.be/abcdefghijk").unwrap();
    video.web.as_mut().unwrap().seconds = 11079.;
    p.add_tracks(0, vec![video]);
    assert_eq!(p.panes[0].time(), "0:00 / 3:04:39");
    assert_eq!(p.panes[0].duration(), 0.);
    p.panes[0].state.position = 43.;
    p.panes[0].state.seconds = 11080.;
    assert_eq!(p.panes[0].time(), "0:43 / 3:04:40");
    p.panes[0].remaining = true;
    assert_eq!(p.panes[0].time(), "-3:03:57 / 3:04:40");
}

#[test]
fn clips_and_remaining_time_use_absolute_timeline() {
    let mut p = model();
    let t = Track {
        path: "a".into(),
        start: 10.,
        end: 20.,
        ..Track::default()
    };
    p.set_queue(0, vec![t], 0, 30., false);
    assert_eq!(p.panes[0].state.position, 10.);
    p.panes[0].state.seconds = 60.1;
    p.seek(0, 13.9);
    assert_eq!(p.panes[0].time(), "0:13 / 1:00");
    p.panes[0].remaining = true;
    assert_eq!(p.panes[0].time(), "-0:47 / 1:00");
    let edit = Track {
        path: "a".into(),
        start: 15.,
        end: -30.,
        ..Track::default()
    };
    p.edit(0, 0, edit);
    assert_eq!(p.panes[0].state.position, 15.);
    p.seek(0, 60.);
    assert!((p.panes[0].state.position - 30.1).abs() < 1e-9);
    p.set_queue(0, vec![], 3, 25., false);
    assert_eq!(p.panes[0].index, 0);
    assert!(p.panes[0].current().is_none());
    assert_eq!(clock(3600.), "1:00:00");
}

#[test]
fn file_eq_remember_and_snapshot_are_independent() {
    let mut p = model();
    let track = Track::from(std::env::current_exe().unwrap());
    // Use a hidden pane and an existing local path to exercise file identity
    // without requiring an audio backend or creating a file on disk.
    p.set_queue(2, vec![track.clone(), track], 0, 0., false);
    p.panes[2].params.pan = -0.46;
    p.panes[2].eq[1] = 3.6;
    p.panes[2].eq_on = true;
    p.apply(2);
    assert_eq!(p.panes[2].params.pan, -0.4);
    assert_eq!(p.panes[2].base.gains[1], 3.5);
    p.toggle_remember(2);
    assert!(p.panes[2].remember);
    assert_eq!(p.panes[2].base, Equalizer::default());
    p.panes[2].eq[1] = -9.;
    p.apply(2);
    let data = serde_json::to_vec(&p.eq_memory).unwrap();
    p.eq_memory = serde_json::from_slice(&data).unwrap();
    p.select(2, 1, false);
    assert_eq!(p.panes[2].eq[1], -6.);
    assert!(p.panes[2].remember);
    p.restore_eq(2, Equalizer::default(), Equalizer::default(), false);
    assert!(!p.panes[2].remember);
    assert_eq!(p.panes[2].eq[1], 0.);
    assert_eq!(p.eq_memory[0].value.gains[1], -6.);
    p.select(2, 0, false);
    p.toggle_remember(2);
    assert!(p.eq_memory.is_empty());
    assert_eq!(p.panes[2].eq[1], 0.);
}

#[test]
fn new_urls_honor_start_preference_but_restored_clips_do_not_change() {
    let mut p = model();
    let mut track = page("https://nico.ms/sm1?from=20&end=33").unwrap();
    track.alias = "section".into();
    track.web.as_mut().unwrap().seconds = 52.;
    p.add_tracks(0, vec![track.clone()]);
    let first = p.panes[0].track().unwrap();
    assert_eq!((first.start, first.end), (0., 33.));
    assert!(p.panes[0].is_web());
    assert!(p.panes[0].current().is_none());
    assert_eq!(p.panes[0].row_duration(0), 52.);
    assert!(!p.panes[0].analyzing);
    assert!(!p.panes[0].poll_durations());
    p.url_start = true;
    p.add_tracks(0, vec![track.clone()]);
    assert_eq!(p.panes[0].queue[1].start, 20.);
    p.url_start = false;
    let restored = serde_json::from_str(&serde_json::to_string(&track).unwrap()).unwrap();
    p.set_queue(0, vec![restored], 0, 27., false);
    assert_eq!(p.panes[0].track(), Some(&track));
    assert_eq!(p.panes[0].state.position, 0.);
    assert!(!p.request_pairing);
    p.play(0, true);
    assert!(p.request_pairing);
    assert!(!p.any_playing());
    let mut ambiguous = track.clone();
    ambiguous.path = "demo.wav".into();
    track.web.as_mut().unwrap().url = "https://example.org".into();
    p.add_tracks(0, vec![ambiguous, track]);
    assert_eq!(p.panes[0].queue.len(), 1);
}

#[test]
fn shell_targets_respect_running_demos_and_queue_modes() {
    let mut p = model();
    p.add(0, vec!["demo.wav".into()], true);
    p.add(1, vec!["demo.wav".into()], true);
    p.panes[0].state.playing = true;
    let rows = |names: &[&str]| {
        names
            .iter()
            .map(|s| Track::from(PathBuf::from(s)))
            .collect()
    };
    assert_eq!(
        p.external(rows(&["a", "b", "c"]), "empty", "append"),
        Some(1)
    );
    assert!(p.panes[0].demo);
    assert!(p.panes[0].running());
    assert_eq!(names(&p, 1), ["a", "b", "c"]);
    p.choose(1, 2, false, false);
    let original = p.panes[1].id.clone();
    assert_eq!(p.external(rows(&["d", "e"]), "last", "next"), Some(1));
    assert_eq!(names(&p, 1), ["a", "d", "e", "b", "c"]);
    assert_eq!(p.panes[1].selection(), Some(4));
    assert!(Arc::ptr_eq(&original, &p.panes[1].id));
    p.external(rows(&["f", "g"]), "last", "play");
    assert_eq!(p.panes[1].index, 5);
    p.external(rows(&["h"]), "first", "append");
    assert_eq!(names(&p, 0), ["demo", "h"]);
    assert!(p.panes[0].running());
    p.external(rows(&["i"]), "empty", "replace");
    assert_eq!(names(&p, 0), ["i"]);
    assert_eq!(p.panes[0].index, 0);
    assert_eq!(p.external(Vec::new(), "first", "replace"), None);
    assert_eq!(names(&p, 0), ["i"]);
}

// To run with a test audio sink and staged demos:
// cargo test --offline player::tests::live_mixed_playback -- --ignored --nocapture
#[test]
#[ignore = "requires a local output device and the staged demo WAVs"]
fn live_mixed_playback() {
    use crate::companion::{Companion, Event, Media};
    use std::{
        thread::sleep,
        time::{Duration, Instant},
    };
    fn wait(p: &mut Player, label: &str, predicate: impl Fn(&Pane) -> bool) {
        let now = Instant::now();
        loop {
            p.tick();
            let pane = &p.panes[0];
            if predicate(pane) {
                break;
            }
            assert!(
                now.elapsed() < Duration::from_secs(5),
                "{label} idx:{} time:{} state:{} error:{:?}",
                pane.index,
                pane.state.position,
                pane.state.playing,
                pane.state.error
            );
            sleep(Duration::from_millis(20));
        }
        eprintln!(
            "{} idx:{} time:{}",
            label, p.panes[0].index, p.panes[0].state.position
        );
    }
    let mut p = Player::new();
    assert!(!p.output_failed(), "{:?}", p.output_error);
    p.companion = Companion::mock();
    let mut t = Track::from(crate::art::demo(0));
    t.end = 0.5;
    p.set_queue(
        0,
        vec![t.clone(), page("https://nico.ms/sm1").unwrap(), t.clone()],
        0,
        0.,
        false,
    );
    p.add(1, vec![t.path], false);
    p.toggle_all();
    wait(&mut p, "local", |pane| pane.state.position > 0.1);
    wait(&mut p, "local ended, remote opening", |pane| {
        pane.index == 1 && pane.remote.mode == "loading"
    });
    let commands = p.companion.take_commands();
    assert_eq!(commands.len(), 1);
    assert_eq!(commands[0]["op"], "open");
    let id = commands[0]["id"].as_str().unwrap();
    let report = |p: &mut Player, state: &str| {
        p.companion.inject(Event::Media(Media {
            state: state.into(),
            id: id.into(),
            ..Media::default()
        }));
        p.tick();
    };
    report(&mut p, "playing");
    report(&mut p, "ended");
    let close = p.companion.take_commands();
    assert_eq!(close.len(), 1);
    assert_eq!(close[0]["op"], "close");
    wait(&mut p, "local queued, remote awaiting close", |pane| {
        pane.index == 2 && pane.state.seconds > 0.
    });
    let second = p.panes[1].state.position;
    sleep(Duration::from_millis(250));
    p.tick();
    assert_eq!(p.panes[0].state.position, 0.);
    assert!(!p.panes[0].state.playing);
    assert!(p.panes[1].state.position > second);
    report(&mut p, "closed");
    wait(&mut p, "local resumed after closed", |pane| {
        pane.state.position > 0.1
    });
    wait(&mut p, "local ended", |pane| pane.state.ended);
    assert!(p.panes[1].state.playing);
}

#[test]
fn missing_labels_follow_rows_without_marking_web_errors() {
    let mut p = model();
    let missing = std::env::temp_dir().join(format!("mimi-missing-{}.flac", std::process::id()));
    p.add_tracks(
        0,
        vec![page("https://nico.ms/sm1").unwrap(), Track::from(missing)],
    );
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while p.panes[0].row_error(1).is_none() && std::time::Instant::now() < deadline {
        p.panes[0].poll_durations();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert_eq!(p.panes[0].row_error(0), None);
    assert_eq!(p.panes[0].row_error(1), Some("見つかりません"));
    p.choose(0, 1, false, false);
    p.transfer(0, 0, 0, false);
    assert_eq!(p.panes[0].row_error(0), Some("見つかりません"));
    assert_eq!(p.panes[0].row_error(1), None);
    p.select(0, 0, false);
    p.panes[0].state.error = Some("対応する音声トラックがありません".into());
    assert_eq!(p.panes[0].row_error(0), Some("音声なし"));
}

#[test]
fn selected_missing_file_is_reported_without_an_output_device() {
    let mut p = model();
    let missing =
        std::env::temp_dir().join(format!("mimi-selected-missing-{}.flac", std::process::id()));
    p.add(0, vec![missing], false);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while p.panes[0].analyzing && std::time::Instant::now() < deadline {
        p.tick();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert_eq!(p.panes[0].row_error(0), Some("見つかりません"));
}

#[test]
#[ignore = "requires a local output device and staged demo WAVs"]
fn disconnect_rebinds_once_paused_and_manual_reconnect_cancels_retry() {
    let mut p = Player::new();
    p.add(0, vec![crate::art::demo(0)], false);
    p.seek(0, 8.);
    p.play(0, true);
    p.mixer.as_ref().unwrap().simulate_disconnect();
    p.error = Some("別の通知".into());
    let now = Instant::now();
    assert!(p.poll_output(now));
    assert!(!p.poll_output(now + Duration::from_millis(50)));
    assert!(p.output_failed());
    assert!(p.poll_output(now + Duration::from_millis(500)));
    assert!(!p.output_failed() && p.output_error.is_none());
    assert_eq!(p.error.take().as_deref(), Some("別の通知"));
    assert!(p.panes[0].state.position >= 7.9);
    assert!(!p.panes[0].running() && p.output_notice.take().is_some());
    assert!(!p.poll_output(now + Duration::from_secs(4)));
    assert!(p.output_notice.is_none());
    p.mixer.as_ref().unwrap().simulate_disconnect();
    assert!(p.poll_output(now + Duration::from_secs(5)));
    p.tick();
    p.activate(0, 0);
    assert!(p.panes[0].state.position >= 7.9);
    p.set_output("");
    assert!(p.reconnect.is_none() && p.output_error.is_none());
    assert!(!p.poll_output(now + Duration::from_secs(6)));
    if let Some(name) = Player::devices().first() {
        p.set_output(name);
        assert!(!p.output_failed(), "{:?}", p.output_error);
    }
}

#[test]
fn separate_row_volume_keeps_pane_gain_and_playhead() {
    let mut p = model();
    add(&mut p, 0, &["same.wav", "same.wav"]);
    p.panes[0].params.gain = 0.6;
    p.panes[0].state.position = 13.;
    let mut t = p.panes[0].queue[0].clone();
    t.volume_pct = Some(150);
    p.edit(0, 0, t);
    assert!((p.panes[0].settings().gain - 0.9).abs() < 1e-6);
    assert_eq!(p.panes[0].state.position, 13.);
    p.panes[0].muted = true;
    assert_eq!(p.panes[0].settings().gain, 0.);
    p.panes[0].muted = false;
    p.select(0, 1, false);
    assert_eq!(p.panes[0].settings().gain, 0.6);
}
