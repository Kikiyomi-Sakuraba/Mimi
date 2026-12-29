//! Browser data is often supplied in multiple formats for a single gesture.
//! Never concatenate them. Prefer the most complete set of unique pages.
use super::{html, local_rows, Batch, Track, INVALID, MAX_INPUT, PLAYLIST, TOO_MANY};
use crate::i18n::t as tr;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Format {
    UriList,
    MozillaData,
    MozillaUrl,
    UnicodeUrl,
    UnicodeText,
    Plain,
    Html,
}

impl Format {
    /// HGLOBAL capacity can exceed the payload. Do not interpret anything
    /// following the terminator, including a second URL in unused storage.
    pub(crate) fn decode(self, bytes: &[u8]) -> Option<String> {
        let wide = matches!(self, Self::UnicodeText | Self::UnicodeUrl)
            || matches!(
                bytes,
                [0xff, 0xfe, ..] | [0xfe, 0xff, ..] | [_, 0, _, 0, ..]
            );
        if wide {
            let be = bytes.starts_with(&[0xfe, 0xff]);
            let mut units = Vec::new();
            for pair in bytes.chunks_exact(2) {
                let bytes = [pair[0], pair[1]];
                let word = if be {
                    u16::from_be_bytes(bytes)
                } else {
                    u16::from_le_bytes(bytes)
                };
                if word == 0 {
                    break;
                }
                if units.len() >= MAX_INPUT / 2 {
                    return None;
                }
                units.push(word);
            }
            let units = units.strip_prefix(&[0xfeff]).unwrap_or(&units);
            String::from_utf16(units).ok()
        } else {
            let bytes = bytes.split(|&b| b == 0).next()?;
            if bytes.len() > MAX_INPUT {
                return None;
            }
            std::str::from_utf8(bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(bytes))
                .ok()
                .map(str::to_owned)
        }
    }
}

// CF_HTML offsets are byte offsets from the start of the UTF-8 payload, not
// character indices. Only the selected fragment is eligible for import.
fn fragment(raw: &str) -> Option<&str> {
    if raw.starts_with("Version:") {
        let offset = |field: &str| {
            raw.lines()
                .take(12)
                .find_map(|line| line.strip_prefix(field))?
                .trim()
                .parse::<usize>()
                .ok()
        };
        if let (Some(start), Some(end)) = (offset("StartFragment:"), offset("EndFragment:")) {
            return raw.get(start..end);
        }
    }
    if let Some((_, after)) = raw.split_once("<!--StartFragment-->") {
        return after
            .split_once("<!--EndFragment-->")
            .map(|(selected, _)| selected);
    }
    (!raw.starts_with("Version:")).then_some(raw)
}

/// Preserve editable plain text verbatim. Rich selections also carry titles
/// which the preview can display before connecting to the browser.
pub(crate) enum Input {
    Text(String),
    Tracks(Vec<Track>),
}

#[derive(Default)]
pub(crate) struct Selection {
    best: Batch,
    plain: Option<String>,
    rich: bool,
    playlist: bool,
}

impl Selection {
    pub(crate) fn offer(&mut self, format: Format, text: String) {
        let mut batch = Batch::default();
        match format {
            Format::Html => {
                let Some(input) = fragment(&text) else {
                    return;
                };
                html::read(input, &mut batch);
            }
            Format::UriList => {
                for line in text.split(['\r', '\n']).map(str::trim) {
                    if !line.starts_with('#') {
                        batch.link(line, "");
                    }
                    if batch.overflow {
                        break;
                    }
                }
            }
            Format::MozillaUrl => {
                let input = text.replace("\r\n", "\n");
                let mut lines = input.split(['\r', '\n']);
                while let Some(url) = lines.next() {
                    let title = lines.next().unwrap_or_default();
                    batch.link(url, title);
                    if batch.overflow {
                        break;
                    }
                }
            }
            Format::UnicodeUrl => batch.link(text.lines().next().unwrap_or_default(), ""),
            Format::MozillaData | Format::Plain | Format::UnicodeText => {
                for word in text.split_whitespace() {
                    batch.link(word, "");
                    if batch.overflow {
                        break;
                    }
                }
                if format != Format::MozillaData && self.plain.is_none() {
                    self.plain = Some(text);
                }
            }
        }
        self.rich |=
            !matches!(format, Format::Plain | Format::UnicodeText) && !batch.tracks.is_empty();
        self.playlist |= batch.playlist;
        if batch.tracks.len() > self.best.tracks.len() || batch.overflow {
            self.best = batch;
        }
    }

    pub(crate) fn has_links(&self) -> bool {
        !self.best.tracks.is_empty()
    }

    pub(crate) fn has_playlist(&self) -> bool {
        self.playlist
    }

