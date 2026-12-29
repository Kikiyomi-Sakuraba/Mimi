use super::*;
use serde_json::{json, Value};
use std::time::{Duration, Instant};

fn row(version: &str, preview: bool) -> Value {
    json!({
        "draft":false,
        "prerelease": preview,
        "tag_name":format!("mimi-v{version}"),
        "body":version,
        "assets":[{"name":format!("Mimi-{version}-Portable-Windows-x64.zip"), "state":"uploaded", "size":123}]
    })
}
fn feed(rows: &[Value]) -> Releases {
    Releases::parse(&serde_json::to_vec(rows).unwrap()).unwrap()
}

#[test]
fn accepts_only_the_exact_windows_portable_package() {
    let mut release = row("2.0.1", false);
    for name in [
        "Mimi-2.0.1-Windows-x64.zip",
        "Mimi-Companion-2.0.1-Chrome.zip",
        "Mimi-Native-2.0.1-Windows-x64.zip",
        "Mimi-2.0.1-Portable-Windows-arm64.zip",
        "Mimi-2.0.1-Portable-Windows-x64.zip.exe",
        "Mimi-2.0.1-Portable-Windows-x64.zip.sha256",
        "Mimi-2.0.0-Portable-Windows-x64.zip",
        "path/Mimi-2.0.1-Portable-Windows-x64.zip",
    ] {
        release["assets"][0]["name"] = json!(name);
        release["assets"][0]["browser_download_url"] =
            json!("https://example.invalid/Mimi-2.0.1-Portable-Windows-x64.zip");
        assert_eq!(
            feed(std::slice::from_ref(&release)).status(true, "1.0.0"),
            Status::Unavailable
        );
    }
    let mut incomplete = row("2.0.1", false);
    incomplete["assets"][0]["state"] = json!("starter");
    let mut empty = row("2.0.1", false);
    empty["assets"][0]["size"] = json!(0);
    let mut draft = row("5.6.0", false);
    draft["draft"] = json!(true);
    let data = feed(&[incomplete, empty, draft]);
    assert_eq!(data.status(true, "1.0.0"), Status::Unavailable);
    for name in [
        "0.1",
        "10",
        "0.9.1.0",
        "01.0.0",
        "１.２.３",
        "1..2",
        "1.0.2-beta",
        "1.0.+1",
        "1.0.2 ",
        "1.0.2\n",
        "999999999.0.1",
    ] {
        assert_eq!(
            feed(&[row(name, false)]).status(true, "0.0.0"),
            Status::Unavailable
        );
    }
}

#[test]
fn classic_and_companion_tags_never_offer_an_update_even_with_a_matching_zip() {
    let mut release = row("9.0.0", false);
    for tag in [
        "v9.0.0",
        "mimi-native-v9.0.0",
        "companion-v9.0.0",
        "mimi-v9.0.1",
        "",
    ] {
        release["tag_name"] = json!(tag);
        let data = feed(&[release.clone(), row("1.0.0", false)]);
        assert_eq!(data.status(true, "1.0.0"), Status::Current);
    }
    let mut original = row("1.0.0", false);
    original["tag_name"] = json!("v1.0.0");
    original["assets"][0]["name"] = json!("Mimi-1.0.0-Windows-x64.zip");
    assert_eq!(
        feed(&[original]).status(false, "0.8.0"),
        Status::Unavailable
    );
}

#[test]
fn chooses_highest_matching_version_regardless_of_feed_order() {
    let data = feed(&[
        row("0.10.11", false),
        row("0.9.20", false),
        row("0.10.2", false),
        row("1.0.0", true),
    ]);
    assert_eq!(
        data.status(false, "0.10.9"),
        Status::Available {
            version: "0.10.11",
            notes: "0.10.11",
            preview: false
        }
    );
    assert_eq!(data.status(false, "0.10.11"), Status::Current);
    assert_eq!(
        data.status(true, "0.10.11"),
        Status::Available {
            version: "1.0.0",
            notes: "1.0.0",
            preview: true
        }
    );
    assert_eq!(data.status(true, "1.1.0"), Status::Current);
    assert_eq!(
        feed(&[row("2.0.0", true)]).status(false, "1.0.0"),
        Status::Unavailable
    );
    let tie = feed(&[row("2.0.0", true), row("2.0.0", false)]);
    assert!(matches!(
        tie.status(true, "1.0.0"),
        Status::Available { preview: false, .. }
    ));
}

