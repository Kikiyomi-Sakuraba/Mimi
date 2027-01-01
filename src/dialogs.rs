//! Controls in the same software-rendered window. Modal fields never dispatch player shortcuts.
use crate::i18n::t as tr;
mod about;
mod batch;
mod browser;
mod clock;
mod colors;
mod controls;
mod eq;
mod help;
mod library;
mod menu;
mod repair;
mod settings;
use crate::{
    paint::{blend, Pen},
    player::{Player, Track},
    store::{self, Store},
    timers::{self, Timers},
    view, App, PRESETS,
};
use winit::keyboard::KeyCode;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Confirm {
    Clear(usize),
    Load(Option<usize>, usize),
    Delete(usize),
    Replace(Option<usize>, usize),
    Quit,
    Migrate,
    Loud,
    DeletePreset(usize),
    OverwritePreset(usize, usize),
    Forget,
    Web(usize),
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Page {
    Help,
    Settings,
    Repair,
    Folder(bool, bool),
    Colors,
    Wallpaper,
    Preview,
    About,
    Autoplay(Option<usize>),
    Output,
    Presets(usize),
    Menu(usize, usize),
    AddMenu(usize),
    Batch,
    Edit(usize, usize),
    Library(Option<usize>),
    Name(Option<usize>, Option<usize>),
    Check(Confirm),
    Sleep,
    Alarm,
    Ringing,
}
use Page::*;
#[derive(Clone, Copy, PartialEq)]
pub enum Cmd {
    Close,
    Apply,
    Alt,
    Read(crate::resources::Document),
    Field(usize),
    Pick(usize),
    Rename(usize),
    Delete(usize),
    Range,
    Swatch(usize),
    Hand(usize),
    Hue,
    Shade,
    Slide(usize, u16, u16),
    Adjust(usize),
    Nudge(usize, i8),
    Section(usize),
    Language(usize),
    FolderRow(usize),
}
use Cmd::*;
#[derive(Default)]
pub struct Panel {
    pub page: Option<Page>,
    fields: Vec<String>,
    repair: repair::RepairState,
    batch: batch::Preview,
    pending_menu: Option<(usize, std::time::Instant)>,
    clock: clock::ClockDraft,
    focus: usize,
    select: bool,
    caret: usize,
    pub error: String,
    pub preedit: String,
    hits: Vec<(Cmd, [f32; 4])>,
    point: (f32, f32),
    offset: usize,
    options: Vec<String>,
    pub range: Option<usize>,
    pub slider: Option<Cmd>,
    click: Option<(Cmd, std::time::Instant)>,
    pub tab: usize,
    countdown: Option<u64>,
    pub anchor: (f32, f32),
    pub token: String,
    pub folder: usize,
    folder_offset: usize,
    folder_count: usize,
    omit_eq: bool,
    pub library_drag: Option<(usize, (f32, f32))>,
    pub wall_path: Option<std::path::PathBuf>,
    auto_colors: [bool; 3],
    shades: [colors::Hsv; 4],
    device: Option<usize>,
    cursor: Option<usize>,
    pub resume: Option<Box<Panel>>,
}
impl Panel {
    pub fn new(page: Page, fields: Vec<String>) -> Self {
        Self {
            page: Some(page),
            caret: fields.first().map_or(0, String::len),
            fields,
            select: true,
            ..Self::default()
        }
    }
    pub fn clear_cursor(&mut self) {
        self.cursor = None
    }
    pub fn first(&mut self) {
        self.cursor = Some(0)
    }
    pub fn hit(&self, at: (f32, f32)) -> Option<Cmd> {
        if self.page == Some(Colors) {
            if let Some(cmd) = self.color_hit(at) {
                return Some(cmd);
            }
        }
        if let Some(c) = self.clock_hit(at) {
            return Some(c);
        }
        self.hits
            .iter()
            .rev()
            .find(|(_, r)| at.0 >= r[0] && at.0 < r[0] + r[2] && at.1 >= r[1] && at.1 < r[1] + r[3])
            .map(|h| h.0)
    }
    pub fn scroll(&mut self, up: bool) {
        if self.page == Some(Batch) {
            self.offset = self
                .offset
                .saturating_add_signed(if up { -1 } else { 1 })
                .min(self.batch.len().saturating_sub(batch::ROWS));
            return;
        }
        if matches!(self.page, Some(Library(_) | Name(..)))
            && (matches!(self.page, Some(Name(..))) || self.point.0 < self.anchor.0 + 196.)
        {
            self.folder_offset = self
                .folder_offset
                .saturating_add_signed(if up { -1 } else { 1 })
                .min(self.folder_count.saturating_sub(1));
            return;
        }
        if !matches!(self.page, Some(Library(_) | Output | Repair | Presets(_))) {
            return;
        }
        if self.page == Some(Output) {
            self.offset = self
                .offset
                .saturating_add_signed(if up { -1 } else { 1 })
                .min(self.options.len().saturating_sub(6));
        } else if up {
            self.offset = self.offset.saturating_sub(1)
        } else if self.hits.iter().filter(|h| matches!(h.0, Pick(_))).count() >= 6 {
            self.offset += 1
        }
    }
    fn focus(&mut self, i: usize) {
        self.focus = i;
        self.select = true;
        self.caret = self.fields[i].len();
        self.preedit.clear();
    }
    fn set(&mut self, i: usize, s: String) {
        self.fields[i] = s;
        if self.focus == i {
            self.focus(i)
        }
    }
    pub fn enter(&mut self, s: &str) {
        self.manual_color();
        let Some(f) = self.fields.get_mut(self.focus) else {
            return;
        };
        let links = self.page == Some(Batch);
        if links && s.len() + if self.select { 0 } else { f.len() } > batch::MAX_TEXT {
            self.batch_error(tr(batch::TOO_LONG));
            return;
        }
        if self.select {
            f.clear();
            self.caret = 0;
            self.select = false
        }
        let rest = if links {
            batch::MAX_TEXT
        } else {
            200usize.saturating_sub(f.chars().count())
        };
        let s = if links {
            s.replace(['\n', '\r', '\t'], " ")
        } else {
            s.to_string()
        };
        let part = s
            .chars()
            .filter(|c| !c.is_control())
            .take(rest)
            .collect::<String>();
        f.insert_str(self.caret, &part);
        self.caret += part.len();
        self.offset = 0;
        self.error.clear();
        if links {
            self.edit_batch();
        }
    }
    #[cfg(windows)]
    pub fn field_text(&self) -> Option<&str> {
        self.fields.get(self.focus).map(String::as_str)
    }
    pub fn key(
        &mut self,
        key: KeyCode,
        text: Option<&str>,
        ctrl: bool,
        shift: bool,
    ) -> Option<Cmd> {
        use KeyCode::*;
        if !self.preedit.is_empty() {
            return None;
        }
        if ctrl && key == KeyO && matches!(self.page, Some(Page::AddMenu(_))) {
            return Some(Pick(menu::FILES));
        }
        if matches!(self.page, Some(Page::Menu(..) | Page::AddMenu(_))) {
            return self.menu_key(key);
        }
        if self.page == Some(Page::Help) {
            if let Some(cmd) = help::tab(self.tab, key, ctrl, shift) {
                return Some(cmd);
            }
        }
        let count = self.fields.len();
        if matches!(self.page, Some(Autoplay(_)))
            && (matches!(key, ArrowLeft | ArrowRight) || ctrl && key == Tab)
        {
            return Some(Section(1 - self.tab));
        }
        if self.page == Some(Settings) && count == 0 {
            if ctrl && key == Tab {
                return Some(Section((self.tab + if shift { 5 } else { 1 }) % 6));
            }
            if matches!(key, ArrowLeft | ArrowRight) {
                if let Some((cmd, _)) = self.cursor.and_then(|j| self.hits.get(j)) {
                    let step = if key == ArrowRight { 1 } else { -1 };
                    if let Adjust(i) = *cmd {
                        return Some(Nudge(i, step));
                    }
                    if let Some(cmd) = settings::adjacent(*cmd, step) {
                        self.cursor = self.hits.iter().position(|v| v.0 == cmd);
                        return Some(cmd);
                    }
                }
            }
        }
        if let Some(cmd) = self.clock_key(key, shift) {
            return Some(cmd);
        }
        match key {
            Escape => return Some(Close),
            F2 if matches!(self.page, Some(Page::Sleep | Alarm)) => return Some(Pick(9)),

            Space | Enter | NumpadEnter
                if self
                    .cursor
                    .and_then(|i| self.hits.get(i))
                    .is_some_and(|v| matches!(v.0, Adjust(_))) =>
            {
                return None
            }
            Space if count == 0 && self.cursor.is_some() => {
                return self.hits.get(self.cursor?).map(|h| h.0)
            }
            Enter | NumpadEnter => {
                if let Some(k) = self.cursor {
                    return self.hits.get(k).map(|h| h.0);
                }
                if matches!(self.page, Some(Check(_))) {
                    return Some(Close);
                }
                if self.page == Some(Library(None)) && self.focus == 1 {
                    return Some(Alt);
                }
                if matches!(self.page, Some(Library(_))) {
                    return self
                        .hits
                        .iter()
                        .find(|h| matches!(h.0, Pick(_)))
                        .map(|h| h.0);
                }
                return Some(Apply);
            }
            ArrowUp | ArrowDown if self.page == Some(Colors) => {
                self.focus((self.focus + if key == ArrowUp { 3 } else { 1 }) % 4)
            }
            ArrowUp | ArrowDown if self.page == Some(Batch) => self.scroll(key == ArrowUp),
            Tab if count > 0 => {
                self.focus((self.focus + if shift { count - 1 } else { 1 }) % count)
            }
            ArrowUp | ArrowDown | Tab if count == 0 && !self.hits.is_empty() => {
                let n = self.hits.len();
                self.cursor = Some(if key == ArrowUp || shift {
                    (self.cursor.unwrap_or(0) + n - 1) % n
                } else {
                    (self.cursor.unwrap_or(n - 1) + 1) % n
                });
            }
            _ if count == 0 => (),
            KeyA if ctrl => self.select = true,
            Backspace | Delete => {
                self.manual_color();
                if self.select {
                    self.enter("")
                } else {
                    let f = &mut self.fields[self.focus];
                    if key == Backspace && self.caret > 0 {
                        self.caret = f[..self.caret].char_indices().last()?.0;
                        f.remove(self.caret);
                    } else if key == Delete && self.caret < f.len() {
                        f.remove(self.caret);
                    }
                    self.offset = 0;
                    if self.page == Some(Batch) {
                        self.edit_batch();
                    }
                }
            }
            ArrowLeft | ArrowRight | Home | End => {
                let f = &self.fields[self.focus];
                self.caret = match key {
                    Home => 0,
                    End => f.len(),
                    ArrowLeft => f[..self.caret].char_indices().last().map_or(0, |e| e.0),
                    _ => self.caret + f[self.caret..].chars().next().map_or(0, char::len_utf8),
                };
                self.select = false
            }
            _ if !ctrl => {
                if let Some(s) = text.filter(|s| s.chars().any(|c| !c.is_control())) {
                    self.enter(s)
                }
            }
            _ => (),
        }
        None
    }
}
fn parse_time(raw: &str) -> Option<f64> {
    let text = raw.trim().replace('：', ":");
    if text.is_empty() {
        return Some(0.);
    }
    let parts: Vec<_> = text.split(':').collect();
    if parts.len() > 3 {
        return None;
    }
    let mut total = 0.;
    for (i, v) in parts.iter().enumerate() {
        let (a, b) = v.split_once('.').map_or((*v, None), |(a, b)| (a, Some(b)));
        if a.is_empty()
            || !a.bytes().all(|x| x.is_ascii_digit())
            || b.is_some_and(|s| {
                i + 1 != parts.len()
                    || s.is_empty()
                    || s.len() > 3
                    || !s.bytes().all(|x| x.is_ascii_digit())
            })
        {
            return None;
        }
        let n = v.parse::<f64>().ok()?;
        if i > 0 && n >= 60. {
            return None;
        }
        total = 60. * total + n
    }
    (total < 1e9).then_some(total)
}
fn stamp(t: f64) -> String {
    let ms = (t * 1000.).round() as u64;
    let mut s = view::time((ms / 1000) as f64);
    if !ms.is_multiple_of(1000) {
        s.push_str(format!(".{:03}", ms % 1000).trim_end_matches('0'))
    }
    s
}
fn track_fields(t: &Track) -> Vec<String> {
    vec![
        t.alias.clone(),
        stamp(t.start),
        if t.end < 0. {
            format!("-{}", stamp(-t.end))
        } else if t.end == 0. {
            String::new()
        } else {
            stamp(t.end)
        },
        t.fade_in.to_string(),
        t.fade_out.to_string(),
        t.volume().to_string(),
    ]
}
fn read_track(t: &Track, f: &[String], duration: f64) -> Result<Track, &'static str> {
    let mut t = t.clone();
    t.alias = f[0].trim().to_owned();
    t.start = parse_time(&f[1]).ok_or(tr("開始時刻を確認してください"))?;
    let end = f[2].trim();
    t.end = if let Some(v) = end.strip_prefix('-') {
        -parse_time(v).ok_or(tr("末尾からの秒数を確認してください"))?
    } else {
        parse_time(end).ok_or(tr("終了時刻を確認してください"))?
    };
    let (start, stop) = t.bounds(duration);
    if (duration > 0. || t.end > 0.) && (start > 0. || t.end != 0.) && stop - start < 0.1 - 1e-9 {
        return Err(tr("再生範囲は0.1秒以上にしてください"));
    }
    let fade = |s: &str| {
        parse_time(s)
            .filter(|&d| d == 0. || (0.1..=crate::mixer::MAX_TRACK_FADE).contains(&d))
            .ok_or(tr("フェードは 0 または 0.1～300 秒で指定してください"))
    };
    t.fade_in = fade(&f[3])?;
    t.fade_out = fade(&f[4])?;
    let pct = f[5]
        .trim()
        .parse::<u8>()
        .ok()
        .filter(|n| *n <= Track::MAX_VOLUME)
        .ok_or(tr("音量補正は 0 ～ 150% の整数で指定してください"))?;
    t.volume_pct = (pct != 100).then_some(pct);
    Ok(t)
}

