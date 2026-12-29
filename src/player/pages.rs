//! A web track identifies a watch page. No media, artwork or shortcut target
//! is fetched here. Reconstruct the complete outgoing URL from validated IDs.
use super::Track;
use crate::i18n::t as tr;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};
use url::Url;

#[cfg(any(windows, test))]
pub(crate) mod browser;
mod csv;
mod html;

const LIMIT: usize = 5000;
pub(crate) const MAX_INPUT: usize = 4 * 1024 * 1024;
const INVALID: &str = "対応する動画の HTTPS リンクを入力してください。";
const PLAYLIST: &str = "リストの URL だけでは取り込めません。動画を複数選択してコピーするか、CSV・HTML を追加してください。";
const TOO_MANY: &str = "一度に追加できる動画は 5,000 件までです。";
const TOO_LARGE: &str = "CSV・HTML は 1 ファイル 4 MiB までです。";
const UNREADABLE: &str = "CSV・HTML を読み込めません。ファイルとアクセス権を確認してください。";
const NO_LINKS: &str = "CSV・HTML に対応する動画が見つかりません。";
const NONLOCAL: &str = "この PC に保存したファイルを選択してください。";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Web {
    pub url: String,
    pub name: String,
    pub seconds: f64,
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit())
}

// Same grammar as Companion's desktop/entry.cjs, including decimal seconds.
fn seconds(raw: &str) -> f64 {
    let raw = raw.to_ascii_lowercase();
    let mut s = raw.as_str();
    let mut result = 0.;
    for (unit, scale) in [('h', 3600.), ('m', 60.)] {
        if let Some((part, rest)) = s.split_once(unit) {
            if !digits(part) {
                return 0.;
            }
            result += part.parse::<f64>().unwrap_or_default() * scale;
            s = rest;
        }
    }
    if !s.is_empty() {
        let part = s.strip_suffix('s').unwrap_or(s);
        if !digits(part)
            && !part
                .split_once('.')
                .is_some_and(|(a, b)| digits(a) && digits(b))
        {
            return 0.;
        }
        result += part.parse::<f64>().unwrap_or_default();
    }
    if result < 1e7 {
        result
    } else {
        0.
    }
}

fn bili_locale(raw: &str) -> bool {
    let language = if let Some((language, region)) = raw.split_once('-') {
        if !(2..=4).contains(&region.len()) || !region.bytes().all(|c| c.is_ascii_alphabetic()) {
            return false;
        }
        language
    } else {
        raw
    };
    (2..=3).contains(&language.len()) && language.bytes().all(|c| c.is_ascii_lowercase())
}

fn watch(input: &Url) -> Option<(String, String)> {
    let host = input.host_str()?;
    let path = input.path().strip_prefix('/')?;
    let trimmed = path.strip_suffix('/').unwrap_or(path);
    match host {
        "youtube.com" | "www.youtube.com" | "m.youtube.com" | "music.youtube.com" | "youtu.be" => {
            let id = if host == "youtu.be" {
                path.into()
            } else if path == "watch" {
                input.query_pairs().find(|(k, _)| k == "v")?.1
            } else {
                trimmed
                    .strip_prefix("shorts/")
                    .or_else(|| trimmed.strip_prefix("live/"))?
                    .into()
            };
            if id.len() != 11
                || !id
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
            {
                return None;
            }
            Some((
                format!("https://www.youtube.com/watch?v={id}"),
                format!("YouTube · {id}"),
            ))
        }
        "nicovideo.jp" | "www.nicovideo.jp" | "sp.nicovideo.jp" | "nico.ms" => {
            let id = if host == "nico.ms" {
                path
            } else {
                trimmed.strip_prefix("watch/")?
            };
            let number = ["sm", "so", "nm"]
                .iter()
                .find_map(|prefix| id.strip_prefix(prefix))
                .unwrap_or(id);
            if !digits(number) || number.len() > 15 {
                return None;
            }
            Some((
                format!("https://www.nicovideo.jp/watch/{id}"),
                trf!("ニコニコ · {id}", id = id),
            ))
        }
        "bilibili.com" | "www.bilibili.com" | "m.bilibili.com" => {
            let (first, rest) = trimmed.split_once('/')?;
            let id = if first == "video" {
                rest
            } else if bili_locale(first) {
                rest.strip_prefix("video/")?
            } else {
                return None;
            };
            if id.len() != 12
                || !id.starts_with("BV")
                || !id.bytes().all(|c| c.is_ascii_alphanumeric())
            {
                return None;
            }
            let mut parts = input.query_pairs().filter(|(k, _)| k == "p");
            let part = parts.next().map_or("1".into(), |(_, value)| value);
            if parts.next().is_some() || !digits(&part) || part.len() > 5 || part.starts_with('0') {
                return None;
            }
            let mut link = format!("https://www.bilibili.com/video/{id}/");
            let mut name = format!("Bilibili · {id}");
            if part != "1" {
                link.push_str(&format!("?p={part}"));
                name.push_str(&format!(" P{part}"));
            }
            Some((link, name))
        }
        _ => None,
    }
}

