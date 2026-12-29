//! Single nonblocking worker, including the upgrade and proof exchange. A
//! stalled handshake cannot hold up the UI, other clients, or cancellation.
use super::{
    auth::{self, Pair},
    media, Connection, Media, MAX_MESSAGE,
};
use serde_json::{json, Value};
use std::{
    cell::Cell,
    io::{self, ErrorKind},
    net::{Ipv4Addr, TcpListener, TcpStream},
    path::PathBuf,
    rc::Rc,
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, SyncSender, TryRecvError},
        Arc,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use tungstenite::{
    handshake::{
        server::{Callback, ErrorResponse, Request, Response, ServerHandshake},
        HandshakeError, MidHandshake,
    },
    protocol::WebSocketConfig,
    Error, Message, WebSocket,
};

const PAIR_TTL: Duration = Duration::from_secs(180);
const HANDSHAKE_TTL: Duration = Duration::from_secs(5);
const PING_INTERVAL: Duration = Duration::from_secs(20);
const MAX_PENDING: usize = 6;

type Socket = WebSocket<TcpStream>;

pub(super) enum Update {
    Connection(u64, Connection),
    Media(u64, Media),
}

enum Command {
    Send(u64, String),
    Stop(bool),
}

pub(super) struct Server {
    tx: SyncSender<Command>,
    rx: Receiver<Update>,
    active: Arc<AtomicU64>,
    worker: JoinHandle<Connection>,
    deadline: Instant,
}

impl Server {
    pub fn start(file: Option<PathBuf>, saved: Option<Pair>) -> io::Result<(Self, Connection)> {
        let paired = saved.is_some();
        let mut pair = match saved {
            Some(pair) => pair,
            None => Pair {
                key: auth::nonce()?,
                port: 0,
            },
        };
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, pair.port))?;
        listener.set_nonblocking(true)?;
        pair.port = listener.local_addr()?.port();
        if pair.port < 1024 {
            return Err(ErrorKind::AddrNotAvailable.into());
        }
        let state = if paired {
            Connection::Reconnecting
        } else {
            Connection::Waiting {
                code: format!("{}-{}", pair.port, pair.key),
            }
        };
        let (tx, commands) = mpsc::sync_channel(64);
        let (events, rx) = mpsc::sync_channel(64);
        let active = Arc::new(AtomicU64::new(0));
        let mut session = Session {
            file,
            pair,
            paired,
            listener,
            commands,
            events,
            active: active.clone(),
            client: None,
            generation: 0,
        };
        let deadline = Instant::now() + PAIR_TTL;
        let worker = thread::Builder::new()
            .name("Mimi Companion".into())
            .spawn(move || {
                let result = session.run(deadline);
                session.active.store(0, Ordering::Release);
                result
            })?;
        Ok((
            Self {
                tx,
                rx,
                active,
                worker,
                deadline,
            },
            state,
        ))
    }

    pub fn remaining(&self) -> u64 {
        self.deadline
            .saturating_duration_since(Instant::now())
            .as_secs_f64()
            .ceil() as u64
    }

    pub fn active(&self, generation: u64) -> bool {
        generation != 0 && generation == self.active.load(Ordering::Acquire)
    }
    pub fn send(&self, generation: u64, text: String) -> bool {
        self.tx.try_send(Command::Send(generation, text)).is_ok()
    }
    pub fn poll(&self) -> Result<Update, TryRecvError> {
        self.rx.try_recv()
    }
    pub fn stop(self, forget: bool) -> Connection {
        let _ = self.tx.send(Command::Stop(forget));
        self.worker.join().unwrap_or(Connection::Conflict)
    }
}