struct Form<'a, 'b, 'c> {
    pen: &'a mut Pen<'b, 'c>,
    panel: &'a mut Panel,
    origin: (f32, f32),
    fg: u32,
    sub: u32,
    bg: u32,
    line: u32,
    key: u32,
    accent: u32,
}
impl Form<'_, '_, '_> {
    fn text(&mut self, x: f32, y: f32, sz: f32, label: &str, dim: bool, w: f32) {
        self.pen.text(
            label,
            self.origin.0 + x,
            self.origin.1 + y,
            sz,
            if dim { self.sub } else { self.fg },
            sz >= 16.,
            w,
        )
    }
    fn button(&mut self, x: f32, y: f32, w: f32, label: &str, c: Cmd, primary: bool) {
        let (x, y) = (x + self.origin.0, y + self.origin.1);
        let p = self.panel.point;
        let hot = (x..x + w).contains(&p.0) && (y..y + 34.).contains(&p.1)
            || self.panel.cursor == Some(self.panel.hits.len());
        self.panel.hits.push((c, [x, y, w, 34.]));
        let base = if primary { self.accent } else { self.key };
        self.pen
            .round(x, y, w, 34., 7., if hot { self.accent } else { self.line });
        self.pen.round(
            x + 1.,
            y + 1.,
            w - 2.,
            32.,
            6.,
            if hot {
                blend(base, self.fg, 0.13)
            } else {
                base
            },
        );
        let c = if primary {
            if self.bg != 0xffffff {
                0x17151f
            } else {
                0xffffff
            }
        } else {
            self.fg
        };
        if self.pen.width(label, 13., primary) > w - 10. {
            self.pen
                .text(label, x + 7., y + 17., 13., c, primary, w - 12.)
        } else {
            self.pen.center(label, x + w / 2., y + 17., 13., c, primary)
        }
    }
    fn field(&mut self, x: f32, y: f32, w: f32, i: usize, hint: &str) {
        let (x, y) = (x + self.origin.0, y + self.origin.1);
        self.panel.hits.push((Field(i), [x, y, w, 36.]));
        let on = self.panel.focus == i;
        self.pen
            .round(x, y, w, 36., 6., if on { self.accent } else { self.line });
        self.pen.round(
            x + 1.,
            y + 1.,
            w - 2.,
            34.,
            5.,
            if on && self.panel.select {
                blend(self.bg, self.accent, 0.25)
            } else {
                self.bg
            },
        );
        let s = &self.panel.fields[i];
        let mut shift = 0;
        let mut display = if s.len() > 512 {
            let caret = if on && !self.panel.select {
                self.panel.caret
            } else {
                0
            };
            let start = s[..caret].char_indices().rev().nth(119).map_or(0, |p| p.0);
            let end = caret
                + s[caret..]
                    .char_indices()
                    .nth(120)
                    .map_or(s.len() - caret, |p| p.0);
            shift = start;
            s[start..end].to_owned()
        } else {
            s.clone()
        };
        if on && (!self.panel.select || !self.panel.preedit.is_empty()) {
            if self.panel.select {
                display = format!("{}│", self.panel.preedit)
            } else {
                display.insert_str(
                    self.panel.caret - shift,
                    &format!("{}│", self.panel.preedit),
                );
            }
            while self
                .pen
                .width(display.split('│').next().unwrap_or(""), 14., false)
                > w - 28.
            {
                display.remove(0);
            }
        }
        self.pen.text(
            if display.is_empty() { hint } else { &display },
            x + 9.,
            y + 18.,
            14.,
            if display.is_empty() {
                self.sub
            } else {
                self.fg
            },
            false,
            w - 17.,
        );
    }
    fn footer(&mut self, w: f32, h: f32, label: &str) {
        self.button(w - 228., h - 54., 95., tr("キャンセル"), Close, false);
        self.button(w - 122., h - 54., 100., label, Apply, true)
    }
    fn track_fade(&mut self, left: f32, field: usize) {
        let max = crate::mixer::MAX_TRACK_FADE;
        let (x, y, w) = (self.origin.0 + left + 7., self.origin.1 + 370., 208.);
        let value = parse_time(&self.panel.fields[field]).unwrap_or(0.);
        let cmd = Slide(field, 0, max as u16);
        let hot =
            self.target(cmd, [x - 7., y - 14., w + 14., 28.]) || self.panel.slider == Some(cmd);
        let pos = |seconds| w * timers::fade::fraction(seconds, 0., max);
        let offset = pos(value);
        self.pen
            .round(x, y - 2., w, 4., 2., blend(self.line, self.sub, 0.2));
        self.pen.rect(x, y - 2., offset, 4., self.accent);
        for (n, label) in [
            (0., "0"),
            (10., "10"),
            (30., "30"),
            (60., "60"),
            (max, "300"),
        ] {
            self.pen
                .center(label, x + pos(n), y + 19., 11., self.sub, false);
        }
        if hot {
            self.pen
                .dot(x + offset, y, 11., blend(self.bg, self.accent, 0.25));
        }
        self.pen.dot(x + offset, y, 6., self.accent);
    }
    fn rail(&mut self, d: f64) {
        let x = self.origin.0 + 26.;
        let y = self.origin.1 + 178.;
        let w = 448.;
        let mut a = 0.;
        let mut b = 1.;
        if d > 0. {
            let f = &self.panel.fields;
            a = (parse_time(&f[1]).unwrap_or(0.) / d).clamp(0., 1.) as f32;
            let stop = f[2].trim();
            if let Some(v) = stop.strip_prefix('-') {
                b = (1. - parse_time(v).unwrap_or(0.) / d).clamp(0., 1.) as f32
            } else if let Some(n) = parse_time(stop).filter(|&n| n > 0.) {
                b = (n / d).min(1.) as f32
            }
            self.panel.hits.push((Range, [x, y - 14., w, 30.]));
        }
        self.pen.round(x, y - 4., w, 8., 4., self.line);
        if b > a {
            self.pen.rect(
                x + a * w,
                y - 4.,
                (b - a) * w,
                8.,
                blend(self.accent, self.bg, 0.4),
            );
        }
        for handle in [a, b] {
            self.pen
                .round(x + handle * w - 4., y - 10., 8., 20., 3., self.accent)
        }
        self.text(24., 204., 11., "0:00", true, 90.);
        self.text(406., 204., 11., &stamp(d), true, 78.);
    }
}
#[allow(clippy::too_many_arguments)]
pub fn draw(
    panel: &mut Panel,
    pen: &mut Pen<'_, '_>,
    app: &Player,
    store: &Store,
    tm: &Timers,
    update: crate::updates::Status,
    at: (f32, f32),
    size: (f32, f32),
    light: bool,
) {
    let Some(page) = panel.page else { return };
    panel.point = at;
    panel.hits.clear();
    if let Menu(i, _) | AddMenu(i) = page {
        return menu::draw(
            panel,
            pen,
            app,
            size,
            light,
            store.data.prefs.colors(light)[i],
        );
    }
    let (title, w, h) = match page {
        Help => (tr("操作ガイド     F1"), 652., 560.),
        Settings => (tr("設定"), 630., 574.),
        About => (tr("Mimi について"), 630., 574.),
        Autoplay(_) => (tr("動画が自動で再生されないとき"), 610., 480.),
        Preview => {
            panel.hits.push((Close, [0., 0., size.0, size.1]));
            let x = (size.0 - 246.) * 0.5;
            pen.round(x, size.1 - 55., 246., 39., 10., 0x282637);
            pen.center(
                tr("クリックまたは Esc で背景設定に戻る"),
                size.0 * 0.5,
                size.1 - 36.,
                12.,
                0xffffff,
                false,
            );
            return;
        }
        Repair => (tr("参照切れの確認・修正"), 610., 555.),
        Folder(_, edit) => (
            if edit {
                tr("フォルダー名を変更")
            } else {
                tr("新しいフォルダー")
            },
            448.,
            213.,
        ),
        Wallpaper => (tr("この画像を背景に設定しますか？"), 500., 215.),
        Colors => (tr("アクセントカラー"), 646., 442.),
        Output => (tr("音声の出力先"), 510., 446.),
        Presets(_) => (tr("イコライザー"), 526., 438.),
        Menu(..) | AddMenu(_) => unreachable!(),
        Batch => (tr(batch::TITLE), 610., 564.),
        Edit(_, _) => (tr("キュー項目を編集"), 500., 576.),
        Library(i) => (
            if i.is_none() {
                tr("セット")
            } else {
                tr("プレイリスト")
            },
            668.,
            if i.is_none() { 550. } else { 502. },
        ),
        Name(i, k) => (
            if k.is_some() {
                tr("名前とフォルダーを変更")
            } else if i.is_none() {
                tr("セットを保存")
            } else {
                tr("プレイリストを保存")
            },
            484.,
            if i.is_some() && k.is_none() {
                474.
            } else {
                403.
            },
        ),
        Check(_) => (tr("確認"), 492., 208.),
        Sleep => (
            tr("スリープタイマー"),
            600.,
            if tm.sleep.is_some() { 460. } else { 510. },
        ),
        Alarm => {
            let compact = size.0 < 765.;
            (
                tr("目覚まし"),
                if compact {
                    580.
                } else {
                    (size.0 - 24.).min(920.)
                },
                (size.1 - 24.).min(if compact { 740. } else { 678. }),
            )
        }
        Ringing => (tr("目覚まし"), 430., 239.),
    };
    let (x, y) = (((size.0 - w) / 2.).round(), ((size.1 - h) / 2.).round());
    panel.anchor = (x, y);
    let (fg, sub, bg, line, key) = if light {
        (0x242339, 0x5b6077, 0xffffff, 0xd9dcec, 0xf3f4fa)
    } else {
        (0xf3f3fa, 0xb0b2c5, 0x1d1e27, 0x414252, 0x282a36)
    };
    let prefs = &store.data.prefs;
    let accent = prefs.accent(light);
    // Dim the player once without buying a second full-size render buffer.
    // Leave enough of the player visible to judge a draft accent color.
    let (overlay, strength) = if light {
        ([63u16, 36, 39], if page == Colors { 72u16 } else { 99 })
    } else {
        ([11, 6, 6], if page == Colors { 112 } else { 190 })
    };
    for px in pen.pix.data_mut().chunks_exact_mut(4) {
        for (channel, bg) in px[..3].iter_mut().zip(overlay) {
            *channel = ((u16::from(*channel) * (255 - strength) + bg * strength + 127) / 255) as u8;
        }
    }
    pen.round(x - 1., y - 1., w + 2., h + 2., 14., line);
    pen.round(x, y, w, h, 13., bg);
    let mut f = Form {
        pen,
        panel,
        origin: (x, y),
        fg,
        sub,
        bg,
        line,
        key,
        accent,
    };
    if matches!(page, Sleep | Alarm) {
        let title_w = if page == Alarm { 107. } else { w - 160. };
        let sz = if f.pen.width(title, 18., true) > title_w {
            15.
        } else {
            18.
        };
        f.text(52., 32., sz, title, false, title_w);
    } else {
        f.text(23., 32., 18., title, false, w - 80.);
    }
    let hot = f.target(Close, [x + w - 56., y + 13., 36., 36.]);
    if hot {
        f.pen.round(x + w - 56., y + 13., 36., 36., 7., f.key);
    }
    view::Icon::Close.draw(
        f.pen,
        x + w - 38.,
        y + 31.,
        19.,
        if hot { accent } else { sub },
    );
    match page {
        Help => help::draw(&mut f, w, h),
        Settings => settings::draw(&mut f, store, app, update),
        Repair => repair::draw(&mut f, w, h),
        Preview => unreachable!(),
        About => about::draw(&mut f, store, update),
        Autoplay(i) => browser::guide(&mut f, app, i),
        Wallpaper => {
            let name = f
                .panel
                .wall_path
                .as_deref()
                .and_then(|p| p.file_name())
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            f.text(23., 78., 15., &name, false, w - 46.);
            f.text(
                23.,
                111.,
                12.,
                tr("元の画像を参照します。表示方法や透明度は「設定 → 背景」で変更できます。"),
                true,
                w - 46.,
            );
            f.footer(w, h, tr("設定する"));
        }
        Colors => colors::draw(&mut f, w, h),
        Output => {
            f.text(
                23.,
                73.,
                13.,
                tr("切り替え時は全ペインを一時停止します"),
                true,
                w - 45.,
            );
            for (j, label) in f
                .panel
                .options
                .clone()
                .iter()
                .enumerate()
                .skip(f.panel.offset)
                .take(6)
            {
                let top = 97. + (j - f.panel.offset) as f32 * 43.;
                let selected = f.panel.device == Some(j);
                let hot = f.target(Pick(j), [x + 23., y + top, w - 46., 37.]);
                let bg = if selected {
                    blend(f.bg, f.accent, 0.13)
                } else if hot {
                    f.key
                } else {
                    f.bg
                };
                f.pen.round(x + 23., y + top, w - 46., 37., 7., bg);
                let ink = if selected || hot { accent } else { f.sub };
                f.pen.dot(x + 44., y + top + 18., 8., ink);
                f.pen.dot(x + 44., y + top + 18., 6.5, bg);
                if selected {
                    f.pen.dot(x + 44., y + top + 18., 4., accent)
                }
                f.text(
                    64.,
                    top + 18.,
                    14.,
                    if label.is_empty() {
                        tr("システムの既定")
                    } else {
                        label
                    },
                    false,
                    w - 99.,
                );
            }
            f.button(23., h - 54., 175., tr("現在の出力先に再接続"), Alt, false);
            f.button(210., h - 54., 115., tr("一覧を更新"), Section(0), false);
            f.button(w - 120., h - 54., 96., tr("適用"), Apply, true)
        }
        Presets(i) => eq::draw(&mut f, store, &app.panes[i], w, h),
        Menu(..) | AddMenu(_) => unreachable!(),
        Batch => batch::draw(&mut f, app, w, h),
        Edit(i, k) => {
            let p = &app.panes[i];
            let Some(t) = p.queue.get(k) else { return };
            f.text(22., 67., 12., &t.source(), true, w - 44.);
            f.text(22., 106., 14., tr("表示名"), false, 66.);
            f.field(87., 88., 391., 0, tr("ファイル名を使用"));
            f.text(22., 146., 14., tr("再生範囲"), false, 152.);
            f.button(357., 129., 121., tr("全体に戻す"), Pick(0), false);
            let d = p.row_duration(k);
            f.rail(d);
            for (j, label) in [tr("開始"), tr("終了")].iter().enumerate() {
                let x = 22. + j as f32 * 234.;
                f.text(x, 236., 14., label, false, 80.);
                if k == p.index {
                    f.button(
                        x + 103.,
                        219.,
                        119.,
                        tr("現在位置で指定"),
                        Pick(j + 1),
                        false,
                    )
                }
                f.field(
                    x,
                    260.,
                    222.,
                    j + 1,
                    if j == 0 { "0:00" } else { tr("最後まで") },
                );
                f.text(
                    x,
                    332.,
                    13.,
                    if j == 0 {
                        tr("フェードイン")
                    } else {
                        tr("フェードアウト")
                    },
                    false,
                    119.,
                );
                f.field(x + 122., 314., 76., j + 3, "0");
                f.text(x + 204., 332., 13., tr("秒"), true, 18.);
                f.track_fade(x, j + 3);
            }
            f.pen.rect(x + 22., y + 403., w - 44., 1., f.line);
            f.text(22., 432., 14., tr("音量補正"), false, 97.);
            let warning = f.volume_control(129., 432., 183., 5, Track::MAX_VOLUME);
            f.button(415., 415., 63., "100%", Pick(3), false);
            let hint = if warning.is_some() {
                if t.is_web() {
                    tr("音量を増幅します。ブラウザーの出力上限は 100% です。")
                } else {
                    tr("音量を増幅します。適用前にヘッドホンの音量をご確認ください。")
                }
            } else if f.panel.fields[5].trim().parse::<u8>() == Ok(0) {
                tr("この項目は無音で再生されます。")
            } else {
                tr("この項目だけに適用します。100% で元の音量に戻ります。")
            };
            f.pen.text(
                hint,
                x + 22.,
                y + 476.,
                12.,
                warning.unwrap_or(f.sub),
                false,
                w - 44.,
            );
            f.button(22., h - 54., 127., tr("複製して追加"), Alt, false);
            f.footer(w, h, tr("適用"))
        }
        Library(i) => library::draw(&mut f, &store.data, app, i, w),
        Name(i, _) => library::name(&mut f, &store.data, i, w, h),
        Folder(..) => {
            f.field(22., 68., w - 44., 0, tr("フォルダー名"));
            f.footer(w, h, tr("保存"))
        }
        Check(c) => {
            let (text, ok) = match c {
                Confirm::DeletePreset(_) => (tr("この EQ プリセットを削除しますか？"), tr("削除")),
                Confirm::OverwritePreset(..) => {
                    (tr("同じ名前の EQ プリセットを上書きしますか？"), tr("上書き"))
                }
                Confirm::Forget => (tr("専用のタブを閉じてペアリングを解除しますか？"), tr("解除")),
                Confirm::Web(_) => (
                    tr("ブラウザーで本編を確認しましたか？ この動画に範囲を適用します。"),
                    tr("本編を確認"),
                ),
                Confirm::Migrate => (
                    tr("旧 Mimi Native の設定・キュー・保存項目をこのフォルダーへコピーしますか？"),
                    tr("引き継ぐ"),
                ),
                Confirm::Loud => (
                    tr("100% を超えると、急に大きな音が出ることがあります。 ヘッドホンを外して確認してください。次回からは確認しません。"),
                    tr("許可する"),
                ),
                Confirm::Clear(_) => (tr("このペインのキューを空にしますか？"), tr("空にする")),
                Confirm::Load(..) => (
                    tr("現在のキューを置き換えますか？ 未保存の変更は失われます。"),
                    tr("開く"),
                ),
                Confirm::Delete(_) => (
                    tr("保存した項目を削除しますか？ 音源ファイルは残ります。"),
                    tr("削除"),
                ),
                Confirm::Replace(..) => (tr("同じ名前の保存内容を上書きしますか？"), tr("上書き")),
                Confirm::Quit => (
                    tr("保存できませんでした。変更を保存せずに終了しますか？"),
                    tr("終了"),
                ),
            };
            if matches!(c, Confirm::Migrate | Confirm::Loud | Confirm::Web(_)) {
                let split = text
                    .char_indices()
                    .nth(29)
                    .map(|(i, _)| i)
                    .unwrap_or(text.len());
                let (line1, line2) = text.split_at(split);
                f.text(22., 70., 13., line1, false, w - 44.);
                f.text(22., 92., 13., line2, false, w - 44.);
            } else {
                f.text(22., 85., 14., text, false, w - 44.)
            }
            if let Confirm::Replace(_, k) | Confirm::Delete(k) = c {
                if let Some(item) = store.data.items.get(k) {
                    let folder = if item.folder.is_empty() {
                        tr("未分類")
                    } else {
                        &item.folder
                    };
                    f.text(
                        22.,
                        113.,
                        13.,
                        &format!("{folder}　/　{}", item.name),
                        true,
                        w - 44.,
                    );
                }
            }
            if c == Confirm::Migrate {
                f.text(
                    22.,
                    113.,
                    12.,
                    tr("元のデータは残ります。新規で始める場合は「引き継がない」。"),
                    true,
                    440.,
                );
                f.button(222., h - 54., 130., tr("引き継がない"), Close, false);
                f.button(w - 122., h - 54., 100., ok, Apply, true)
            } else {
                f.footer(w, h, ok)
            }
        }
        Sleep | Alarm => clock::draw(&mut f, prefs, tm, page, w, h),
        Ringing => clock::ringing(&mut f, tm, w, h),
    }
    if !f.panel.error.is_empty() && !matches!(page, Library(_) | Settings | About) {
        let e = f.panel.error.clone();
        f.text(22., h - 76., 12., &e, false, w - 44.)
    }
}