    /// An accepted browser representation supersedes any duplicate virtual
    /// shortcuts or thumbnail files. Explicit local audio files still go first.
    pub(crate) fn tracks(self, mut files: Vec<PathBuf>) -> Result<Vec<Track>, &'static str> {
        if self.best.overflow {
            return Err(tr(TOO_MANY));
        }
        if self.has_links() {
            files.retain(|p| crate::supported(p));
        }
        let mut result = local_rows(files)?;
        result.extend(self.best.tracks);
        if result.is_empty() {
            return Err(if self.playlist {
                tr(PLAYLIST)
            } else {
                tr(INVALID)
            });
        }
        Ok(result)
    }

    pub(crate) fn input(mut self, files: Vec<PathBuf>) -> Result<Input, &'static str> {
        if files.is_empty() && !self.rich {
            if let Some(text) = self.plain.take() {
                return Ok(Input::Text(text));
            }
        }
        self.tracks(files).map(Input::Tracks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Format::*;

    #[test]
    fn multiple_representations_choose_a_single_winner_and_never_mix_ties() {
        let mut selection = Selection::default();
        selection.offer(
            UriList,
            "# https://nico.ms/sm99\r\nhttps://youtu.be/abcdefghijk".into(),
        );
        selection.offer(MozillaData, "https://nico.ms/sm3".into());
        selection.offer(Plain,"https://youtu.be/abcdefghijk?t=12 https://www.youtube.com/watch?v=abcdefghijk https://nico.ms/sm123 https://www.nicovideo.jp/watch/sm123".into());
        selection.offer(
            Html,
            r#"<a href="/watch/sm1">other</a><a href="/watch/sm2">other</a>"#.into(),
        );
        let rows = selection.tracks(vec![]).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].start, 12.);
        assert_eq!(rows[1].url(), Some("https://www.nicovideo.jp/watch/sm123"));
    }

    #[test]
    fn mozilla_titles_never_count_as_pages_and_url_data_can_have_multiple_lines() {
        let mut selection = Selection::default();
        selection.offer(
            MozillaUrl,
            "https://nico.ms/sm7\r\n雨\r\nhttps://nico.ms/sm8\r\nhttps://nico.ms/sm9".into(),
        );
        selection.offer(
            UnicodeUrl,
            "https://nico.ms/sm10\nhttps://nico.ms/sm11".into(),
        );
        let rows = selection.tracks(vec![]).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].title(), "雨");
        assert_eq!(rows[1].title(), "ニコニコ · sm8");
        let mut selection = Selection::default();
        selection.offer(
            MozillaData,
            "https://nico.ms/sm3\nhttps://nico.ms/sm4".into(),
        );
        assert_eq!(selection.tracks(vec![]).unwrap().len(), 2);
    }

    #[test]
    fn cf_html_respects_utf8_offsets_and_suppresses_context_links() {
        let body = r#"<a href="/watch?v=abcdefghijk&amp;t=42&amp;end=61">日本語</a><a href="https://youtu.be/abcdefghijk">B</a><a href="/watch/sm123">C</a>"#;
        let prefix="Version:1.0\r\nStartFragment:0000000000\r\nEndFragment:0000000000\r\n<a href='/watch/sm1'>除外</a>";
        let text = prefix
            .replacen("0000000000", &format!("{:010}", prefix.len()), 1)
            .replacen(
                "0000000000",
                &format!("{:010}", prefix.len() + body.len()),
                1,
            )
            + body
            + "<a href='/watch/sm2'>excluded</a>";
        let mut s = Selection::default();
        s.offer(UnicodeText, "日本語 B C".into());
        s.offer(Html, text);
        let Input::Tracks(tracks) = s.input(vec![]).unwrap() else {
            panic!()
        };
        let normalized = super::super::editable(&tracks);
        assert_eq!(normalized,"https://www.youtube.com/watch?v=abcdefghijk&t=42&end=61 https://www.nicovideo.jp/watch/sm123");
        assert_eq!(super::super::entered(&normalized).unwrap().len(), 2);
        assert!(fragment("Version:1.0\nStartFragment:8\nEndFragment:999").is_none());
    }

    #[test]
    fn decodes_nul_terminated_data_without_reading_unused_storage() {
        let input = "動画 https://nico.ms/sm5";
        let wide: Vec<_> = format!("{input}\0junk")
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        assert_eq!(UnicodeText.decode(&wide).as_deref(), Some(input));
        assert_eq!(Plain.decode(b"video\0junk").as_deref(), Some("video"));
        assert!(Html.decode(&[0xf0, 0x82]).is_none());
        assert!(Plain.decode(&vec![b'X'; MAX_INPUT + 1]).is_none());
    }

    #[test]
    fn dialog_prefers_rich_selection_but_preserves_direct_paste() {
        let mut s = Selection::default();
        s.offer(
            MozillaUrl,
            "https://nico.ms/sm1\n雨\nhttps://nico.ms/sm2\n空".into(),
        );
        s.offer(Plain, "雨 空".into());
        let Input::Tracks(tracks) = s.input(vec![]).unwrap() else {
            panic!()
        };
        assert_eq!(tracks[0].title(), "雨");
        assert_eq!(
            super::super::editable(&tracks),
            "https://www.nicovideo.jp/watch/sm1 https://www.nicovideo.jp/watch/sm2"
        );
        let mut s = Selection::default();
        let raw = "https://nico.ms/sm1?t=11\nhttps://nico.ms/sm1?t=15";
        s.offer(UnicodeText, raw.into());
        let Input::Text(text) = s.input(vec![]).unwrap() else {
            panic!()
        };
        assert_eq!(text, raw);
    }

    #[test]
    fn rejects_an_oversized_batch_instead_of_returning_a_partial_selection() {
        let mut s = Selection::default();
        let mut text = String::new();
        for n in 0..=super::super::LIMIT {
            text.push_str(&format!("https://nico.ms/sm{n}\n"));
        }
        s.offer(Plain, text);
        assert_eq!(s.tracks(vec![]).unwrap_err(), TOO_MANY);
    }

    #[test]
    fn bare_playlist_url_reports_how_to_import_instead_of_becoming_a_track() {
        let mut s = Selection::default();
        s.offer(Plain, "https://www.youtube.com/playlist?list=PL1".into());
        assert!(!s.has_links());
        assert!(s.has_playlist());
        assert_eq!(s.tracks(vec![]).unwrap_err(), PLAYLIST);
    }
}