fn browser(request: &Request, port: u16) -> Option<&'static str> {
    let headers = request.headers();
    if request.uri().scheme().is_some()
        || request.uri().authority().is_some()
        || request.uri().path_and_query()?.as_str() != "/mimi"
        || headers.get_all("host").iter().count() != 1
        || headers.get_all("origin").iter().count() != 1
        || headers.get("host")?.to_str().ok()? != format!("127.0.0.1:{port}")
    {
        return None;
    }
    let origin = headers.get("origin")?.to_str().ok()?.to_ascii_lowercase();
    if let Some(id) = origin.strip_prefix("moz-extension://") {
        if !id.is_empty() && id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') {
            return Some("Firefox");
        }
    }
    if let Some(id) = origin.strip_prefix("chrome-extension://") {
        if id.len() == 32 && id.bytes().all(|b| (b'a'..=b'p').contains(&b)) {
            return Some("Chrome");
        }
    }
    None
}

struct Upgrade {
    port: u16,
    browser: Rc<Cell<Option<&'static str>>>,
}

impl Callback for Upgrade {
    fn on_request(self, request: &Request, response: Response) -> Result<Response, ErrorResponse> {
        if let Some(name) = browser(request, self.port) {
            self.browser.set(Some(name));
            Ok(response)
        } else {
            let mut denied = ErrorResponse::new(None);
            *denied.status_mut() = tungstenite::http::StatusCode::FORBIDDEN;
            Err(denied)
        }
    }
}

// Tungstenite buffers a partial nonblocking write. Flush it on the next
// poll instead of resending the message and duplicating an action.
fn pending(error: &Error) -> bool {
    matches!(error,Error::Io(e) if e.kind()==ErrorKind::WouldBlock)
}
fn send(socket: &mut Socket, message: Message) -> Result<(), ()> {
    match socket.send(message) {
        Ok(()) => Ok(()),
        Err(e) if pending(&e) => Ok(()),
        Err(_) => Err(()),
    }
}
fn read(socket: &mut Socket) -> Result<Option<Message>, ()> {
    if let Err(e) = socket.flush() {
        if !pending(&e) {
            return Err(());
        }
    }
    match socket.read() {
        Ok(Message::Close(_)) => {
            // Tungstenite enqueues the peer's close acknowledgement.
            let _ = socket.flush();
            Err(())
        }
        Ok(message) => Ok(Some(message)),
        Err(e) if pending(&e) => Ok(None),
        Err(_) => Err(()),
    }
}

struct Pending {
    started: Instant,
    upgrade: Option<MidHandshake<ServerHandshake<TcpStream, Upgrade>>>,
    browser: Rc<Cell<Option<&'static str>>>,
    socket: Option<Socket>,
    challenge: Option<String>,
}

impl Pending {
    fn new(stream: TcpStream, port: u16) -> io::Result<Self> {
        stream.set_nonblocking(true)?;
        stream.set_nodelay(true)?;
        let browser = Rc::new(Cell::new(None));
        let config = WebSocketConfig::default()
            .read_buffer_size(4096)
            .write_buffer_size(0)
            .max_write_buffer_size(MAX_MESSAGE * 2)
            .max_message_size(Some(MAX_MESSAGE))
            .max_frame_size(Some(MAX_MESSAGE));
        let upgrade = ServerHandshake::start(
            stream,
            Upgrade {
                port,
                browser: browser.clone(),
            },
            Some(config),
        );
        Ok(Self {
            started: Instant::now(),
            upgrade: Some(upgrade),
            browser,
            socket: None,
            challenge: None,
        })
    }