impl App<'_> {
    pub(crate) fn drag_control(&mut self) {
        let x = self.pointer.0;
        match self.panel.slider {
            Some(cmd @ (Hue | Shade)) => self.panel.drag_color(cmd, self.pointer),
            Some(Adjust(_)) => self.settings_slider(x),
            Some(Slide(3 | 4, ..)) if matches!(self.panel.page, Some(Edit(..))) => {
                self.edit_slider(x)
            }
            Some(Slide(..)) => self.clock_slider_at(x),
            _ => (),
        }
    }

    fn edit_slider(&mut self, x: f32) {
        let Some(cmd @ Slide(i, 0, max)) = self.panel.slider else {
            return;
        };
        let Some((_, r)) = self.panel.hits.iter().find(|v| v.0 == cmd) else {
            return;
        };
        let n = timers::fade::seconds((x - r[0] - 7.) / (r[2] - 14.), 0., max.into());
        self.panel.set(i, n.to_string());
        self.panel.error.clear();
    }

    pub fn show(&mut self, page: Page) {
        if self.mini {
            self.resize_mini()
        }
        self.hint_shown = false;
        self.hovered = std::time::Instant::now();
        self.pressed = None;
        self.row_drag = None;
        self.last_click = None;
        self.mini_volume = None;
        let prefs = &self.store.data.prefs;
        let fields = match page {
            Settings => vec![],
            Batch => vec![String::new()],
            Folder(set, edit) => vec![if edit {
                self.store.data.folder_names(set)[self.panel.folder - 2].clone()
            } else {
                String::new()
            }],
            Colors => prefs
                .raw_palette()
                .iter()
                .map(|v| format!("#{v:06X}"))
                .collect(),
            Edit(i, k) => {
                if let Some(t) = self.player.panes[i].queue.get(k) {
                    track_fields(t)
                } else {
                    return;
                }
            }
            Library(None) => vec![String::new(), String::new()],
            Library(Some(_)) | Presets(_) => vec![String::new()],
            Name(i, k) => match library::fields(self, i, k) {
                Ok(fields) => fields,
                Err(message) => {
                    if self.panel.page.is_some() {
                        self.panel.error = message.into();
                    } else {
                        self.notify(message);
                    }
                    return;
                }
            },
            Sleep => vec![prefs.sleep_fade.to_string()],
            Alarm => vec![prefs.alarm_fade.to_string(), prefs.alarm_volume.to_string()],
            _ => vec![],
        };
        let mut next = Panel::new(page, fields);
        next.anchor = self.pointer;
        if matches!(page, Sleep | Alarm) {
            next.setup_clock(&self.timers, prefs)
        }
        if let Check(Confirm::Web(i)) = page {
            next.token = self.player.panes[i].remote.confirm.clone();
        }
        if page == Colors {
            next.auto_colors = prefs.auto_colors();
        }
        if page == Output {
            next.devices(&self.player.output);
        }
        self.panel.library_drag = None;
        if self.panel.page.is_some()
            && (matches!(page, Check(_) | Ringing | Folder(..) | Help | Autoplay(_))
                || matches!(self.panel.page, Some(Library(_))) && matches!(page, Name(..))
                || self.panel.page == Some(Settings)
                    && matches!(page, Colors | Output | About | Preview | Repair)
                || self.panel.page == Some(Batch) && page == Settings)
        {
            self.panel.cancel_clock_drag();
            next.resume = Some(Box::new(std::mem::take(&mut self.panel)))
        }
        self.panel = next;
        self.window().set_ime_allowed(!self.panel.fields.is_empty());
    }
    pub(super) fn end_panel(&mut self) {
        if self.panel.page == Some(Ringing) && self.timers.error.is_none() {
            if let Some(elapsed) = self.timers.alarm_elapsed(timers::now()) {
                let result = if self.timers.snoozing {
                    tr("5 分後にもう一度鳴らします")
                } else {
                    tr("目覚ましを停止しました")
                };
                self.notify(trf!(
                    "{result}  ·  セットから {elapsed}",
                    result = result,
                    elapsed = elapsed
                ));
            }
        }
        self.timers.stop_preview();
        self.panel = self.panel.resume.take().map(|p| *p).unwrap_or_default();
        // A running sleep timer can expire while Help or the alarm is on top.
        if self.panel.page == Some(Sleep)
            && self.panel.fields.is_empty()
            && self.timers.sleep.is_none()
        {
            self.panel = Panel::default();
        }
        self.panel.click = None;
        self.panel.hits.clear();
        self.window().set_ime_allowed(!self.panel.fields.is_empty());
    }
    pub fn set_range(&mut self, x: f32) {
        let Some(Edit(i, k)) = self.panel.page else {
            return;
        };
        let Some((_, r)) = self.panel.hits.iter().find(|h| h.0 == Range) else {
            return;
        };
        let d = self.player.panes[i].row_duration(k);
        if d <= 0. {
            return;
        }
        let t = ((x - r[0]) / r[2]).clamp(0., 1.) as f64 * d;
        let f = &self.panel.fields;
        let a = parse_time(&f[1]).unwrap_or(0.);
        let b = if let Some(v) = f[2].strip_prefix('-') {
            d - parse_time(v).unwrap_or(0.)
        } else {
            parse_time(&f[2]).filter(|&n| n > 0.).unwrap_or(d)
        };
        let handle = *self
            .panel
            .range
            .get_or_insert(if (t - a).abs() < (t - b).abs() { 1 } else { 2 });
        self.panel.set(
            handle,
            if handle == 1 {
                stamp(t.min((b - 0.1).max(0.)))
            } else if t >= d {
                String::new()
            } else {
                stamp(t.max(a + 0.1).min(d))
            },
        );
    }
    fn flush_library(&mut self) {
        self.store.data.sync_folders();
        match self.store.save(&self.player) {
            Ok(()) => self.notify(tr("保存しました")),
            Err(e) => self.notify(trf!("保存できません　{e}", e = e)),
        }
    }
    fn check(&mut self, c: Confirm) {
        let token = std::mem::take(&mut self.panel.token);
        self.end_panel();
        match c {
            Confirm::Migrate => match self.store.migrate() {
                Ok(()) => {
                    let old = self.player.count;
                    self.store.restore(&mut self.player);
                    let new = self.player.count;
                    if old != new {
                        self.window().set_min_inner_size(Some(crate::min_size(new)));
                    }
                    let p = &self.store.data.prefs;
                    let _ = self
                        .window()
                        .request_inner_size(winit::dpi::LogicalSize::new(
                            p.widths[new - 1],
                            p.height,
                        ));
                    self.flush_library()
                }
                Err(e) => {
                    self.show(Check(Confirm::Migrate));
                    self.panel.error = e.to_string()
                }
            },
            Confirm::Web(i) => self.player.web_confirm(i, &token),
            Confirm::Loud => self.confirm_alarm_boost(),
            Confirm::Forget => {
                if !self.player.companion.forget() {
                    self.panel.error = tr("接続情報を削除できませんでした").into()
                }
            }
            Confirm::DeletePreset(k) => {
                self.store.data.eq_presets.remove(k);
                self.flush_library()
            }
            Confirm::OverwritePreset(i, k) => {
                self.store.data.eq_presets[k].1 = self.player.panes[i].eq;
                self.end_panel();
                self.flush_library()
            }
            Confirm::Quit => self.quit = true,
            Confirm::Clear(i) => self.player.clear(i),
            Confirm::Load(i, k) => self.open_item(i, k),
            Confirm::Replace(i, k) => {
                let v = &self.store.data.items[k];
                self.save_item(i, Some(k), v.name.clone(), v.folder.clone())
            }
            Confirm::Delete(k) => self.delete_item(k),
        }
    }
    fn import_lists(&mut self) {
        if !self.store.available() {
            self.panel.error = tr("保存先を確認してください").into();
            return;
        }
        #[cfg(windows)]
        let path = rfd::FileDialog::new()
            .set_parent(self.window())
            .set_title(tr("Classic の playlists.v1.json を選択"))
            .add_filter("Mimi playlists", &["json"])
            .pick_file();
        #[cfg(not(windows))]
        let path = crate::pick(self.window()).into_iter().next();
        let Some(path) = path else { return };
        match store::import::read(&path) {
            Err(e) => self.panel.error = e,
            Ok((items, skipped, folders)) => {
                let old_folders = self.store.data.folders.clone();
                for (n, names) in [folders.lists, folders.sets].into_iter().enumerate() {
                    self.store.data.folders[n].extend(
                        names.into_iter().filter(|s| {
                            s.chars().count() <= 80 && !s.chars().any(char::is_control)
                        }),
                    )
                }
                let previous = self.store.data.items.len();
                let mut added = 0;
                for v in items {
                    if !self
                        .store
                        .data
                        .items
                        .iter()
                        .any(|q| q.set == v.set && q.folder == v.folder && q.name == v.name)
                    {
                        self.store.data.items.push(v);
                        added += 1
                    }
                }
                self.store.data.sync_folders();
                self.end_panel();
                match self.store.save(&self.player) {
                    Ok(()) => self.notify(trf!(
                        "{added} 件を追加しました。非対応 {skipped} 件、同名は上書きしません",
                        added = added,
                        skipped = skipped
                    )),
                    Err(e) => {
                        self.store.data.items.truncate(previous);
                        self.store.data.folders = old_folders;
                        self.notify(trf!("取り込みの保存に失敗しました　{e}", e = e))
                    }
                }
            }
        }
    }
    pub fn panel_action(&mut self, c: Cmd) {
        let Some(page) = self.panel.page else { return };
        self.panel.error.clear();
        if let Read(doc) = c {
            if let Err(error) = doc.open() {
                if page == Settings {
                    self.notify(error);
                } else {
                    self.panel.error = error;
                }
            }
            return;
        }
        if let Field(i) = c {
            self.panel.focus(i);
            return;
        }
        if matches!(c, Slide(..) | Adjust(_) | Hue | Shade) {
            self.panel.slider = Some(c);
            self.drag_control();
            return;
        }
        if c == Range {
            self.set_range(self.pointer.0);
            return;
        }
        if c == Close && page != Ringing {
            if page == Check(Confirm::Migrate) {
                self.store.legacy = false;
                store::demos(&mut self.player)
            }

            self.end_panel();
            return;
        }
        match page {
            Check(confirm) => {
                if c == Apply {
                    self.check(confirm)
                }
            }
            Help => {
                if let Section(i) = c {
                    self.panel.tab = i;
                    self.panel.cursor = Some(1 + i)
                } else if c == Alt {
                    self.autoplay(None)
                } else {
                    self.end_panel()
                }
            }
            Presets(i) => self.preset_action(i, c),
            Output => self.output_action(c),
            Colors => self.color_action(c),
            Preview => self.end_panel(),
            About => self.about_action(c),
            Autoplay(i) => self.autoplay_action(i, c),
            Settings => self.settings_action(c),
            Repair => self.repair_action(c),
            Wallpaper => {
                let path = self.panel.wall_path.take();
                self.end_panel();
                if let Some(path) = path.filter(|_| c == Apply) {
                    self.set_background(path)
                }
            }
            Menu(i, k) => self.menu_action(i, k, c),
            AddMenu(i) => self.add_action(i, c),
            Batch => self.batch_action(c),
            Edit(i, k) => {
                let p = &self.player.panes[i];
                let Some(t) = p.queue.get(k) else {
                    self.end_panel();
                    return;
                };
                match c {
                    Pick(0) => {
                        for (j, s) in ["0:00", "", "0", "0"].iter().enumerate() {
                            self.panel.set(j + 1, s.to_string())
                        }
                    }
                    Pick(n @ 1..=2) => self.panel.set(n, stamp(p.state.position)),
                    Pick(3) => {
                        self.panel.set(5, "100".into());
                        self.panel.error.clear();
                    }
                    Alt | Apply => match read_track(t, &self.panel.fields, p.row_duration(k)) {
                        Err(e) => self.panel.error = e.into(),
                        Ok(t) => {
                            if c == Alt {
                                self.player.copy_edit(i, k, t)
                            } else {
                                self.player.edit(i, k, t)
                            }
                            self.end_panel()
                        }
                    },
                    _ => (),
                }
            }
            Folder(set, edit) => self.folder_action(set, edit),
            Library(i) => self.library_action(i, c),
            Name(i, k) => self.name_action(i, k, c),
            Sleep | Alarm => self.clock_action(page, c),
            Ringing => {
                if c == Alt {
                    self.timers.snooze()
                } else {
                    self.timers.stop()
                }
                self.end_panel()
            }
        }
    }
}
impl Panel {
    pub fn tip(&self, at: (f32, f32)) -> Option<&'static str> {
        let c = self.hit(at)?;
        let tip = match (self.page?, c) {
            (Sleep | Alarm, Pick(0..=4) | Hand(0..=4)) => {
                tr("候補をダブルクリックで開始。右クリックで編集")
            }
            (Sleep | Alarm, Pick(9) | Hand(6)) => tr("数字で入力  ·  F2"),
            (Alarm, Hand(_)) => tr("針をドラッグ。Shift で刻み幅を切り替え"),
            (Alarm, Pick(24)) => {
                tr("今回の目覚ましが終わるまで有効。画面は消灯でき、手動スリープも可能です。")
            }
            (Alarm, Pick(20)) => tr("針をドラッグ。Shift で刻み幅を切り替え"),
            (Sleep | Alarm, Pick(29)) => tr("時間候補を初期値に戻す"),
            (Alarm, Pick(5)) => tr("目覚まし専用の音源を選択。ファイルのドロップもできます。"),
            (Alarm, Pick(6)) => tr("内蔵のアラーム音に戻す"),
            (Alarm, Pick(8)) => tr("現在の音量で最長 8 秒間試聴。もう一度押すと停止。"),
            (Alarm, Pick(10)) => tr("指定した時刻に 1 回鳴らす。過ぎた時刻は翌日です。"),
            (Alarm, Pick(11)) => tr("セットした時点から指定した分数が経つと鳴らす"),
            (Alarm, Slide(1, ..) | Field(1)) => {
                tr("目覚まし専用の音量を 0～150% で保存します。100% 超は初回に確認します。")
            }
            (Sleep | Alarm, Pick(13) | Field(0) | Slide(0, ..)) => {
                tr("1～600 秒。短い時間ほど細かく調整できます。スリープは停止時間以内です。")
            }
            (Sleep, Apply) => tr("全ペインを指定した時間後に一時停止します"),
            (Alarm, Apply) => tr("この起動中に 1 回だけ鳴らします。PC を起こす機能はありません。"),
            (Sleep | Alarm, Alt) => tr("現在の予約を解除します"),
            (Sleep, Pick(7)) => tr("今の停止予定を 10 分延長します"),
            (Library(_), Pick(_)) => tr("クリックで開く。左のフォルダーへドラッグすると移動。"),
            (Library(None), Alt | Field(1)) => {
                tr("表示中のペインを選択したフォルダーに保存。全体音量は含みません。")
            }
            (Library(Some(_)), Alt) => tr("このペインのキューをプレイリストとして保存"),
            (Name(Some(_), None), Section(3)) => {
                tr("オフなら、開くペインの EQ 設定を引き継ぎます。")
            }
            (Library(_), Rename(_)) => tr("音源を変更せず、名前と保存先を編集"),
            (Library(_), Delete(_)) => tr("保存した項目だけを削除します。音源ファイルは残ります。"),
            (Library(_), FolderRow(_)) => {
                tr("このフォルダーを表示。ホイールでフォルダー一覧をスクロール。")
            }
            (Library(_), Section(0)) => tr("今のカテゴリにフォルダーを作成"),
            (Library(_), Section(2)) => tr("空のフォルダーを削除"),
            (Name(..), Field(1) | FolderRow(_)) => {
                tr("保存先を選択、または新しいフォルダー名を入力")
            }
            (Presets(_), Pick(_)) => tr("10 帯域をこのペインに適用し、EQ をオンにします"),
            (Presets(_), Apply) => tr("現在の EQ を全ペインで使えるプリセットとして保存"),
            (Edit(..), Range) => tr("開始と終了のうち近い方のハンドルをドラッグして調整"),
            (Edit(..), Field(1)) => {
                tr("秒、分:秒、時:分:秒に対応。終了に −10 と入力すると末尾の10秒前まで。")
            }
            (Edit(..), Field(5) | Slide(5, ..) | Pick(3)) => {
                tr("この項目だけに適用します。100% で元の音量に戻ります。")
            }
            (Edit(..), Field(2)) => tr("空欄で最後まで。−10 と入力すると末尾の 10 秒前まで。"),
            (Edit(..), Field(3 | 4) | Slide(..)) => {
                tr("短い秒数は細かく、長い秒数は大きく調整。0 ～ 300 秒。0 で無効。")
            }
            (AddMenu(_), Pick(21)) => {
                tr("選んだフォルダーとサブフォルダーの音源を追加します（8 階層まで）")
            }
            (AddMenu(_), Pick(menu::VIDEOS)) => {
                tr("視聴 URL の入力や貼り付け、動画一覧の取り込みを同じ画面で行えます")
            }
            (Batch, Field(0)) => {
                tr("URL を空白か改行で区切って入力し、一覧を確認して Enter で追加")
            }
            (Batch, Pick(0)) => tr("ブラウザーで選択した動画のリンクを貼り付けます  ·  Ctrl+V"),
            (Batch, Pick(1)) => tr("YouTube のプレイリスト CSV や視聴リンクを含む HTML を開きます"),
            (Batch, Pick(2)) => tr("オフにすると、追加先にすでにある動画も追加します"),
            (Batch, Section(_)) => tr("追加先を選び、キュー内の動画との重複を確認します"),
            (Batch, Apply) => tr("一覧の動画を選んだペインに追加します  ·  Enter"),
            (Settings, Pick(0..=2)) => tr("システムの配色に合わせるか、ライト・ダークに固定します"),
            (Settings, Swatch(0)) => tr("基本色を変更"),
            (Settings, Swatch(1)) => tr("ペイン 1 の色を変更"),
            (Settings, Swatch(2)) => tr("ペイン 2 の色を変更"),
            (Settings, Swatch(3)) => tr("ペイン 3 の色を変更"),
            (Settings, Pick(3)) => tr("操作ボタンの基本色と、各ペインの自動・手動の配色を設定"),
            (Settings, Pick(10)) => tr("キューと再生中の曲のジャケットをまとめて切り替えます"),
            (Settings, Pick(18)) => tr("ブラウザーから動画の画像を受け取って表示します"),
            (Settings, Pick(19)) => tr("オフにすると、このヒントを非表示にします"),
            (Settings, Pick(53)) => {
                tr("更新の確認、ライセンス・更新履歴・プライバシー情報、環境情報のコピー")
            }
            (About, Pick(0)) => tr("バージョン、OS、CPU の種類、表示倍率をコピーします"),
            (About, Pick(2)) => tr("GitHub で Windows 用の Mimi の配布状況を確認します"),
            (About, Pick(3)) => {
                tr("起動時に前回の確認から 24 時間以上たっていれば GitHub に問い合わせます")
            }
            (About, Pick(4)) => tr("GitHub のプレリリースも更新候補に含めます"),
            (_, Read(_)) => tr("配布 ZIP に同梱の文書をメモ帳で開きます"),
            (Settings, Pick(47)) | (Help, Alt) => {
                tr("Firefox の自動再生許可と Chrome での再生手順を確認します")
            }
            (Settings, Pick(54)) => tr("背景の表示を解除します。画像ファイルは残ります"),
            (Settings, Pick(55)) => tr("設定画面を隠します。クリックまたは Esc で戻ります"),
            (Settings, Pick(57)) => {
                tr("画像を残して濃さ・透明度・ぼかし・配置・ミニ表示を初期値に戻します")
            }
            (Settings, Adjust(_)) => {
                tr("ドラッグまたはホイールで調整。Tab で選んだときは左右キーで微調整")
            }
            (Settings, Section(4)) => {
                tr("エクスプローラーから開くときの追加先・再生方法・関連付け")
            }
            (Settings, Section(5)) => {
                tr("保存先の確認、参照切れの修正、Classic のライブラリの取り込み")
            }
            (Output, Pick(_)) => tr("選んだ出力機器は「適用」を押してから使います"),
            (Colors, Pick(_)) => tr("変更する色を選択。上下キーや Tab でも切り替えられます"),
            (Colors, Hue) => tr("円に沿ってドラッグして色相を選びます"),
            (Colors, Shade) => tr("右ほど鮮やかに、上ほど明るくなります"),
            (Colors, Field(_)) => tr("6桁のカラーコードを入力できます"),
            (Colors, Section(2)) => tr("基本色の変更をペイン 1 に反映します"),
            (Colors, Section(4 | 6)) => {
                tr("基本色に合わせてほかのペインと見分けやすい色を選びます")
            }
            (Colors, Section(_)) => tr("このペインだけ色を指定します"),
            (Colors, Alt) => tr("「適用」を押すまで配色の変更は保存されません"),
            (Settings, Language(_)) => {
                tr("Mimi の表示言語を変更します。設定と操作ガイドにも反映します。")
            }
            (Settings, Pick(48)) => {
                tr("移動したファイルの参照先を、対象件数を確認してから変更します")
            }
            (Settings, Pick(6..=8)) => tr("ペイン数を変えたときのウィンドウの横幅を選択"),
            (Settings, Pick(9)) => tr("終了時のキューと位置を次回起動時に停止状態で復元"),
            (Settings, Pick(11)) => {
                tr("ローカル音源と目覚ましの出力先を選択。動画はブラウザー側で設定します。")
            }
            (Settings, Pick(17)) => tr("最小化したときに通知領域に格納します"),
            (Settings, Pick(30)) => tr("開いたファイルを常にペイン 1 で受け取る"),
            (Settings, Pick(31)) => tr("最後に操作したペインで受け取る"),
            (Settings, Pick(32)) => tr("空の列または停止中のデモ列を優先。なければペイン 1。"),
            (Settings, Pick(33)) => tr("末尾にまとめて追加し、追加した先頭の曲から再生"),
            (Settings, Pick(34)) => tr("末尾に追加するだけで再生は切り替えません"),
            (Settings, Pick(35)) => tr("現在の曲のすぐ後ろに追加。再生は切り替えません。"),
            (Settings, Pick(36)) => tr("対象のキューを空にしてから、開いた曲を再生します"),
            (Settings, Pick(37)) => {
                tr("このユーザーの「プログラムから開く」に登録。既定は変更しません。")
            }
            (Settings, Pick(38)) => {
                tr("フォルダーの移動や削除の前に、このアプリの候補登録を解除します")
            }
            (Settings, Pick(39)) => tr("Windows の設定で拡張子ごとに既定のプレーヤーを選択"),
            (Settings, Pick(40 | 41)) => {
                tr("ブラウザーの Mimi Companion に接続コードを入力してください")
            }
            (Settings, Pick(42)) => tr("発行したコードを無効にして接続待ちを取り消します"),
            (Settings, Pick(49)) => {
                tr("ペアリングを解除して、別のブラウザーに切り替えられるようにします")
            }
            (Settings, Pick(68)) => {
                tr("GitHub の配布ページを開きます。ZIP の使い方は連携ガイドをご覧ください")
            }
            (Settings, Pick(45 | 46)) => tr("既定のブラウザーで拡張機能のストアを開きます"),
            (Settings, Section(3)) | (Batch, Alt) => tr("Mimi Companion を使って動画を再生"),
            (_, Close) => tr("閉じる  ·  Esc"),
            _ => return None,
        };
        Some(tip)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parse_time_parts() {
        assert_eq!(parse_time("1：02：03.025"), Some(3723.025));
        for x in ["0:60", "1.1:2", "0:", "1::3", "NaN", "1.0000", "-10"] {
            assert_eq!(parse_time(x), None)
        }
        assert_eq!(stamp(3661.125), "1:01:01.125");
    }
    #[test]
    fn track_volume_is_unity_by_default_and_bounded() {
        let t = Track::default();
        let mut f = track_fields(&t);
        assert_eq!(f[5], "100");
        for v in [0, 60, 100, 101, 150] {
            f[5] = v.to_string();
            let edit = read_track(&t, &f, 45.).unwrap();
            assert_eq!(edit.volume(), v);
            assert_eq!(edit.volume_pct.is_none(), v == 100);
        }
        for bad in ["", "151", "-10", "67.5", "65536"] {
            f[5] = bad.into();
            assert!(read_track(&t, &f, 45.).is_err());
        }
    }

