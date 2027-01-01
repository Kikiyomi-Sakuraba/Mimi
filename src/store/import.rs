//! Read-only conversion of the explicitly selected Electron playlists.v1.json.
//! No media paths are opened or resolved during import. Invalid or unsupported
//! lists are skipped atomically so a missing row cannot shift a set's boundaries.
use super::{Equalizer, Item, Lane, Snapshot, Track, MAX};
use crate::art;
use crate::i18n::t as tr;
use serde::{
    de::{self, SeqAccess, Visitor},
    Deserialize, Deserializer,
};
use serde_json::value::RawValue;
use std::{
    fmt,
    fs::File,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Folders {
    pub lists: Vec<String>,
    pub sets: Vec<String>,
}
pub fn read(path: &Path) -> Result<(Vec<Item>, usize, Folders), String> {
    let info = path.metadata().map_err(|e| e.to_string())?;
    if !info.is_file() || info.len() > MAX {
        return Err(tr("32 MiB 以下の playlists.v1.json を選択してください").into());
    }
    let mut data = Vec::new();
    File::open(path)
        .and_then(|f| f.take(MAX + 1).read_to_end(&mut data))
        .map_err(|e| e.to_string())?;
    let (items, n) = parse(&data)?;
    #[derive(Deserialize)]
    struct Header {
        folders: Option<Folders>,
    }
    let folders =
        serde_json::from_slice::<Header>(data.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&data))
            .ok()
            .and_then(|h| h.folders)
            .unwrap_or_default();
    Ok((items, n, folders))
}

#[derive(Deserialize)]
struct Library<'a> {
    version: u32,
    #[serde(borrow)]
    lists: &'a RawValue,
}

// Count serialized bytes without building a second copy of a large catalog.
struct Budget(usize);
impl Write for Budget {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.0 = self
            .0
            .checked_sub(data.len())
            .ok_or_else(|| io::Error::other(tr("変換後のデータが大きすぎます")))?;
        Ok(data.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn parse(bytes: &[u8]) -> Result<(Vec<Item>, usize), String> {
    if bytes.len() as u64 > MAX {
        return Err(tr("取り込むファイルが大きすぎます").into());
    }
    let bytes = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(bytes);
    let lib: Library = serde_json::from_slice(bytes)
        .map_err(|_| tr("Mimi のプレイリスト形式を確認してください"))?;
    if lib.version != 1 {
        return Err(tr("未対応のプレイリストのバージョンです").into());
    }
    // Borrow one raw list at a time so an unsupported item doesn't invalidate
    // other lists. Bound the converted catalog too, since demo paths expand.
    struct Lists;
    impl<'de> Visitor<'de> for Lists {
        type Value = (Vec<Item>, usize);
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("an array of playlists")
        }
        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
            let mut items = Vec::new();
            let mut skipped = 0;
            let mut budget = Budget(MAX as usize);
            while let Some(raw) = seq.next_element::<&RawValue>()? {
                let Some(item) = serde_json::from_str::<List>(raw.get())
                    .ok()
                    .and_then(List::convert)
                else {
                    skipped += 1;
                    continue;
                };
                serde_json::to_writer(&mut budget, &item).map_err(de::Error::custom)?;
                items.push(item);
            }
            Ok((items, skipped))
        }
    }
    let mut parser = serde_json::Deserializer::from_str(lib.lists.get());
    parser
        .deserialize_seq(Lists)
        .map_err(|e| trf!("リストを取り込めません　{e}", e = e))
}

// A tiny invalid object repeated millions of times can otherwise allocate a
// full-sized Source for every row before the first one is validated. Retain
// borrowed slices, and reject arrays that cannot possibly fit in Native's
// storage limit (each serialized track takes more than 64 bytes).
fn entries<'de, D: Deserializer<'de>, const N: usize>(
    de: D,
) -> Result<Vec<&'de RawValue>, D::Error> {
    struct Entries<const N: usize>;
    impl<'de, const N: usize> Visitor<'de> for Entries<N> {
        type Value = Vec<&'de RawValue>;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("a bounded array")
        }
        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
            let mut rows = Vec::new();
            while let Some(value) = seq.next_element::<&RawValue>()? {
                if rows.len() == N {
                    return Err(de::Error::custom(tr("項目数が上限を超えました")));
                }
                rows.push(value);
            }
            Ok(rows)
        }
    }
    de.deserialize_seq(Entries::<N>)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct List<'a> {
    #[serde(rename = "id")]
    _id: Option<String>,
    name: String,
    #[serde(default)]
    folder: String,
    #[serde(borrow, deserialize_with = "entries::<_,{MAX as usize / 64}>")]
    q: Vec<&'a RawValue>,
    eq: Option<Equalizer>,
    #[serde(borrow)]
    mix: Option<&'a RawValue>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