#[test]
fn rejects_invalid_responses_and_bounds_notes_as_plain_text() {
    assert!(Releases::parse(b"{}").is_err());
    assert!(Releases::parse(b"not json").is_err());
    assert!(Releases::parse(br#"[{"assets":[]}]"#).is_err());
    assert!(Releases::parse(&vec![b' '; MAX_BODY + 1]).is_err());
    assert!(
        Releases::parse(&serde_json::to_vec(&vec![row("2.0.0", false); 101]).unwrap()).is_err()
    );
    assert_eq!(feed(&[]).status(false, "1.0.0"), Status::Unavailable);
    let mut release = row("2.0.0", false);
    release["body"] = json!(format!("説明\r\n\u{202e}\0{}", "音".repeat(MAX_NOTES)));
    let data = feed(&[release]);
    let Status::Available { notes, .. } = data.status(false, "1.0.0") else {
        panic!()
    };
    assert_eq!(notes.chars().count(), MAX_NOTES);
    assert!(notes.starts_with("説明\n音"));
}

fn finish(check: &mut Checker) {
    let start = Instant::now();
    while !check.poll() {
        assert!(start.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(!check.poll());
}

#[test]
fn startup_is_opt_in_throttled_even_after_failure_and_never_overlaps() {
    let mut prefs: Preferences = serde_json::from_str("{}").unwrap();
    assert!(!prefs.auto && !prefs.preview && prefs.last == 0);
    let mut check = Checker::default();
    let now = 10 * DAY;
    assert_eq!(check.status(false), Status::Idle);
    assert!(!check.start(&mut prefs, true, now, || Err(())));
    assert_eq!(prefs.last, 0);
    assert!(check.start(&mut prefs, false, now, || Err(())));
    assert_eq!(prefs.last, now);
    assert!(!check.start(&mut prefs, false, now + 1, || Ok(vec![])));
    assert_eq!(check.status(false), Status::Checking);
    finish(&mut check);
    assert_eq!(check.status(false), Status::Error);
    prefs.auto = true;
    let mut prefs: Preferences =
        serde_json::from_str(&serde_json::to_string(&prefs).unwrap()).unwrap();
    assert!(!check.start(&mut prefs, true, now - 1, || Err(())));
    assert!(!check.start(&mut prefs, true, now + DAY - 1, || Err(())));
    assert!(check.start(&mut prefs, true, now + DAY, || Ok(b"[]".to_vec())));
    finish(&mut check);
    assert_eq!(check.status(false), Status::Unavailable);
    assert!(check.start(&mut prefs, false, now + DAY + 1, || Ok(
        b"bad response".to_vec()
    )));
    finish(&mut check);
    assert_eq!(check.status(false), Status::Error);
}

#[test]
fn preview_requires_consent_even_if_the_feed_is_already_cached() {
    let mut prefs = Preferences {
        auto: true,
        ..Default::default()
    };
    let mut check = Checker::default();
    assert!(check.start(&mut prefs, true, 100 * DAY, || {
        serde_json::to_vec(&[row("99999999.0.0", true)]).map_err(|_| ())
    }));
    finish(&mut check);
    assert_eq!(check.status(prefs.preview), Status::Unavailable);
    prefs.preview = true;
    assert!(matches!(
        check.status(prefs.preview),
        Status::Available { preview: true, .. }
    ));
    prefs.preview = false;
    assert_eq!(check.status(prefs.preview), Status::Unavailable);
    assert_eq!(prefs.last, 100 * DAY);
}
