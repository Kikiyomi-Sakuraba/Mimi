//! The Mimi Companion extension talks only to the local WebSocket worker.
//! Main-thread commands are tagged with an authenticated connection number.
//! A newly connected browser never inherits pending commands from an old one.
mod auth;
mod server;
#[cfg(test)]
mod tests;

use auth::Pair;
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::Value;
use server::{Server, Update};
use std::{path::PathBuf, sync::mpsc::TryRecvError};

// No Debug on a waiting connection: a pairing code is a temporary secret.
#[derive(Clone, PartialEq, Eq, Default)]
pub enum Connection {
    #[default]
    Offline,
    Waiting {
        code: String,
    },
    Reconnecting,
    Ready {
        browser: &'static str,
        temporary: bool,
    },
    Conflict,
}

#[derive(Default)]
pub struct Media {
    pub pane: usize,
    pub id: String,
    pub state: String,
    pub title: String,
    pub confirm: String,
    pub notice: String,
    pub current: f64,
    pub duration: f64,
    pub image: Vec<u8>,
}

pub enum Event {
    Connection,
    Media(Media),
}

const MAX_MESSAGE: usize = 65_536;

fn identity(m: &Value) -> Option<(usize, &str)> {
    let pane = m["pane"].as_u64()?;
    let id = m["id"].as_str()?;
    (pane < 3 && !id.is_empty() && id.len() <= 128 && !id.chars().any(char::is_control))
        .then_some((pane as usize, id))
}

// Keep the extension's UTF-16 length limits without splitting a character.
fn field(value: &Value, mut units: usize) -> String {
    value
        .as_str()
        .unwrap_or_default()
        .chars()
        .take_while(|c| {
            if let Some(left) = units.checked_sub(c.len_utf16()) {
                units = left;
                true
            } else {
                false
            }
        })
        .collect()
}

fn media(m: &Value) -> Option<Media> {
    let (pane, id) = identity(m)?;
    let state = m["state"].as_str()?;
    let mut report = Media {
        pane,
        id: id.into(),
        state: state.into(),
        ..Media::default()
    };
    match state {
        "thumbnail" => {
            let jpeg = m["image"]
                .as_str()?
                .strip_prefix("data:image/jpeg;base64,")?;
            if !jpeg.starts_with("/9j/") {
                return None;
            }
            report.image = STANDARD.decode(jpeg).ok()?;
        }
        "playing" | "buffer" | "paused" | "ended" | "wait" | "error" | "lost" | "closed"
        | "loading" | "blocked" | "invalid" | "openFailed" => {
            report.title = field(&m["title"], 200);
            report.confirm = field(&m["confirm"], 60);
            report.notice = field(&m["notice"], 150);
            report.current = m["current"].as_f64().unwrap_or_default();
            report.duration = m["duration"].as_f64().unwrap_or_default();
        }
        _ => return None,
    }
    Some(report)
}

fn valid_command(m: &Value) -> bool {
    if identity(m).is_none() {
        return false;
    }
    let volume = || {
        m["volume"]
            .as_f64()
            .is_some_and(|x| (0.0..=1.0).contains(&x))
    };
    let web = || m["web"].as_str().is_some_and(crate::player::canonical);
    match m["op"].as_str() {
        Some("open") => web() && volume() && m["config"].is_object(),
        Some("focus") => m.get("web").is_none() || web(),
        Some("configure") => m["config"].is_object(),
        Some("volume") => volume(),
        Some("seek") => m["time"].as_f64().is_some_and(|x| x >= 0.),
        Some("confirm") => m["confirm"]
            .as_str()
            .is_some_and(|s| !s.is_empty() && s.encode_utf16().count() <= 60),
        Some("pause" | "play" | "close") => true,
        _ => false,
    }
}

#[cfg(test)]
#[derive(Default)]
struct Mock {
    incoming: std::collections::VecDeque<Event>,
    commands: Vec<Value>,
}

#[derive(Default)]
pub struct Companion {
    file: Option<PathBuf>,
    state: Connection,
    change: bool,
    expired: bool,
    server: Option<Server>,
    generation: u64,
    #[cfg(test)]
    mock: Option<Mock>,
}

impl Companion {
    pub fn new() -> Self {
        Self::resume(auth::path())
    }

