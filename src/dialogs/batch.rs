//! Preview links locally, before choosing a destination. Nothing here opens
//! a website, reads the browser profile or requires a Companion connection.
use super::*;
use crate::i18n::t as tr;
use crate::player::pages;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

pub(super) const TITLE: &str = "動画 URL・リストを追加";
pub(super) const ROWS: usize = 4;
pub(super) const MAX_TEXT: usize = 512 * 1024;
pub(super) const TOO_LONG: &str = "URL が長すぎます。分けて貼り付けてください。";
#[derive(Default)]
pub(super) struct Preview {
    tracks: Vec<Track>,
    // Edits to one URL must not discard the other imported titles.
    labels: HashMap<String, String>,
    invalid: Option<&'static str>,
    include_existing: bool,
}
impl Preview {
    pub(super) fn len(&self) -> usize {
        self.tracks.len()
    }
    fn existing<'a>(&self, app: &'a Player, i: usize) -> HashSet<&'a str> {
        if self.include_existing || app.panes[i].demo || self.tracks.is_empty() {
            return HashSet::new();
        }
        app.panes[i].queue.iter().filter_map(Track::url).collect()
    }

    fn take_rows(&mut self, app: &Player, i: usize) -> Result<Vec<Track>, &'static str> {
        if let Some(reason) = self.invalid {
            return Err(reason);
        }
        if self.tracks.is_empty() {
            return Err(tr("視聴 URL を入力するか、動画一覧を貼り付けてください。"));
        }
        let existing = self.existing(app, i);
        let keep = |t: &Track| t.url().is_some_and(|url| !existing.contains(url));
        if !self.tracks.iter().any(keep) {
            return Err(tr("すべて追加先にあります。追加するには「キューにある動画を除く」をオフにしてください。"));
        }
        // Move the validated rows only on success. A rejected submission
        // leaves the preview intact so the user can change the destination.
        let mut rows = std::mem::take(&mut self.tracks);
        rows.retain(keep);
        Ok(rows)
    }
}

impl Panel {
    pub(super) fn batch_error(&mut self, message: &'static str) {
        self.batch.tracks.clear();
        self.batch.invalid = Some(message);
        self.offset = 0;
        self.error = message.into();
    }

    /// Refresh only on input changes, never from a render or playback tick.
    pub(super) fn edit_batch(&mut self) {
        self.offset = 0;
        self.error.clear();
        let text = self.fields[0].trim();
        self.batch.invalid = None;
        if text.is_empty() {
            self.batch.tracks.clear();
            self.batch.labels.clear();
            return;
        }
        match pages::entered(text) {
            Ok(mut rows) => {
                for track in &mut rows {
                    if let Some(web) = track.web.as_mut() {
                        if let Some(name) = self.batch.labels.get(&web.url) {
                            web.name.clone_from(name);
                        }
                    }
                }
                self.batch.tracks = rows;
            }
            Err(message) => {
                // Never leave a stale list ready to submit during an edit.
                self.batch.tracks.clear();
                self.batch.invalid = Some(message);
            }
        }
    }

    fn import_batch(&mut self, result: Result<Vec<Track>, &'static str>) {
        let mut tracks = match result {
            Err(message) => return self.batch_error(message),
            Ok(rows) => rows,
        };
        tracks.retain(Track::is_web);
        if tracks.is_empty() {
            return self.batch_error(tr(
                "視聴リンクを含む範囲を選択するか、CSV・HTML を開いてください。",
            ));
        }
        let text = pages::editable(&tracks);
        if text.len() > MAX_TEXT {
            return self.batch_error(tr(TOO_LONG));
        }
        self.set(0, text);
        self.offset = 0;
        self.error.clear();
        self.batch.labels = tracks
            .iter()
            .filter_map(|t| t.web.as_ref())
            .map(|web| (web.url.clone(), web.name.clone()))
            .collect();
        self.batch.tracks = tracks;
        self.batch.invalid = None;
    }

