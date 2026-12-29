use super::*;
use serde_json::json;
use std::fs;

// Fixed test data calculated with Node crypto.createHmac('sha256', textKey).
#[test]
fn matches_extension_proofs_and_separates_roles() {
    let key = "01".repeat(18);
    let challenge = format!("{}:{}", "23".repeat(18), "45".repeat(18));
    let server = "bbdbaf71064f67df5ab1aac438c6d0a537257374eb704b5032e6fbcba1be73a3";
    let client = "55f9fc84dffe6207c9179404edd751f86380fe23fff9c7d16da1e270aed6889b";
    let secret = "b832a7d173e9dded122d4eb88a58edbd7c99ac05044632585f38ab70696a6793";
    assert!(auth::sign(&key, "server", &challenge) == server);
    assert!(auth::sign(&key, "pair", &challenge) == secret);
    assert!(auth::verify(&key, &challenge, client));
    for invalid in [server, secret, &client[..62], &client.to_uppercase()] {
        assert!(!auth::verify(&key, &challenge, invalid));
    }
    assert!(!auth::verify(secret, &challenge, client));
}

#[test]
fn profile_is_private_atomic_and_corruption_requires_explicit_reset() {
    let dir = std::env::temp_dir().join(format!("mimi-companion-test-{}", auth::nonce().unwrap()));
    let file = dir.join("pair");
    let pair = Pair {
        port: 12345,
        key: "ab".repeat(32),
    };
    assert!(auth::load(Some(&file)).unwrap().is_none());
    auth::save(&file, &pair).unwrap();
    let other = Pair {
        port: 12346,
        key: "cd".repeat(32),
    };
    assert!(auth::save(&file, &other).is_err());
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    let saved = auth::load(Some(&file)).unwrap().unwrap();
    assert!(pair.key == saved.key && pair.port == saved.port);
    #[cfg(windows)]
    assert!(!fs::read(&file)
        .unwrap()
        .windows(64)
        .any(|bytes| bytes == pair.key.as_bytes()));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(file.metadata().unwrap().permissions().mode() & 0o777, 0o600);
    }
    fs::write(&file, b"damaged").unwrap();
    let mut app = Companion::resume(Some(file.clone()));
    assert!(app.connection() == &Connection::Conflict);
    assert!(file.exists());
    assert!(app.forget());
    assert!(!file.exists());
    assert!(app.connection() == &Connection::Offline);
    fs::remove_dir(dir).unwrap();
}

#[test]
fn status_requires_identity_and_known_state_and_limits_text() {
    let mut data = json!({"pane":2,"id":"x","state":"playing","duration":7.5,"current":"9","title":"雨".repeat(210),"notice":"a".repeat(200),"confirm":"b".repeat(100)});
    let report = media(&data).unwrap();
    assert_eq!(report.current, 0.);
    assert_eq!(report.duration, 7.5);
    assert_eq!(report.title, "雨".repeat(200));
    assert_eq!(report.confirm.len(), 60);
    assert_eq!(report.notice.len(), 150);
    assert!(report.image.is_empty());
    for pane in [json!(3), json!("0"), json!(-1), json!(1.25)] {
        data["pane"] = pane;
        assert!(media(&data).is_none());
    }
    assert!(media(&json!({"id":"x","pane":0,"state":"unknown"})).is_none());
    assert!(media(&json!({"id":2,"pane":0,"state":"paused"})).is_none());
    assert!(media(&json!({})).is_none());
}

#[test]
fn thumbnail_never_replaces_status_or_accepts_an_image_url() {
    let mut data = json!({"id":"x","pane":0,"state":"thumbnail","title":"ignore","current":123,"image":"data:image/jpeg;base64,/9j/2Q=="});
    let report = media(&data).unwrap();
    assert_eq!(report.image, [255, 216, 255, 217]);
    assert_eq!(report.current, 0.);
    assert!(report.title.is_empty());
    for url in [
        "https://example.invalid/a.jpg",
        "data:image/png;base64,/9j/2Q==",
        "data:image/jpeg;base64,/9j/~",
    ] {
        data["image"] = json!(url);
        assert!(media(&data).is_none());
    }
}

#[test]
fn outbound_control_is_scoped_to_canonical_watch_pages() {
    let mut app = Companion::mock();
    let mut open = json!({"op":"open","pane":1,"id":"x","config":{},"volume":0.4,
        "web":"https://www.youtube.com/watch?v=abcdefghijk"});
    assert!(app.send(open.clone()));
    for url in [
        "file:///tmp/media",
        "https://example.invalid/",
        "https://www.youtube.com/watch?v=abcdefghijk&t=15",
    ] {
        open["web"] = json!(url);
        assert!(!app.send(open.clone()));
    }
    for op in ["play", "pause", "close", "focus"] {
        assert!(app.send(json!({"op":op,"pane":0,"id":"tab"})));
    }
    assert!(!app.send(json!({"op":"volume","pane":0,"id":"x","volume":1.5})));
    assert!(!app.send(json!({"op":"seek","pane":0,"id":"x","time":-1})));
    assert!(!app.send(json!({"op":"forget","pane":0,"id":"x"})));
    assert_eq!(app.take_commands().len(), 5);
}

#[test]
#[ignore = "requires permission to listen on the IPv4 loopback interface"]
fn pairing_countdown_stops_when_cancelled() {
    let mut app = Companion::offline();
    assert_eq!(app.remaining(), None);
    app.pair();
    assert!(matches!(app.connection(), Connection::Waiting { .. }));
    assert!(matches!(app.remaining(), Some(1..=180)));
    assert!(app.forget());
    assert_eq!(app.remaining(), None);
    assert!(!app.expired());
    assert!(app.connection() == &Connection::Offline);
}
