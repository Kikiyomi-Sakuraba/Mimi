//! Read-only update checks. Mimi, Classic and Companion share a release feed.
//! A Mimi update needs a matching version in both its tag and portable ZIP.
use serde::{Deserialize, Serialize};
use std::{
    sync::mpsc::{self, Receiver, TryRecvError},
    time::{SystemTime, UNIX_EPOCH},
};

#[cfg(windows)]
#[path = "updates/winhttp.rs"]
mod winhttp;
#[cfg(windows)]
use winhttp::fetch;

pub const RELEASES: &str = "https://github.com/Kikiyomi-Sakuraba/Mimi/releases";
const DAY: u64 = 24 * 60 * 60;
const MAX_BODY: usize = 2 * 1024 * 1024;
const MAX_NOTES: usize = 5000;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub auto: bool,
    pub preview: bool,
    /// Unix time in seconds of the last attempt, including manual checks.
    pub last: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status<'a> {
    Idle,
    Checking,
    Unavailable,
    Current,
    Available {
        version: &'a str,
        notes: &'a str,
        preview: bool,
    },
    Error,
}

#[derive(Default)]
pub struct Checker {
    pending: Option<Receiver<Result<Releases, ()>>>,
    result: Option<Result<Releases, ()>>,
}

impl Checker {
    /// Only the startup path uses automatic=true. A manual check can retry
    /// immediately, and neither path can start a second simultaneous request.
    pub fn check(&mut self, prefs: &mut Preferences, automatic: bool) -> bool {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        self.start(prefs, automatic, now, fetch)
    }

    fn start(
        &mut self,
        prefs: &mut Preferences,
        automatic: bool,
        now: u64,
        request: fn() -> Result<Vec<u8>, ()>,
    ) -> bool {
        if self.pending.is_some()
            || (automatic
                && (!prefs.auto || (prefs.last != 0 && now.saturating_sub(prefs.last) < DAY)))
        {
            return false;
        }
        let (tx, rx) = mpsc::channel();
        if std::thread::Builder::new()
            .name("Mimi updates".into())
            .spawn(move || {
                let result = request().and_then(|bytes| Releases::parse(&bytes));
                let _ = tx.send(result);
            })
            .is_err()
        {
            self.result = Some(Err(()));
            return false;
        }
        prefs.last = now;
        self.pending = Some(rx);
        true
    }

    pub fn poll(&mut self) -> bool {
        let Some(rx) = &self.pending else {
            return false;
        };
        self.result = Some(match rx.try_recv() {
            Ok(outcome) => outcome,
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => Err(()),
        });
        self.pending = None;
        true
    }

    pub fn status(&self, preview: bool) -> Status<'_> {
        if self.pending.is_some() {
            return Status::Checking;
        }
        match &self.result {
            None => Status::Idle,
            Some(Err(())) => Status::Error,
            Some(Ok(releases)) => releases.status(preview, env!("CARGO_PKG_VERSION")),
        }
    }
}

type Version = [u32; 3];

fn version(name: &str) -> Option<Version> {
    let mut parts = name.split('.');
    let mut numbers = [0; 3];
    for n in &mut numbers {
        let part = parts.next()?;
        if !(1..=8).contains(&part.len())
            || !part.bytes().all(|b| b.is_ascii_digit())
            || (part.len() > 1 && part.starts_with('0'))
        {
            return None;
        }
        *n = part.parse().ok()?;
    }
    parts.next().is_none().then_some(numbers)
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    state: Option<String>,
    size: Option<u64>,
}
#[derive(Deserialize)]
struct Row {
    #[serde(default)]
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
    body: Option<String>,
}

impl Row {
    fn package(&self) -> Option<(Version, &str)> {
        let text = self.tag_name.strip_prefix("mimi-v")?;
        let number = version(text)?;
        let name = format!("Mimi-{text}-Portable-Windows-x64.zip");
        self.assets
            .iter()
            .any(|asset| {
                asset.name == name
                    && asset.state.as_deref() == Some("uploaded")
                    && asset.size.is_some_and(|size| size > 0)
            })
            .then_some((number, text))
    }
}

struct Release {
    number: Version,
    text: String,
    notes: String,
}

// Keep only the two newest candidates, so changing the preview switch can
// immediately update the result without another network request.
#[derive(Default)]
struct Releases {
    stable: Option<Release>,
    preview: Option<Release>,
}
impl Releases {
    fn parse(bytes: &[u8]) -> Result<Self, ()> {
        if bytes.len() > MAX_BODY {
            return Err(());
        }
        let rows: Vec<Row> = serde_json::from_slice(bytes).map_err(|_| ())?;
        if rows.len() > 100 {
            return Err(());
        }
        let mut result = Releases::default();
        for row in rows.into_iter().filter(|r| !r.draft) {
            let Some((number, text)) = row.package() else {
                continue;
            };
            let slot = if row.prerelease {
                &mut result.preview
            } else {
                &mut result.stable
            };
            if slot.as_ref().is_some_and(|v| v.number >= number) {
                continue;
            }
            let notes = row
                .body
                .as_deref()
                .unwrap_or_default()
                .chars()
                .filter(|c| {
                    *c == '\n'
                        || (!c.is_control()
                            && !matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'))
                })
                .take(MAX_NOTES)
                .collect();
            *slot = Some(Release {
                number,
                text: text.to_owned(),
                notes,
            });
        }
        Ok(result)
    }

    fn status(&self, preview: bool, current: &str) -> Status<'_> {
        let Some(current) = version(current) else {
            return Status::Error;
        };
        let (latest, preview) = match (&self.stable, &self.preview) {
            (stable, Some(candidate))
                if preview && stable.as_ref().is_none_or(|v| candidate.number > v.number) =>
            {
                (candidate, true)
            }
            (Some(stable), _) => (stable, false),
            _ => return Status::Unavailable,
        };
        if latest.number <= current {
            return Status::Current;
        }
        Status::Available {
            version: &latest.text,
            notes: &latest.notes,
            preview,
        }
    }
}

// Linux development builds use fixed arguments and no user curl configuration.
// The only response consumed is release metadata. Never follow a redirect.
#[cfg(not(windows))]
fn fetch() -> Result<Vec<u8>, ()> {
    use std::{
        io::Read,
        process::{Command, Stdio},
    };
    let mut child = Command::new("/usr/bin/curl")
        .env_clear()
        .args([
            "--disable",
            "--silent",
            "--fail",
            "--proto",
            "=https",
            "--max-redirs",
            "0",
            "--max-time",
            "10",
            "--connect-timeout",
            "4",
            "--max-filesize",
            &MAX_BODY.to_string(),
            "--user-agent",
            "Mimi-Update",
            "--write-out",
            "%{http_code}",
            "https://api.github.com/repos/Kikiyomi-Sakuraba/Mimi/releases?per_page=100",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| ())?;
    let mut bytes = Vec::new();
    // Limit the pipe independently of curl's Content-Length checks.
    let read = child
        .stdout
        .take()
        .unwrap()
        .take(MAX_BODY as u64 + 4)
        .read_to_end(&mut bytes);
    if read.is_err() || bytes.len() > MAX_BODY + 3 {
        let _ = child.kill();
    }
    if !child.wait().map_err(|_| ())?.success() || read.is_err() || !bytes.ends_with(b"200") {
        return Err(());
    }
    bytes.truncate(bytes.len() - 3);
    Ok(bytes)
}

#[cfg(test)]
#[path = "updates/tests.rs"]
mod tests;