    #[cfg(any(windows, test))]
    fn paste_links(&mut self, text: &str) {
        self.preedit.clear();
        // Pasting a second complete URL at the end should not concatenate
        // the two URLs. Partial edits at the caret still work normally.
        if !self.select
            && self.caret == self.fields[0].len()
            && !self.batch.tracks.is_empty()
            && !self.fields[0].ends_with(char::is_whitespace)
            && text.starts_with("https://")
        {
            self.enter(&format!(" {text}"));
        } else {
            self.enter(text);
        }
    }
}

pub(super) fn draw(f: &mut Form<'_, '_, '_>, app: &Player, w: f32, h: f32) {
    f.text(
        23.,
        68.,
        13.,
        tr("YouTube・ニコニコ動画・Bilibili の視聴 URL　　複数の場合は空白か改行で区切れます。"),
        false,
        w - 46.,
    );
    f.field(23., 85., w - 46., 0, "https://…");
    #[cfg(windows)]
    {
        f.button(23., 132., 276., tr("貼り付け　Ctrl+V"), Pick(0), false);
        f.button(311., 132., 276., tr("CSV・HTML を開く"), Pick(1), false);
    }
    #[cfg(not(windows))]
    f.button(23., 132., w - 46., tr("CSV・HTML を開く"), Pick(1), false);
    f.panel.tab = f.panel.tab.min(app.count - 1);
    let tab = f.panel.tab;
    let tabs = [
        (tr("ペイン 1"), Section(0)),
        (tr("ペイン 2"), Section(1)),
        (tr("ペイン 3"), Section(2)),
    ];
    f.text(23., 202., 14., tr("追加先"), false, 98.);
    f.segments(125., 185., 462., &tabs[..app.count], tab);
    f.switch(
        23.,
        227.,
        564.,
        tr("キューにある動画を除く"),
        Pick(2),
        !f.panel.batch.include_existing,
    );
    let existing = f.panel.batch.existing(app, tab);
    let tracks = &f.panel.batch.tracks;
    let total = tracks.len();
    let skip = |t: &Track| t.url().is_some_and(|url| existing.contains(url));
    let count = tracks.iter().filter(|t| !skip(t)).count();
    let (x, y) = (f.origin.0 + 23., f.origin.1 + 270.);
    f.pen.round(x, y, 564., 142., 9., f.key);
    if total == 0 {
        f.pen.center(
            if f.panel.batch.invalid.is_some() {
                tr("追加できる動画がありません")
            } else {
                tr("動画一覧を選択して貼り付けるか、ここにドロップ")
            },
            x + 282.,
            y + 55.,
            14.,
            f.fg,
            true,
        );
        f.pen.center(
            if let Some(reason) = f.panel.batch.invalid {
                if f.panel.error.is_empty() {
                    reason
                } else {
                    tr("入力した URL やファイルを確認してください。")
                }
            } else {
                tr("リストの URL だけでは取り込めません。YouTube の CSV や保存した HTML も使えます。")
            },
            x + 282.,
            y + 86.,
            12.,
            f.sub,
            false,
        );
    } else {
        for (idx, track) in tracks.iter().enumerate().skip(f.panel.offset).take(ROWS) {
            let cy = y + 21. + (idx - f.panel.offset) as f32 * 33.;
            let omit = skip(track);
            f.pen
                .text(&(idx + 1).to_string(), x + 12., cy, 12., f.sub, false, 36.);
            f.pen.text(
                &track.title(),
                x + 53.,
                cy,
                13.,
                if omit { f.sub } else { f.fg },
                false,
                427.,
            );
            if omit {
                f.pen.text(tr("除外"), x + 504., cy, 12., f.sub, false, 42.);
            }
        }
        if total > ROWS {
            let height = (126. * ROWS as f32 / total as f32).max(15.);
            let top = y + 8. + (126. - height) * f.panel.offset as f32 / (total - ROWS) as f32;
            f.pen.round(x + 554., top, 4., height, 2., f.sub);
        }
    }
    let summary = if total == 0 {
        tr("取り込んだ動画を確認してから追加できます。").into()
    } else {
        trf!(
            "選択中 {total} 件　·　キューと重複して除外 {} 件　·　追加 {count} 件",
            total - count,
            total = total,
            count = count
        )
    };
    f.text(23., 435., 13., &summary, false, 564.);
    if f.panel.error.is_empty() {
        let hint = if !app.companion.ready() {
            tr("再生するときは「ブラウザー設定」で Mimi Companion を接続してください。")
        } else if !app.url_start && f.panel.batch.tracks.iter().any(|t| t.start > 0.) {
            tr("URL の開始位置はオフです。「ブラウザー設定」で変更できます。")
        } else {
            tr("Enter で追加　　↑ ↓ またはホイールで一覧をスクロール")
        };
        f.text(23., 467., 12., hint, true, w - 46.);
    }
    f.button(23., h - 54., 166., tr("ブラウザー設定"), Alt, false);
    f.footer(w, h, tr("追加"));
}

