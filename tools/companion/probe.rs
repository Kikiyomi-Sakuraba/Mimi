//! Dedicated test process driven by check.cjs. No player, media or GUI.
mod companion;
mod player {
    // Only the test fixture may reach the dummy browser. Production URL parsing
    // is covered separately by src/player/pages.rs.
    pub fn canonical(web: &str) -> bool {
        web == "https://www.youtube.com/watch?v=abcdefghijk"
    }
}
use companion::{Companion, Connection, Event};
use std::io::{BufRead, IsTerminal};

fn main() {
    // This binary is for the private pipes and isolated profile of check.cjs.
    let profile = std::env::var_os("MIMI_COMPANION_TEST_PROFILE").expect("use check.cjs");
    for key in ["LOCALAPPDATA", "XDG_CONFIG_HOME"] {
        assert!(std::env::var_os(key).as_ref() == Some(&profile));
    }
    assert!(!std::io::stdout().is_terminal());
    let mut app = if std::env::var_os("PAIR_TEMP").is_none() {
        Companion::new()
    } else {
        Companion::offline()
    };
    if *app.connection() == Connection::Offline {
        app.pair();
    }
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            if tx.send(line.unwrap()).is_err() {
                break;
            }
        }
    });
    let begin = std::time::Instant::now();
    loop {
        while let Some(event) = app.poll() {
            match event {
                Event::Connection => match app.connection() {
                    Connection::Offline => println!("offline"),
                    Connection::Conflict => println!("conflict"),
                    Connection::Waiting { code } => println!("waiting {}", code),
                    Connection::Reconnecting => println!("reconnecting"),
                    Connection::Ready { browser, temporary } => {
                        println!("ready {} {}", browser, temporary)
                    }
                },
                Event::Media(m) => println!(
                    "media {} {} {} {} {} {}",
                    m.id, m.pane, m.state, m.current, m.duration, m.title
                ),
            }
        }
        match rx.recv_timeout(std::time::Duration::from_millis(8)) {
            Ok(cmd) => match cmd.as_str() {
                "exit" => break,
                "forget" => {
                    assert!(app.forget());
                }
                _ => {
                    assert!(app.send(serde_json::from_str(&cmd).unwrap()));
                }
            },
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            Err(_) => {}
        }
        if begin.elapsed().as_secs() > 75 {
            panic!("test timeout")
        }
    }
    app.close();
}