fn secure_url(raw: &str) -> Option<Url> {
    let raw = raw.trim();
    if raw.len() > 65536 || raw.contains(['\0', '\r', '\n', '\t', '\\']) {
        return None;
    }
    let input = Url::parse(raw).ok()?;
    if input.scheme() != "https"
        || !input.username().is_empty()
        || input.password().is_some()
        || input.port().is_some()
    {
        return None;
    }
    Some(input)
}

pub fn page(raw: &str) -> Option<Track> {
    let input = secure_url(raw)?;
    let (url, name) = watch(&input)?;
    let query = |key: &str| input.query_pairs().find(|(k, _)| k == key).map(|(_, v)| v);
    let start = ["t", "start", "from"]
        .iter()
        .find_map(|k| query(k).filter(|v| !v.is_empty()))
        .or_else(|| {
            url::form_urlencoded::parse(input.fragment()?.as_bytes())
                .find(|(k, _)| k == "t")
                .map(|(_, v)| v)
        })
        .map_or(0., |s| seconds(&s));
    let end = query("end").map_or(0., |s| seconds(&s));
    Some(Track {
        web: Some(Box::new(Web {
            url,
            name,
            seconds: 0.,
        })),
        start,
        end: if end > start { end } else { 0. },
        ..Track::default()
    })
}

pub fn canonical(url: &str) -> bool {
    page(url).is_some_and(|track| track.url() == Some(url))
}

fn playlist(raw: &str) -> bool {
    let Some(input) = secure_url(raw) else {
        return false;
    };
    match input.host_str() {
        Some("youtube.com" | "www.youtube.com" | "m.youtube.com" | "music.youtube.com") => {
            matches!(input.path().trim_end_matches('/'), "/playlist" | "/watch")
                && input
                    .query_pairs()
                    .any(|(k, v)| k == "list" && !v.is_empty())
        }
        Some("nicovideo.jp" | "www.nicovideo.jp" | "sp.nicovideo.jp") => {
            input.path().contains("/mylist/")
        }
        _ => false,
    }
}

/// Direct text entry is transactional. Unlike a browser selection, it may
/// deliberately list the same video several times with different clips.
pub fn entered(text: &str) -> Result<Vec<Track>, &'static str> {
    let mut result = Vec::new();
    for word in text.split_whitespace() {
        if result.len() == LIMIT {
            return Err(tr(TOO_MANY));
        }
        let Some(track) = page(word) else {
            return Err(if playlist(word) {
                tr(PLAYLIST)
            } else {
                tr(INVALID)
            });
        };
        result.push(track);
    }
    if result.is_empty() {
        Err(tr(INVALID))
    } else {
        Ok(result)
    }
}