struct Clip {
    start: f64,
    end: f64,
    tail: f64,
    fade_in: f64,
    fade_out: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Source {
    file: Option<String>,
    #[serde(default)]
    alias: String,
    clip: Option<Clip>,
    #[serde(default)]
    sample: bool,
    art: Option<usize>,
    #[serde(default)]
    offline: bool,
    #[serde(rename = "size")]
    _size: Option<u64>,
    #[serde(rename = "mtime")]
    _mtime: Option<f64>,
    #[serde(rename = "name")]
    name: Option<String>,
    #[serde(rename = "sec")]
    sec: Option<f64>,
    web: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Mix {
    length: usize,
    #[serde(default)]
    i: i64,
    #[serde(default)]
    time: f64,
    #[serde(default)]
    playing: bool,
    vol: Option<f64>,
    #[serde(default)]
    balance: f64,
    #[serde(default)]
    flip: bool,
    #[serde(default)]
    mono: bool,
    #[serde(default, rename = "loop")]
    repeat: u8,
    eq: Option<Equalizer>,
    base: Option<Equalizer>,
}

fn label(s: &str, max: usize) -> Option<String> {
    let text = s.trim();
    (text.encode_utf16().count() <= max && !text.chars().any(char::is_control))
        .then(|| text.to_owned())
}

// Accept local drive paths only on Windows. Never interpret a page, a relative
// path, UNC, a device name or an alternate data stream as a local recording.
fn local_file(s: String) -> Option<PathBuf> {
    if s.encode_utf16().count() > 32767 || s.chars().any(char::is_control) {
        return None;
    }
    let bytes = s.as_bytes();
    let parts = if bytes.len() >= 4
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && matches!(bytes[2], b'/' | b'\\')
    {
        &s[3..]
    } else if cfg!(unix) && s.starts_with('/') {
        // The Linux build can also open the local paths emitted by Electron tests.
        &s[1..]
    } else {
        return None;
    };
    for part in parts.split(['/', '\\']) {
        if part.is_empty()
            || part.ends_with([' ', '.'])
            || part.contains(['<', '>', ':', '"', '|', '?', '*'])
        {
            return None;
        }
        let stem = part.split('.').next()?.trim_end().to_ascii_uppercase();
        if matches!(
            stem.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
        ) || ["COM", "LPT"].iter().any(|p| {
            stem.strip_prefix(p)
                .is_some_and(|n| n.chars().count() == 1 && "0123456789¹²³".contains(n))
        }) {
            return None;
        }
    }
    let (_, ext) = s.rsplit_once('.')?;
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "wav"
            | "mp3"
            | "flac"
            | "ogg"
            | "oga"
            | "aac"
            | "m4a"
            | "mp4"
            | "m4v"
            | "mov"
            | "mkv"
            | "webm"
    )
    .then(|| PathBuf::from(s))
}

impl Source {
    fn convert(self) -> Option<Track> {
        // Native cannot guarantee the original anti-drive-reuse stamp check
        // for rows explicitly marked offline. Leave those in the source.
        if self.offline {
            return None;
        }
        let alias = label(&self.alias, 200)?;
        let mut web = None;
        let path = match (self.file, self.sample) {
            (None, false) => {
                let mut w = crate::player::page(&self.web?)?.web?;
                if let Some(name) = self.name.filter(|n| !n.trim().is_empty()) {
                    w.name = label(&name, 200)?
                }
                w.seconds = self
                    .sec
                    .filter(|s| (0.0..1e9).contains(s))
                    .unwrap_or_default();
                web = Some(w);
                PathBuf::new()
            }
            (Some(s), false) if self.web.is_none() => local_file(s)?,
            (None, true) if self.web.is_none() => {
                let id = self.art?;
                art::NAMES.get(id)?;
                art::demo(id)
            }
            _ => return None,
        };
        let c = self.clip.unwrap_or_default();
        if c.tail < 0. || c.end < 0. || (c.tail > 0. && c.end > 0.) {
            return None;
        }
        Some(Track {
            stamp: crate::player::Stamp::import(self._size, self._mtime),
            web,
            path,
            alias,
            start: c.start,
            end: if c.tail > 0. { -c.tail } else { c.end },
            fade_in: c.fade_in,
            fade_out: c.fade_out,
            volume_pct: None,
        })
    }
}
fn equalizer(value: Option<Equalizer>) -> Equalizer {
    let mut eq = value.unwrap_or_default();
    // JS Math.round ties go toward positive infinity, including negative dB.
    eq.gains = eq.gains.map(|g| (g.clamp(-6., 6.) * 2. + 0.5).floor() / 2.);
    eq
}
impl List<'_> {
    fn convert(self) -> Option<Item> {
        let name = label(&self.name, 150)?;
        if name.is_empty() {
            return None;
        }
        let mut folder = label(&self.folder, 80)?;
        if folder == "未分類" {
            folder.clear();
        }
        let set = self.mix.is_some();
        let mix = if let Some(raw) = self.mix {
            let mut parser = serde_json::Deserializer::from_str(raw.get());
            entries::<_, 3>(&mut parser)
                .ok()?
                .into_iter()
                .map(|v| serde_json::from_str::<Mix>(v.get()).ok())
                .collect::<Option<Vec<_>>>()?
        } else {
            vec![Mix {
                length: self.q.len(),
                eq: self.eq,
                base: self.eq,
                ..Mix::default()
            }]
        };
        if !(1..=3).contains(&mix.len()) {
            return None;
        }
        let mut q = self.q.into_iter();
        let mut lanes = Vec::with_capacity(mix.len());
        let mut remaining = MAX as usize;
        for m in mix {
            // Check the original length before converting any rows, including
            // zero-length interior panes. Do not allocate using unchecked JSON.
            if m.length > q.len() {
                return None;
            }
            let mut demo = m.length > 0;
            let mut tracks = Vec::new();
            for raw in q.by_ref().take(m.length) {
                let row: Source = serde_json::from_str(raw.get()).ok()?;
                demo &= row.sample;
                let track = row.convert()?;
                remaining =
                    remaining.checked_sub(64 + track.path.as_os_str().len() + track.alias.len())?;
                tracks.push(track);
            }
            let index = (m.i.max(0) as usize).min(m.length.saturating_sub(1));
            let lane = Lane {
                collection: None,
                no_eq: !set && m.eq.is_none(),
                position: if tracks.get(index).is_some_and(Track::is_web) {
                    0.
                } else {
                    m.time.max(0.)
                },
                tracks,
                index,

                playing: m.playing && m.length != 0,
                demo,
                gain: m.vol.unwrap_or(35.).clamp(0., 100.).round() as f32 / 100.,
                pan: (m.balance.clamp(-100., 100.) / 20. + 0.5).floor() as f32 / 5.,
                swap: m.flip,
                mono: m.mono,
                cut: None,
                repeat: if m.repeat <= 2 { m.repeat } else { 0 },
                muted: false,
                remaining: false,
                eq: equalizer(m.eq),
                base: equalizer(m.base),
                remember: false,
                open: false,
            };
            lanes.push(lane);
        }
        if q.len() != 0 {
            return None;
        }
        let data = Snapshot {
            count: lanes.len(),
            lanes,
            master: None,
        };
        data.valid().then_some(Item {
            id: 0,
            name,
            folder,
            set,
            data,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn imports_local_profile_shapes_and_maps_demo_to_native() {
        // Baseline test/profile.test.js and test/session.cjs both use this
        // legacy item shape. No audio files need to be available on import.
        let song = r"D:\音声作品\休日 #1.FLAC";
        let input = json!({"version":1,"lists":[
            {"id":"1","name":"作品","folder":"休日","q":[{"file":song,"art":1}]},
            {"id":"2","name":"夜","folder":"セット","mix":[{"length":1}],"q":[{"file":song,"art":1}]},
            {"name":"星","folder":"未分類","q":[{"art":0,"sample":true}]}
        ]});
        let (items, skipped) = parse(&serde_json::to_vec(&input).unwrap()).unwrap();
        assert_eq!((items.len(), skipped), (3, 0));
        assert_eq!(items[0].folder, "休日");
        assert!(!items[0].set);
        assert_eq!(items[0].data.lanes[0].tracks[0].path, Path::new(song));
        assert!(items[1].set);
        assert_eq!(items[1].data.count, 1);
        assert!(items[2].folder.is_empty());
        assert!(items[2].data.lanes[0].demo);
        assert_eq!(items[2].data.lanes[0].tracks[0].path, art::demo(0));
        assert!(items[2].data.lanes[0].tracks[0].alias.is_empty());
    }

    #[test]
    fn flat_set_preserves_empty_middle_and_separate_clips() {
        let song = r"C:\Voice\01.wav";
        let input = json!({"version":1,"lists":[
            {"name":"Test set","q":[
                {"file":song,"size":100000,"mtime":1754321000.25,"alias":" Intro ","clip":{"start":0.3,"end":1,"tail":0,"fadeIn":0.25}},
                {"file":song,"alias":"Second","clip":{"start":1,"end":0,"tail":2,"fadeOut":0.1}},
                {"file":"D:/環境音/rain.ogg"}],
             "mix":[{"length":2,"i":9,"time":1.2,"vol":110,"balance":18,
                "flip":true,"mono":true,"loop":2,"playing":true,
                "eq":{"on":true,"gains":[1.26,8,0,0,0,0,0,0,0,0]}},
                {"length":0,"i":-1},{"length":1,"i":-2}]}
        ]});
        let (items, skipped) = parse(&serde_json::to_vec(&input).unwrap()).unwrap();
        assert_eq!(skipped, 0);
        let data = &items[0].data;
        assert_eq!(data.count, 3);
        assert!(data.master.is_none());
        assert!(data.lanes[1].tracks.is_empty());
        assert_eq!(data.lanes[2].index, 0);
        assert_eq!(data.lanes[2].tracks.len(), 1);
        let first = &data.lanes[0];
        assert_eq!(first.index, 1);
        assert_eq!(first.position, 1.2);
        assert_eq!(first.gain, 1.);
        assert_eq!(first.pan, 0.2);
        assert!(first.playing && first.mono && first.swap);
        assert_eq!(first.repeat, 2);
        assert!(first.eq.on && !first.base.on);
        assert_eq!(first.eq.gains[..2], [1.5, 6.]);
        assert_eq!(first.tracks[0].alias, "Intro");
        assert_eq!(first.tracks[0].fade_in, 0.25);
        assert_eq!(first.tracks[1].fade_out, 0.1);
        assert_eq!(first.tracks[1].end, -2.);
        assert_eq!(first.tracks[0].path, first.tracks[1].path);
    }

    #[test]
    fn mixed_web_and_local_import_skips_invalid_lists() {
        let local = json!({"file":"C:/Voice.wav"});
        let input = json!({"version":1,"lists":[
            {"name":"before","q":[local]},
            {"name":"web","q":[local,{"web":"https://youtu.be/abcdefghijk"},local],"mix":[{"length":3,"i":1}]},
            {"name":"unsafe","q":[{"web":"https://invalid.local/test"}]},
            {"name":"offline","q":[{"file":"E:/drive.wav","offline":true}]},
            {"name":"wrong total","q":[local,local],"mix":[{"length":1}]},
            {"name":"wrong span","q":[local],"mix":[{"length":9999999999_u64}]},
            {"name":"bad clip","q":[{"file":"D:/missing.M4A","clip":{"start":0,"end":1,"tail":3}}]},
            {"name":"bad demo","q":[{"sample":true,"art":8}]},
            {"name":"after","q":[local]}
        ]});
        let (items, skipped) = parse(&serde_json::to_vec(&input).unwrap()).unwrap();
        assert_eq!(skipped, 6);
        assert_eq!(
            items[1].data.lanes[0].tracks[1].url(),
            Some("https://www.youtube.com/watch?v=abcdefghijk")
        );
        assert_eq!(
            items.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(),
            ["before", "web", "after"]
        );
    }

    #[test]
    fn rejects_unrecognized_payloads_and_nonlocal_media() {
        for bytes in [
            r#"{"version":2,"lists":[]}"#,
            r#"{"version":1,"lists":{}}"#,
            r#"{"version":1,"q":[]}"#,
            "{",
        ] {
            assert!(parse(bytes.as_bytes()).is_err());
        }
        for s in [
            r"albums\a.mp3",
            r"\\server\music\a.FLAC",
            r"\\?\C:\test.wav",
            r"C:\a.wav:stream.wav",
            "D:/file.exe",
            "https://example.org/file.wav",
            "C:/../file.wav",
            "C:/AUX.wav",
            "C:/a/COM1.flac",
            "C:/x\0.flac",
            "D:relative.wav",
            "C:/a.url",
        ] {
            assert!(local_file(s.into()).is_none(), "{s}");
        }
    }
}