    fn authenticate(&mut self, key: &str) -> Result<bool, ()> {
        if self.started.elapsed() >= HANDSHAKE_TTL {
            return Err(());
        }
        if let Some(upgrade) = self.upgrade.take() {
            match upgrade.handshake() {
                Ok(socket) => self.socket = Some(socket),
                Err(HandshakeError::Interrupted(mid)) => {
                    self.upgrade = Some(mid);
                    return Ok(false);
                }
                Err(_) => return Err(()),
            }
        }
        let socket = self.socket.as_mut().ok_or(())?;
        let text = match read(socket)? {
            Some(Message::Text(text)) => text,
            None | Some(Message::Ping(_) | Message::Pong(_)) => return Ok(false),
            _ => return Err(()),
        };
        let m: Value = serde_json::from_str(&text).map_err(|_| ())?;
        if let Some(challenge) = &self.challenge {
            let proof = m["proof"].as_str().ok_or(())?;
            return if auth::verify(key, challenge, proof) {
                Ok(true)
            } else {
                Err(())
            };
        }
        let hello = m["hello"]
            .as_str()
            .filter(|s| auth::valid_hex(s, 36))
            .ok_or(())?;
        let nonce = auth::nonce().map_err(|_| ())?;
        let challenge = format!("{hello}:{nonce}");
        let proof = auth::sign(key, "server", &challenge);
        send(
            socket,
            Message::text(json!({"nonce":nonce,"proof":proof}).to_string()),
        )?;
        self.challenge = Some(challenge);
        Ok(false)
    }
}

struct Client {
    socket: Socket,
    ping: Instant,
    awaiting_pong: bool,
}

impl Client {
    /// Return true only for a peer-initiated revocation.
    fn poll(&mut self, generation: u64, events: &SyncSender<Update>) -> Result<bool, ()> {
        for _ in 0..16 {
            let Some(message) = read(&mut self.socket)? else {
                break;
            };
            match message {
                Message::Pong(_) => self.awaiting_pong = false,
                Message::Ping(_) => {}
                Message::Text(text) => {
                    // Chrome MV3 sends an empty object every 20 seconds.
                    let Ok(m) = serde_json::from_str::<Value>(&text) else {
                        continue;
                    };
                    if m["op"] == "forget" {
                        return Ok(true);
                    }
                    if let Some(report) = media(&m) {
                        events
                            .try_send(Update::Media(generation, report))
                            .map_err(|_| ())?;
                    }
                }
                _ => return Err(()),
            }
        }
        if self.ping.elapsed() >= PING_INTERVAL {
            if self.awaiting_pong {
                return Err(());
            }
            send(&mut self.socket, Message::Ping(Default::default()))?;
            self.awaiting_pong = true;
            self.ping = Instant::now();
        }
        Ok(false)
    }
}

struct Session {
    file: Option<PathBuf>,
    pair: Pair,
    paired: bool,
    listener: TcpListener,
    commands: Receiver<Command>,
    events: SyncSender<Update>,
    active: Arc<AtomicU64>,
    generation: u64,
    client: Option<Client>,
}

impl Session {
    fn attach(&mut self, mut candidate: Pending) -> Result<(), ()> {
        let browser = candidate.browser.get().ok_or(())?;
        let mut socket = candidate.socket.take().ok_or(())?;
        if !self.paired {
            let challenge = candidate.challenge.ok_or(())?;
            let pair = Pair {
                port: self.pair.port,
                key: auth::sign(&self.pair.key, "pair", &challenge),
            };
            if self
                .file
                .as_ref()
                .is_some_and(|file| auth::save(file, &pair).is_ok())
            {
                self.paired = true;
                self.pair = pair;
            }
        }
        let ready = json!({"op":"ready","remember":self.paired});
        send(&mut socket, Message::text(ready.to_string()))?;
        self.client = Some(Client {
            socket,
            ping: Instant::now(),
            awaiting_pong: false,
        });
        self.generation += 1;
        self.active.store(self.generation, Ordering::Release);
        let state = Connection::Ready {
            browser,
            temporary: !self.paired,
        };
        self.events
            .try_send(Update::Connection(self.generation, state))
            .map_err(|_| ())
    }