/// Recreate the editable URL list from validated watch pages only.
/// Time hints remain intact until the player applies the user's start preference.
pub(crate) fn editable(tracks: &[Track]) -> String {
    use std::fmt::Write;
    let mut text = String::new();
    for track in tracks {
        let Some(url) = track.url() else { continue };
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(url);
        let mut sep = if url.contains('?') { '&' } else { '?' };
        for (key, seconds) in [("t", track.start), ("end", track.end)] {
            if seconds > 0. {
                let _ = write!(text, "{sep}{key}={seconds}");
                sep = '&';
            }
        }
    }
    text
}

/// Deduplication is scoped to one import. A later duplicate may supply the
/// missing title of a thumbnail link but must not replace its clip or position.
#[derive(Default)]
struct Batch {
    tracks: Vec<Track>,
    seen: HashMap<String, usize>,
    playlist: bool,
    overflow: bool,
    // Includes duplicates. A file consisting of already-seen links is valid.
    recognized: usize,
}

impl Batch {
    fn push(&mut self, mut track: Track, title: &str) {
        let Some(web) = track.web.as_mut() else {
            return;
        };
        self.recognized += 1;
        let title = title.trim();
        let title =
            if title.is_empty() || title.starts_with("https://") || title.starts_with("http://") {
                String::new()
            } else {
                title
                    .chars()
                    .filter(|c| {
                        !c.is_control()
                            && !matches!(c,'\u{202A}'..='\u{202E}'|'\u{2066}'..='\u{2069}')
                    })
                    .take(200)
                    .collect()
            };
        if let Some(index) = self.seen.get(&web.url) {
            if !title.is_empty() {
                if let Some(first) = self.tracks[*index].web.as_mut() {
                    if first.name == web.name {
                        first.name = title;
                    }
                }
            }
            return;
        }
        if self.tracks.len() == LIMIT {
            self.overflow = true;
            return;
        }
        if !title.is_empty() {
            web.name = title;
        }
        self.seen.insert(web.url.clone(), self.tracks.len());
        self.tracks.push(track);
    }
    fn link(&mut self, raw: &str, title: &str) {
        let raw = raw.trim();
        if !raw
            .as_bytes()
            .get(..6)
            .is_some_and(|s| s.eq_ignore_ascii_case(b"https:"))
        {
            return;
        }
        if let Some(track) = page(raw) {
            self.push(track, title);
        } else if !self.playlist && (raw.contains("list=") || raw.contains("/mylist/")) {
            self.playlist |= playlist(raw);
        }
    }
}

/// Check the path syntax before any directory walk or metadata lookup.
pub(crate) fn local_path(path: &Path) -> bool {
    use std::path::{Component, Prefix};
    if let Some(Component::Prefix(prefix)) = path.components().next() {
        return matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_));
    }
    // Reject UNC-like or incomplete network paths even if the platform's
    // path parser did not classify them as a Windows prefix.
    !matches!(
        path.as_os_str().as_encoded_bytes(),
        [b'/' | b'\\', b'/' | b'\\', ..]
    )
}

fn read_local(path: &Path, limit: usize) -> Result<Vec<u8>, &'static str> {
    // Called only after local_path. Never follow a symlink to a playlist.
    let stat = path.symlink_metadata().map_err(|_| tr(UNREADABLE))?;
    if !stat.is_file() {
        return Err(tr(UNREADABLE));
    }
    if stat.len() > limit as u64 {
        return Err(tr(TOO_LARGE));
    }
    let f = File::open(path).map_err(|_| tr(UNREADABLE))?;
    if !f.metadata().map_err(|_| tr(UNREADABLE))?.is_file() {
        return Err(tr(UNREADABLE));
    }
    let mut bytes = Vec::new();
    f.take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| tr(UNREADABLE))?;
    if bytes.len() > limit {
        return Err(tr(TOO_LARGE));
    }
    Ok(bytes)
}