impl App<'_> {
    pub(crate) fn load_batch(&mut self, tracks: Result<Vec<Track>, &'static str>) {
        self.panel.import_batch(tracks);
    }
    #[cfg(windows)]
    pub(crate) fn paste_batch(&mut self) {
        use crate::player::pages::browser::Input;
        match crate::clipboard::batch(self.window()) {
            Ok(Input::Text(text)) => self.panel.paste_links(&text),
            Ok(Input::Tracks(rows)) => self.load_batch(Ok(rows)),
            Err(message) => self.panel.batch_error(message),
        }
    }
    pub(super) fn batch_action(&mut self, c: Cmd) {
        match c {
            Section(i) if i < self.player.count => self.panel.tab = i,
            #[cfg(windows)]
            Pick(0) => self.paste_batch(),
            Alt => self.browser(),
            Pick(1) => {
                #[cfg(windows)]
                let path = rfd::FileDialog::new()
                    .set_parent(self.window())
                    .add_filter("Playlist", &["csv", "htm", "html"])
                    .pick_file();
                #[cfg(not(windows))]
                let path = crate::pick(self.window()).into_iter().next();
                if let Some(path) = path {
                    self.load_batch(crate::player::pages::local_rows(vec![path]));
                }
            }
            Pick(2) => self.panel.batch.include_existing ^= true,
            Apply => {
                let i = self.panel.tab.min(self.player.count - 1);
                match self.panel.batch.take_rows(&self.player, i) {
                    Ok(rows) => {
                        self.end_panel();
                        self.add_rows(i, Ok(rows));
                    }
                    Err(reason) => self.panel.error = reason.into(),
                }
            }
            _ => (),
        }
    }
    pub(super) fn add_folder(&mut self, i: usize) {
        #[cfg(windows)]
        let path: Option<PathBuf> = rfd::FileDialog::new()
            .set_parent(self.window())
            .pick_folder();
        #[cfg(not(windows))]
        let path: Option<PathBuf> = std::process::Command::new("python3")
            .args([
                "-c",
                "import tkinter.filedialog as fd;print(fd.askdirectory())",
            ])
            .output()
            .ok()
            .and_then(|o| String::from_utf8(o.stdout).ok())
            .map(|s| s.trim_end().into())
            .filter(|p: &PathBuf| !p.as_os_str().is_empty());
        if let Some(path) = path {
            self.add_paths(i, vec![path]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn editing_and_pasting_refresh_preview_before_enter_and_clear_invalid_rows() {
        use KeyCode::*;
        let mut panel = Panel::new(Batch, vec![String::new()]);
        let app = Player::with_mixer(Err("test".into()));
        panel.enter("https://nico.ms/sm1?t=7");
        panel.paste_links("https://youtu.be/abcdefghijk");
        assert_eq!(panel.batch.len(), 2);
        assert!(panel.key(Enter, None, false, false) == Some(Apply));
        panel.key(Backspace, None, false, false);
        assert_eq!(panel.batch.len(), 0);
        assert!(panel.batch.take_rows(&app, 0).is_err());
        panel.key(KeyK, Some("k"), false, false);
        assert_eq!(panel.batch.len(), 2);
        panel.key(KeyA, None, true, false);
        panel.key(Delete, None, false, false);
        assert_eq!(panel.batch.len(), 0);
        panel.paste_links("https://nico.ms/sm1?t=7\r\nhttps://nico.ms/sm1?t=9");
        let rows = panel.batch.take_rows(&app, 0).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!((rows[0].start, rows[1].start), (7., 9.));
    }
    #[test]
    fn rich_import_stays_editable_and_keeps_titles_and_clips() {
        use KeyCode::*;
        let mut panel = Panel::new(Batch, vec![String::new()]);
        let mut video =
            pages::page("https://www.bilibili.com/video/BV1xx411c7mD/?p=2&t=61&end=120").unwrap();
        video.web.as_mut().unwrap().name = "雨の夜".into();
        panel.import_batch(Ok(vec![
            video.clone(),
            Track::from(PathBuf::from("local.wav")),
        ]));
        assert_eq!(panel.batch.len(), 1);
        assert!(panel.fields[0].ends_with("?p=2&t=61&end=120"));
        assert!(panel.select);
        panel.key(End, None, false, false);
        panel.enter(" https://");
        assert_eq!(panel.batch.len(), 0);
        panel.enter("nico.ms/sm7");
        assert_eq!(panel.batch.len(), 2);
        assert_eq!(panel.batch.tracks[0], video);
        panel.import_batch(Err("invalid"));
        assert!(panel.batch.tracks.is_empty());
        assert_eq!(panel.batch.invalid, Some("invalid"));
        panel.paste_links(&"x".repeat(MAX_TEXT + 1));
        assert_eq!(panel.batch.invalid, Some(TOO_LONG));
        panel.key(KeyA, None, true, false);
        panel.paste_links("https://nico.ms/sm8");
        assert_eq!(panel.batch.len(), 1);
        assert!(panel.batch.invalid.is_none());
    }
    #[test]
    fn preview_scroll_is_bounded_and_new_drafts_reset_it() {
        use KeyCode::*;
        let mut panel = Panel::new(Batch, vec![String::new()]);
        panel.enter("https://nico.ms/sm1 https://nico.ms/sm2 https://nico.ms/sm3 https://nico.ms/sm4 https://nico.ms/sm5");
        panel.key(ArrowDown, None, false, false);
        panel.key(ArrowDown, None, false, false);
        assert_eq!(panel.offset, 1);
        panel.key(ArrowUp, None, false, false);
        assert_eq!(panel.offset, 0);
        panel.scroll(false);
        panel.key(KeyA, None, true, false);
        panel.paste_links("https://nico.ms/sm123");
        assert_eq!(panel.offset, 0);
    }
    #[test]
    fn exclusion_is_limited_to_destination_and_optional() {
        let mut app = Player::with_mixer(Err("test".into()));
        let video = crate::player::page("https://youtu.be/abcdefghijk").unwrap();
        app.add_tracks(0, vec![video.clone()]);
        let mut preview = Preview {
            tracks: vec![video],
            ..Preview::default()
        };
        assert_eq!(preview.existing(&app, 0).len(), 1);
        assert!(preview.existing(&app, 1).is_empty());
        assert!(preview.take_rows(&app, 0).is_err());
        assert_eq!(preview.len(), 1);
        preview.include_existing = true;
        assert!(preview.existing(&app, 0).is_empty());
        assert_eq!(preview.take_rows(&app, 0).unwrap().len(), 1);
    }
}