    /// No disk access, including when explicitly pairing in a temporary session.
    pub fn offline() -> Self {
        Self::default()
    }

    fn resume(file: Option<PathBuf>) -> Self {
        let mut client = Self::offline();
        client.file = file;
        match auth::load(client.file.as_deref()) {
            Ok(None) => {}
            Ok(Some(pair)) => client.listen(Some(pair)),
            Err(_) => client.set(Connection::Conflict),
        }
        client
    }

    fn set(&mut self, state: Connection) {
        self.change = true;
        self.expired = false;
        self.state = state;
        self.generation = 0;
    }

    pub fn connection(&self) -> &Connection {
        &self.state
    }

    pub fn expired(&self) -> bool {
        self.expired
    }

    pub fn remaining(&self) -> Option<u64> {
        if !matches!(self.state, Connection::Waiting { .. }) {
            return None;
        }
        self.server.as_ref().map(Server::remaining)
    }

    pub fn ready(&self) -> bool {
        #[cfg(test)]
        if self.mock.is_some() {
            return matches!(self.state, Connection::Ready { .. });
        }
        self.server
            .as_ref()
            .is_some_and(|s| s.active(self.generation))
    }

    fn listen(&mut self, pair: Option<Pair>) {
        match Server::start(self.file.clone(), pair) {
            Ok((server, state)) => {
                self.server = Some(server);
                self.set(state);
            }
            Err(_) => self.set(Connection::Conflict),
        }
    }

    pub fn pair(&mut self) {
        if self.state == Connection::Offline && self.server.is_none() {
            self.listen(None)
        }
    }

    /// Delete the local key before asking the peer to forget its copy.
    pub fn forget(&mut self) -> bool {
        let success = if let Some(server) = self.server.take() {
            server.stop(true) == Connection::Offline
        } else {
            auth::remove(self.file.as_deref()).is_ok()
        };
        self.set(if success {
            Connection::Offline
        } else {
            Connection::Conflict
        });
        success
    }

    /// Ordinary exit closes extension-owned tabs but keeps the pairing.
    pub fn close(&mut self) {
        if let Some(server) = self.server.take() {
            server.stop(false);
        }
        self.set(Connection::Offline);
    }

    pub fn send(&mut self, message: Value) -> bool {
        if !self.ready() || !valid_command(&message) {
            return false;
        }
        #[cfg(test)]
        if let Some(mock) = &mut self.mock {
            mock.commands.push(message);
            return true;
        }
        let text = message.to_string();
        text.len() <= MAX_MESSAGE
            && self
                .server
                .as_ref()
                .is_some_and(|s| s.send(self.generation, text))
    }

    pub fn poll(&mut self) -> Option<Event> {
        #[cfg(test)]
        if let Some(mock) = &mut self.mock {
            return mock.incoming.pop_front();
        }
        if std::mem::take(&mut self.change) {
            return Some(Event::Connection);
        }
        loop {
            let server = self.server.as_ref()?;
            match server.poll() {
                Ok(Update::Connection(generation, state)) => {
                    if generation != 0 && !server.active(generation) {
                        continue;
                    }
                    self.generation = generation;
                    self.state = state;
                    return Some(Event::Connection);
                }
                Ok(Update::Media(generation, report)) => {
                    if self.generation == generation && server.active(generation) {
                        return Some(Event::Media(report));
                    }
                }
                Err(TryRecvError::Empty) => return None,
                Err(TryRecvError::Disconnected) => {
                    self.expired = self.remaining() == Some(0);
                    self.state = self.server.take()?.stop(false);
                    self.generation = 0;
                    return Some(Event::Connection);
                }
            }
        }
    }
}

impl Drop for Companion {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
impl Companion {
    pub fn mock() -> Self {
        let mut c = Self::offline();
        c.state = Connection::Ready {
            browser: "Firefox",
            temporary: true,
        };
        c.mock = Some(Mock::default());
        c
    }
    pub fn take_commands(&mut self) -> Vec<Value> {
        std::mem::take(&mut self.mock.as_mut().unwrap().commands)
    }
    pub fn inject(&mut self, event: Event) {
        self.mock.as_mut().unwrap().incoming.push_back(event);
    }
}