/// Only explicit local files are imported. Playlist text never supplies
/// another filesystem path, a command, a thumbnail or an outbound request.
pub fn local_rows(files: Vec<PathBuf>) -> Result<Vec<Track>, &'static str> {
    let mut media = Vec::new();
    let mut pages = Batch::default();
    for path in files {
        if !local_path(&path) {
            return Err(tr(NONLOCAL));
        }
        if crate::supported(&path) {
            if path.metadata().is_ok_and(|m| m.is_file() && m.len() > 0) {
                media.push(path.into());
            }
            continue;
        }
        let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
            continue;
        };
        match ext.to_ascii_lowercase().as_str() {
            "url" => {
                if let Some(track) = read_local(&path, 65536)
                    .ok()
                    .and_then(|bytes| shortcut_bytes(&bytes))
                {
                    pages.push(track, "");
                }
            }
            "csv" | "htm" | "html" => {
                let text = decode(&read_local(&path, MAX_INPUT)?);
                let before = pages.recognized;
                pages.playlist = false;
                if ext.eq_ignore_ascii_case("csv") {
                    csv::read(&text, &mut pages)
                } else {
                    html::read(&text, &mut pages)
                }
                if pages.recognized == before {
                    return Err(if pages.playlist {
                        tr(PLAYLIST)
                    } else {
                        tr(NO_LINKS)
                    });
                }
            }
            _ => (),
        }
        if pages.overflow {
            return Err(tr(TOO_MANY));
        }
    }
    media.extend(pages.tracks);
    Ok(media)
}

fn decode(bytes: &[u8]) -> String {
    match bytes {
        [0xff, 0xfe, rest @ ..] | [0xfe, 0xff, rest @ ..] => {
            let decode = if bytes[0] == 0xff {
                u16::from_le_bytes
            } else {
                u16::from_be_bytes
            };
            String::from_utf16_lossy(
                &rest
                    .chunks_exact(2)
                    .map(|pair| decode([pair[0], pair[1]]))
                    .collect::<Vec<_>>(),
            )
        }
        _ => String::from_utf8_lossy(bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(bytes))
            .into_owned(),
    }
}