    #[test]
    fn negative_tail_and_fades() {
        let mut f = track_fields(&Track::default());
        f[1] = "0:10".into();
        f[2] = "-15".into();
        f[3] = "1.5".into();
        let t = read_track(&Track::default(), &f, 45.).unwrap();
        assert_eq!(t.bounds(45.), (10., 30.));
        assert_eq!(t.fade_in, 1.5);
        f[4] = "5:00".into();
        assert_eq!(
            read_track(&Track::default(), &f, 500.).unwrap().fade_out,
            300.
        );
        f[4] = "300.1".into();
        assert!(read_track(&Track::default(), &f, 500.).is_err());
        f[4] = "0".into();
        assert!(read_track(&Track::default(), &f, 25.).is_err())
    }
    #[test]
    fn links_preserve_multiple_lines_and_f2_only_edits_presets() {
        let mut p = Panel::new(Batch, vec![String::new()]);
        p.enter("https://nico.ms/sm123\nhttps://youtu.be/abcdefghijk");
        assert_eq!(p.batch.len(), 2);
        assert!(p.key(KeyCode::Enter, None, false, false) == Some(Apply));
        assert!(p.key(KeyCode::F2, None, false, false).is_none());
        for page in [Sleep, Alarm] {
            let mut p = Panel::new(page, vec!["30".into()]);
            assert!(p.key(KeyCode::F2, None, false, false) == Some(Pick(9)));
        }
    }
    #[test]
    fn unicode_edit() {
        let mut p = Panel::new(Settings, vec!["初期".into()]);
        p.enter("声と雨");
        p.key(KeyCode::ArrowLeft, None, false, false);
        p.key(KeyCode::Backspace, None, false, false);
        assert_eq!(p.fields[0], "声雨");
    }
}