    fn stop(&mut self, forget: bool) -> Connection {
        self.active.store(0, Ordering::Release);
        if forget && self.paired && auth::remove(self.file.as_deref()).is_err() {
            return Connection::Conflict;
        }
        if let Some(client) = self.client.as_mut() {
            if forget {
                let _ = send(&mut client.socket, Message::text(r#"{"op":"forget"}"#));
            }
            let _ = client.socket.close(None);
        }
        Connection::Offline
    }

    fn detach(&mut self) -> Option<Connection> {
        self.active.store(0, Ordering::Release);
        self.client = None;
        if !self.paired {
            return Some(Connection::Offline);
        }
        if self
            .events
            .try_send(Update::Connection(0, Connection::Reconnecting))
            .is_err()
        {
            return Some(Connection::Conflict);
        }
        None
    }

    fn run(&mut self, deadline: Instant) -> Connection {
        let mut pending = Vec::new();
        loop {
            if self.client.is_none() && !self.paired && Instant::now() >= deadline {
                return Connection::Offline;
            }
            for _ in 0..MAX_PENDING {
                match self.listener.accept() {
                    Ok((stream, addr)) => {
                        if self.client.is_none()
                            && addr.ip() == Ipv4Addr::LOCALHOST
                            && pending.len() < MAX_PENDING
                        {
                            if let Ok(item) = Pending::new(stream, self.pair.port) {
                                pending.push(item)
                            }
                        }
                    }
                    Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                    Err(e)
                        if matches!(
                            e.kind(),
                            ErrorKind::Interrupted
                                | ErrorKind::ConnectionAborted
                                | ErrorKind::ConnectionReset
                        ) =>
                    {
                        continue
                    }
                    Err(_) => return Connection::Conflict,
                }
            }
            for i in (0..pending.len()).rev() {
                match pending[i].authenticate(&self.pair.key) {
                    Ok(false) => continue,
                    Err(()) => {
                        pending.swap_remove(i);
                    }
                    Ok(true) => {
                        let winner = pending.swap_remove(i);
                        pending.clear();
                        if self.attach(winner).is_err() {
                            if let Some(state) = self.detach() {
                                return state;
                            }
                        }
                        break;
                    }
                }
            }
            if let Some(client) = &mut self.client {
                match client.poll(self.generation, &self.events) {
                    Ok(false) => {}
                    Ok(true) => return self.stop(true),
                    Err(()) => {
                        if let Some(state) = self.detach() {
                            return state;
                        }
                    }
                }
            }
            let delay = if self.client.is_some() || !pending.is_empty() {
                20
            } else {
                100
            };
            match self.commands.recv_timeout(Duration::from_millis(delay)) {
                Ok(Command::Stop(forget)) => return self.stop(forget),
                Ok(Command::Send(generation, text)) => {
                    if generation != self.generation {
                        continue;
                    }
                    if let Some(client) = self.client.as_mut() {
                        if send(&mut client.socket, Message::text(text)).is_err() {
                            if let Some(state) = self.detach() {
                                return state;
                            }
                        }
                    }
                }
                Err(RecvTimeoutError::Disconnected) => return self.stop(false),
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upgrade_requires_exact_local_host_path_and_extension_origin() {
        let check = |host: &str, uri: &str, origin: &str| {
            let request = tungstenite::http::Request::builder()
                .uri(uri)
                .header("host", host)
                .header("origin", origin)
                .body(())
                .unwrap();
            browser(&request, 12345)
        };
        let host = "127.0.0.1:12345";
        let firefox = "moz-extension://abcdef-12-34";
        let chrome = "chrome-extension://abcdefghijklmnopabcdefghijklmnop";
        assert_eq!(check(host, "/mimi", firefox), Some("Firefox"));
        assert_eq!(check(host, "/mimi", &chrome.to_uppercase()), Some("Chrome"));
        for bad in [
            "https://example.invalid",
            "moz-extension://x",
            "moz-extension://",
            "chrome-extension://aaa",
        ] {
            assert_eq!(check(host, "/mimi", bad), None)
        }
        for bad in ["/mimi/", "/mimi?x", "/other", "http://127.0.0.1:12345/mimi"] {
            assert_eq!(check(host, bad, firefox), None)
        }
        assert_eq!(check("localhost:12345", "/mimi", firefox), None);
        assert_eq!(check("127.0.0.1:12346", "/mimi", firefox), None);
    }
}