fn shortcut_bytes(bytes: &[u8]) -> Option<Track> {
    if bytes.len() > 65536 {
        return None;
    }
    let text = decode(bytes);
    let mut active = false;
    for line in text.split(['\r', '\n']).map(str::trim) {
        if line.starts_with('[') {
            active = line.eq_ignore_ascii_case("[InternetShortcut]");
        } else if active {
            if let Some((key, value)) = line.split_once('=') {
                if key.trim().eq_ignore_ascii_case("URL") {
                    return page(value);
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn watch_pages_keep_video_and_optional_part_only() {
        for raw in [
            "https://youtu.be/abcdefghijk?si=abc",
            "https://m.youtube.com/shorts/abcdefghijk/",
            "https://youtube.com/live/abcdefghijk",
            "https://music.youtube.com/watch?v=abcdefghijk",
            "https://www.youtube.com:443/watch?list=ll&v=abcdefghijk&t=17",
        ] {
            let url = page(raw).unwrap().source();
            assert_eq!(url, "https://www.youtube.com/watch?v=abcdefghijk");
            assert!(canonical(&url));
            assert!(!canonical(raw));
        }
        assert_eq!(
            page("https://nico.ms/so12345?ref=hello").unwrap().source(),
            "https://www.nicovideo.jp/watch/so12345"
        );
        for locale in ["", "ja/", "en/", "zh-Hant/", "zh-CN/", "ko/"] {
            let raw=format!("https://m.bilibili.com/{locale}video/BV1xx411c7mD?p=2&t=64&end=73&share_source=abc");
            let item = page(&raw).unwrap();
            assert_eq!(
                item.url(),
                Some("https://www.bilibili.com/video/BV1xx411c7mD/?p=2")
            );
            assert_eq!((item.start, item.end), (64., 73.));
            assert_eq!(item.title(), "Bilibili · BV1xx411c7mD P2");
            assert!(canonical(&item.source()));
        }
    }

    #[test]
    fn invalid_pages_and_ambiguous_parts_do_not_become_tracks() {
        for raw in [
            "file:///C:/local",
            "http://youtu.be/abcdefghijk",
            "https://youtube.com.example.com/watch?v=abcdefghijk",
            "https://youtube.com@localhost/watch?v=abcdefghijk",
            "https://user:pw@www.youtube.com/watch?v=abcdefghijk",
            "https://youtu.be:444/abcdefghijk",
            "https://www.nicovideo.jp/watch/foo",
            "https://sp.nicovideo.jp/watch/so1234567890123456",
            "https://youtube.com/watch?v=tooshort",
            "https://youtu.be/abcdefghij%2F",
            "https://www.bilibili.com/video/BV1xx411c7mD/?p=2&p=2",
            "https://www.bilibili.com/video/BV1xx411c7mD/?p=01",
            "https://www.bilibili.com/video/BV1xx411c7mD/?p=100000",
            "https://www.bilibili.com/video/av1xx411c7mD/",
            "https://b23.tv/BV1xx411c7mD",
            "https://live.bilibili.com/1",
        ] {
            assert!(page(raw).is_none(), "{raw}");
        }
    }

    #[test]
    fn link_order_timestamps_and_duplicates() {
        let mut selection = browser::Selection::default();
        selection.offer(browser::Format::Plain, "https://nico.ms/123?t=1h2m3.4s&start=9&end=1h2m4s\r\nhttps://youtu.be/0123_ab-cde#t=2.1\nhttps://www.nicovideo.jp/watch/123?t=4".into());
        let rows = selection.tracks(vec![]).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!((rows[0].start, rows[0].end), (3723.4, 3724.));
        assert_eq!(rows[1].start, 2.1);
        assert_eq!(page("https://nico.ms/so1?from=3&end=2").unwrap().end, 0.);
        for invalid in ["1h2s3", "1e3", "1.2.3", "1.2m", "1ms", "1h-2m", "10000000"] {
            assert_eq!(seconds(invalid), 0.);
        }
    }

    #[test]
    fn explicit_entry_preserves_duplicates_and_refuses_partial_edits() {
        let rows = entered("https://youtu.be/abcdefghijk?t=11 https://www.youtube.com/watch?list=PL1&autoplay=1&v=abcdefghijk&t=21").unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].url(), rows[1].url());
        assert_eq!((rows[0].start, rows[1].start), (11., 21.));
        assert!(entered("https://nico.ms/sm1 invalid").is_err());
        assert_eq!(
            entered("https://music.youtube.com/playlist?list=PL1").unwrap_err(),
            PLAYLIST
        );
        assert_eq!(
            entered("https://www.youtube.com/watch?list=PL1").unwrap_err(),
            PLAYLIST
        );
        assert_eq!(
            entered("https://www.youtube.com.example.org/playlist?list=PL1").unwrap_err(),
            INVALID
        );
    }

    fn temp_dir() -> PathBuf {
        use std::{
            env, fs,
            time::{SystemTime, UNIX_EPOCH},
        };
        let dir = env::temp_dir().join(format!(
            "mimi-link-import-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        dir
    }

    #[test]
    fn local_checks_precede_filesystem_access() {
        assert!(local_path(Path::new("list.csv")));
        assert!(local_path(Path::new(r"C:\lists\list.html")));
        for path in [
            r"\\server\share\list.csv",
            "//host/files/song.mp3",
            r"\\?\UNC\host\share\file.htm",
            r"\\.\device",
        ] {
            assert!(!local_path(Path::new(path)));
            assert_eq!(local_rows(vec![path.into()]).unwrap_err(), NONLOCAL);
        }
    }

    #[test]
    fn local_playlist_errors_abort_the_batch_before_adding_any_rows() {
        use std::fs;
        let dir = temp_dir();
        let media = dir.join("example.wav");
        let csv = dir.join("unreadable.csv");
        let html = dir.join("large.htm");
        fs::write(&media, b"test").unwrap();
        assert_eq!(
            local_rows(vec![media.clone(), csv.clone()]).unwrap_err(),
            UNREADABLE
        );
        fs::write(&csv, b"Playlist ID,Title\nabcdefghijk,Not a video").unwrap();
        assert_eq!(local_rows(vec![csv]).unwrap_err(), NO_LINKS);
        File::create(&html)
            .unwrap()
            .set_len(MAX_INPUT as u64 + 1)
            .unwrap();
        assert_eq!(
            local_rows(vec![media.clone(), html]).unwrap_err(),
            TOO_LARGE
        );
        assert_eq!(
            local_rows(vec![media, dir.join("missing.url"), dir.join("ignore.txt")])
                .unwrap()
                .len(),
            1
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn exactly_five_thousand_unique_links_fit_but_an_extra_one_returns_no_rows() {
        use std::fs;
        let dir = temp_dir();
        let csv = dir.join("list.csv");
        let html = dir.join("more.html");
        let mut text = String::from("Video ID,Time Added\n");
        for i in 0..LIMIT {
            text.push_str(&format!("{i:011},2026\n"));
        }
        fs::write(&csv, text).unwrap();
        fs::write(&html, r#"<a href="/watch?v=00000000000">Duplicate</a>"#).unwrap();
        assert_eq!(
            local_rows(vec![csv.clone(), html.clone()]).unwrap().len(),
            LIMIT
        );
        fs::write(&html, r#"<a href="/watch/sm91">Another</a>"#).unwrap();
        assert_eq!(local_rows(vec![csv, html]).unwrap_err(), TOO_MANY);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn mixed_input_keeps_media_first_and_resets_deduplication_on_the_next_drop() {
        use std::fs;
        let dir = temp_dir();
        let audio = dir.join("test.mp3");
        let html = dir.join("videos.HTML");
        let csv = dir.join("list.CSV");
        let shortcut = dir.join("video.URL");
        let image = dir.join("thumb.png");
        fs::write(&audio, b"test").unwrap();
        fs::write(&image, b"test").unwrap();
        fs::write(
            &html,
            r#"<a href="/watch/sm7?t=8">雨</a><a href="https://youtu.be/abcdefghijk">音</a>"#,
        )
        .unwrap();
        fs::write(
            &csv,
            "Video ID,Time Added
abcdefghijk,2025
01234567890,2025",
        )
        .unwrap();
        fs::write(
            &shortcut,
            "[InternetShortcut]
URL=https://nico.ms/sm7",
        )
        .unwrap();
        let files = vec![
            html,
            image.clone(),
            audio.clone(),
            csv,
            shortcut.clone(),
            dir.clone(),
        ];
        for _ in 0..2 {
            let result = local_rows(files.clone()).unwrap();
            assert_eq!(result.len(), 4);
            assert_eq!(result[0].path, audio);
            assert_eq!(result[1].title(), "雨");
            assert_eq!(result[1].start, 8.);
            assert_eq!(result[2].title(), "音");
            assert_eq!(
                result[3].url(),
                Some("https://www.youtube.com/watch?v=01234567890")
            );
        }
        let mut selection = browser::Selection::default();
        selection.offer(browser::Format::UriList, "https://nico.ms/sm5".into());
        let rows = selection
            .tracks(vec![image, shortcut, audio.clone()])
            .unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].path, audio);
        assert_eq!(rows[1].url(), Some("https://www.nicovideo.jp/watch/sm5"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn shortcuts_only_read_the_url_value_in_the_correct_section() {
        let text="[Other]\rURL=https://nico.ms/sm98\r\n[InternetShortcut]\nIconFile=https://nico.ms/sm99\nURL = https://nico.ms/sm7 ";
        let bytes = text.as_bytes();
        let mut le = vec![0xff, 0xfe];
        let mut be = vec![0xfe, 0xff];
        le.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
        be.extend(text.encode_utf16().flat_map(u16::to_be_bytes));
        for data in [bytes, &le, &be] {
            assert_eq!(shortcut_bytes(data).unwrap().title(), "ニコニコ · sm7");
        }
        le.resize(65537, 0);
        assert!(shortcut_bytes(&le).is_none());
        assert!(shortcut_bytes(b"[InternetShortcut]\n[Other]\nURL=https://nico.ms/123").is_none());
    }
}
