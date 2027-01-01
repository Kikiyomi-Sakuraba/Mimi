//! The full and mini windows share the same player and action map. Geometry
//! uses logical pixels. The Pen applies monitor scaling at the raster boundary.
use crate::i18n::t as tr;
use crate::{
    art::{self, Cache},
    mixer::Channel,
    paint::{blend, Ink, Pen},
    player::{Pane, Player, Track},
};
#[path = "icons.rs"]
pub(crate) mod icons;
mod queue;
#[path = "view/web.rs"]
mod web;
pub(crate) use icons::Icon;
pub use web::WebArt;
pub(crate) use web::{connection_color, connection_label};
use Action::*;

// One queue grid for drawing, hit testing, scrolling and drag destinations.
const ROW: f32 = 42.;
const WAVE_MAX: f32 = 185.;
const MINI_ROW: f32 = 30.;
const GUTTER: f32 = 16.;
const PANE_RADIUS: f32 = 19.;
const CONTROLS_MAX: f32 = 500.;
const TRANSPORT_MAX_STEP: f32 = 58.;
const MINI_BUTTON: f32 = 47.;
const PAN_LABEL: f32 = 12.;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    All,
    Master,
    Count(usize),
    Mini,
    Sleep,
    Alarm,
    Help,
    Settings,
    Output,
    Sets,
    Playlist(usize),
    Save(usize),
    Add(usize),
    AddMenu(usize),
    Autoplay(usize),
    WebFocus(usize),
    WebConfirm(usize),
    Clear(usize),
    Time(usize),
    Play(usize),
    Seek(usize),
    Skip(usize, i32),
    Step(usize, isize),
    Repeat(usize),
    Shuffle(usize),
    Mono(usize),
    Cut(usize, Channel),
    Swap(usize),
    Mute(usize),
    Volume(usize),
    Pan(usize),
    Choose(usize, usize),
    /// Pane, maximum first visible row, current first visible row and number of full rows.
    Scroll(usize, usize, usize, usize),
    Remove(usize, usize),
    Edit(usize, usize),
    EqOpen(usize),
    EqToggle(usize),
    EqPreset(usize),
    EqReset(usize),
    EqRemember(usize),
    EqBand(usize, usize),
    MiniVolume(usize),
    Drag,
    Close,
}

#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub action: Action,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
impl Hit {
    pub fn contains(&self, at: (f32, f32)) -> bool {
        at.0 >= self.x && at.0 < self.x + self.w && at.1 >= self.y && at.1 < self.y + self.h
    }
    pub fn fraction(&self, x: f32) -> f32 {
        ((x - self.x) / self.w).clamp(0., 1.)
    }
    /// A drag keeps the point grabbed on the thumb under the pointer. A
    /// click on the rail moves the thumb's center straight to the pointer.
    pub fn grabbed(mut self, at: (f32, f32)) -> Self {
        if let Scroll(_, max, offset, rows) = self.action {
            let thumb = thumb_height(self.h, max, rows);
            let top = self.y + (self.h - thumb) * offset as f32 / max.max(1) as f32;
            if (top..top + thumb).contains(&at.1) {
                self.y += at.1 - (top + thumb / 2.);
            }
        }
        self
    }
    pub fn value(&self, at: (f32, f32)) -> f32 {
        match self.action {
            Scroll(_, max, _, rows) => {
                let thumb = thumb_height(self.h, max, rows);
                ((at.1 - self.y - thumb / 2.) / (self.h - thumb).max(1.)).clamp(0., 1.)
            }
            EqBand(..) => (1. - (at.1 - self.y - 6.) / (self.h - 12.)).clamp(0., 1.),
            Pan(_) | Volume(_) | Master => {
                let u = ((at.0 - self.x - 6.) / (self.w - 12.)).clamp(0., 1.);
                if matches!(self.action, Pan(_)) {
                    (u * 10.).round() / 10.
                } else {
                    u
                }
            }
            _ => self.fraction(at.0),
        }
    }
}
fn thumb_height(span: f32, max: usize, rows: usize) -> f32 {
    let rows = rows as f32;
    (span * rows / (max as f32 + rows)).max(18.).min(span)
}
pub fn time(seconds: f64) -> String {
    let s = seconds as usize;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}
fn margin(w: f32) -> f32 {
    (w * 0.024).round()
}
pub fn pane_width(w: f32, n: usize) -> f32 {
    (w - 2. * margin(w) - GUTTER * (n - 1) as f32) / n as f32
}
/// Invert the 2.4% gutters, accounting for logical-pixel rounding on both sides.
pub fn width_for_panes(pane: f32, n: usize) -> f32 {
    let content = pane * n as f32 + GUTTER * (n - 1) as f32;
    content + 2. * margin(content / 0.952)
}
pub fn pane_for((x, y): (f32, f32), w: f32, n: usize, mini: bool) -> usize {
    let at = if mini {
        y / MINI_ROW
    } else {
        (x - margin(w) + GUTTER / 2.) / (pane_width(w, n) + GUTTER)
    };
    (at as usize).min(n - 1)
}

/// Derived once per pane, shared between painting and wheel scrolling.
struct Layout {
    top: f32,
    bottom: f32,
    inset: f32,
    content: f32,
    controls: f32,
    heading: f32,
    title: f32,
    art: f32,
    wave: f32,
    wave_h: f32,
    control: f32,
    play_d: f32,
    mix: f32,
    buttons: f32,
    eq: f32,
    eq_h: f32,
    queue: f32,
    list: f32,
    rows: usize,
    drop: f32,
    add_h: f32,
}
impl Layout {
    fn new(w: f32, h: f32, open: bool) -> Self {
        // Only these horizontal bounds depend on width. A pane's clock and
        // controls stay on the same rows when resizing or changing pane count.
        let inset = (w * 0.04).clamp(13., 24.);
        let content = w - 2. * inset;
        let controls = content.min(CONTROLS_MAX);

        // Grow from the minimum to the standard height, then leave additional
        // space to the waveform and queue. The clock has its own header slot.
        let growth = (h - 600.).max(0.) / 190.;
        let scale = |lo: f32, hi: f32| lo + (hi - lo) * growth.min(1.);
        let pad = scale(8., 16.);
        let top = 66. + pad;
        let bottom = h - pad;
        let heading = top + PANE_RADIUS;
        let title = top + scale(36., 48.);
        let art = scale(36., 46.);
        let wave = top + scale(80., 113.);
        // Don't round this separately. At fractional DPI an extra pixel of
        // waveform could otherwise momentarily push a whole row out of view.
        let preferred_wave = (72. + 40. * growth).min(WAVE_MAX);
        let transport = scale(46., 66.);
        let play_d = scale(40., 46.);
        let button_gap = scale(35., 42.);
        let queue_gap = scale(21., 30.);

        // Compact the surrounding gaps, never the queue rows. At the
        // minimum height four full tracks still fit above the add button.
        let toolbar = scale(34., if open { 42. } else { 52. });
        let add_h = scale(28., 43.);
        let drop = add_h + scale(7., 15.);
        let clearance = 8.;

        // Keep a full queue row under EQ even at 600 px. Shorten the waveform
        // only if the minimum EQ height, controls and footer cannot all fit.
        let eq_gap = scale(6., 10.);
        let eq_limit = bottom - drop - ROW - toolbar - eq_gap;
        let to_eq = transport + 17. + button_gap + queue_gap - 3.;
        let wave_h = if open {
            // Leave a couple of pixels beyond the minimum clearance so a
            // rounding error at fractional DPI cannot hide the last row.
            preferred_wave.min(eq_limit - clearance - 2. - 140. - wave - to_eq)
        } else {
            preferred_wave
        };
        let control = wave + wave_h + transport / 2.;
        let mix = wave + wave_h + transport + 17.;
        let buttons = mix + button_gap;
        let eq = buttons + queue_gap - 3.;
        // Preserve a glimpse of the next track when there's room. At the
        // minimum height the EQ and one fully usable row take precedence.
        let eq_h = if open {
            (eq_limit - eq - 18.).clamp(140., 235.)
        } else {
            0.
        };
        let queue = if open {
            eq + eq_h + eq_gap
        } else {
            buttons + queue_gap
        };
        let list = queue + toolbar;
        let rows = ((bottom - list - drop - clearance) / ROW).floor().max(0.) as usize;
        Self {
            top,
            bottom,
            inset,
            content,
            controls,
            heading,
            title,
            art,
            wave,
            wave_h,
            control,
            play_d,
            mix,
            buttons,
            eq,
            eq_h,
            queue,
            list,
            rows,
            drop,
            add_h,
        }
    }

    fn transport_step(&self) -> f32 {
        (self.controls / 7.).min(TRANSPORT_MAX_STEP)
    }

    fn mixer_rail(&self) -> f32 {
        // Reserve the speaker and volume readout, a gap and two pan labels.
        (self.controls - 56. - 16. - 2. * PAN_LABEL) / 2.
    }

    fn row_top(&self, slot: usize) -> f32 {
        self.list + slot as f32 * ROW
    }

    fn add_buttons(&self, i: usize, x: f32, right: f32) -> [Hit; 2] {
        let h = self.add_h;
        let menu = 48.;
        let y = self.bottom - self.drop;
        let split = right - menu;
        [
            Hit {
                action: Add(i),
                x,
                y,
                w: split - x,
                h,
            },
            Hit {
                action: AddMenu(i),
                x: split,
                y,
                w: menu,
                h,
            },
        ]
    }
}
pub fn rows_for(w: f32, h: f32, n: usize, eq_open: bool) -> usize {
    Layout::new(pane_width(w, n), h, eq_open).rows.max(1)
}

/// In a three-pane window the list can be just 313 logical pixels wide.
/// Tighten the gaps around covers and tools first, leaving the first 32 px
/// for number dragging. Every row still has a cover and two distinct actions.
struct RowLayout {
    cover: f32,
    size: f32,
    title: f32,
    time_right: f32,
    edit: f32,
    remove: f32,
}
impl RowLayout {
    fn new(x: f32, w: f32) -> Self {
        let narrow = w < 385.;
        let cover = x + if narrow { 35. } else { 41. };
        let size = 32.;
        let edit = x + w - if narrow { 49. } else { 56. };
        Self {
            cover,
            size,
            title: cover + size + if narrow { 6. } else { 12. },
            time_right: edit - if narrow { 18. } else { 23. },
            edit,
            remove: x + w - if narrow { 18. } else { 22. },
        }
    }
}

struct Theme {
    bg: Ink,
    header: Ink,
    card: Ink,
    queue: Ink,
    wave: Ink,
    button: Ink,
    button_edge: Ink,
    nav: Ink,
    line: Ink,
    rail: Ink,
    text: Ink,
    soft: Ink,
    dim: Ink,
    hot: Ink,
    hover: Ink,
    play: Ink,
    grid: Ink,
    count: Ink,
}
const DARK: Theme = Theme {
    bg: 0x101116,
    header: 0x15161d,
    card: 0x1a1b23,
    queue: 0x171820,
    wave: 0x12131a,
    button: 0x22232d,
    button_edge: 0x393a47,
    nav: 0x0e0f15,
    line: 0x32333f,
    rail: 0x414250,
    text: 0xeeeef5,
    soft: 0xbfc0ce,
    dim: 0xa1a2b2,
    hot: 0xff928f,
    hover: 0x272832,
    play: 0x14141c,
    grid: 0x292a37,
    count: 0x292a36,
};
const LIGHT: Theme = Theme {
    bg: 0xeff0f6,
    header: 0xffffff,
    card: 0xffffff,
    queue: 0xfafbfe,
    wave: 0xf3f4fa,
    button: 0xf3f4fa,
    button_edge: 0xdce0ec,
    nav: 0xf3f4fa,
    line: 0xdce0ec,
    rail: 0xbbc2d2,
    text: 0x232535,
    soft: 0x454959,
    dim: 0x62697d,
    hot: 0xbd344e,
    hover: 0xe8eaf3,
    play: 0xffffff,
    grid: 0xdce1ec,
    count: 0xe8eaf3,
};

pub struct View<'v, 'a, 'f> {
    pub pen: &'v mut Pen<'a, 'f>,
    pub hits: Vec<Hit>,
    pub hover: Option<Action>,
    pub pointer: (f32, f32),
    pub drop_pane: Option<usize>,

    pub art: &'v mut Cache,
    pub light: bool,
    pub colors: [Ink; 3],
    pub accent: Ink,
    pub update_available: bool,
    pub mini_volume: Option<usize>,
    pub sleep_label: &'v str,
    pub alarm_label: &'v str,
    pub wall: &'v mut crate::wall::Wall,
    pub web_art: &'v mut WebArt,
    pub eq_presets: &'v [(String, [f32; 10])],
    pub wallpaper: &'v crate::wall::Options,
}

pub(crate) fn name(track: &Track, language: u8) -> String {
    if track.alias.trim().is_empty() {
        if let Some(i) = art::demo_index(&track.path) {
            return crate::i18n::localized(art::NAMES[i], language).into();
        }
    }
    track.title()
}

impl View<'_, '_, '_> {
    fn theme(&self) -> &'static Theme {
        if self.light {
            &LIGHT
        } else {
            &DARK
        }
    }
    fn hit(&mut self, action: Action, x: f32, y: f32, w: f32, h: f32) -> bool {
        self.register(Hit { action, x, y, w, h })
    }
    fn register(&mut self, hit: Hit) -> bool {
        self.hits.push(hit);
        self.hover == Some(hit.action) && hit.contains(self.pointer)
    }
    /// Fixed cells keep time counters stationary as digits change.
    fn mono(&mut self, label: &str, x: f32, y: f32, size: f32, ink: Ink, bold: bool) {
        let advance = size * 0.6;
        for (i, ch) in label.chars().enumerate() {
            if ch != ' ' {
                self.pen.center(
                    ch.encode_utf8(&mut [0; 4]),
                    x + (i as f32 + 0.5) * advance,
                    y,
                    size,
                    ink,
                    bold,
                );
            }
        }
    }
    fn glyph(&mut self, a: Action, icon: Icon, x: f32, y: f32, size: f32, tint: Ink) {
        let edge = size + 14.;
        let c = self.theme();
        let hot = self.hit(a, x - edge / 2., y - edge / 2., edge, edge);
        if hot {
            self.pen
                .round(x - edge / 2., y - edge / 2., edge, edge, 7., c.hover);
        }
        let ink = if hot && matches!(a, Remove(..) | Clear(_)) {
            c.hot
        } else if hot {
            tint
        } else {
            c.soft
        };
        icon.draw(self.pen, x, y, size, ink);
    }
    #[allow(clippy::too_many_arguments)]
    fn button(
        &mut self,
        a: Action,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        label: &str,
        icon: Option<Icon>,
        accent: Ink,
        on: bool,
    ) {
        let c = self.theme();
        let hot = self.hit(a, x, y - h / 2., w, h);
        let frame = if hot {
            accent
        } else if on {
            blend(c.button_edge, accent, 0.53)
        } else {
            c.button_edge
        };
        let bg = if on {
            blend(c.card, accent, if hot { 0.24 } else { 0.14 })
        } else if hot {
            c.hover
        } else {
            c.button
        };
        self.pen.round(x, y - h / 2., w, h, 8., frame);
        self.pen
            .round(x + 1., y - h / 2. + 1., w - 2., h - 2., 7., bg);
        let arrow = matches!(a, EqOpen(_) | EqPreset(_));
        let expanded = matches!(icon, Some(Icon::Eq(true)));
        let ink = if hot || on || expanded {
            accent
        } else {
            c.soft
        };
        if matches!(a, EqPreset(_)) {
            self.pen.text(label, x + 10., y, 13., ink, false, w - 34.);
            Icon::Down.draw(self.pen, x + w - 15., y, 14., ink);
            return;
        }
        let mut sz = if matches!(a, Mini) { 13. } else { 12. };
        let is = if sz == 13. { 19. } else { 16. };
        let gap = if label.is_empty() {
            0.
        } else if matches!(a, Mini) {
            9.
        } else {
            5.
        };
        let offset = if icon.is_some() { is + gap } else { 0. };
        let tail = if arrow { 17. } else { 0. };
        let content = (w - offset - tail - 6.).max(0.);
        // These are fixed command labels, unlike a free-form preset name.
        while sz > 10. && self.pen.width(label, sz, false) > content {
            sz -= 1.;
        }
        let tw = self.pen.width(label, sz, false).min(content);
        let left = x + (w - tw - offset - tail) / 2.;
        if let Some(icon) = icon {
            icon.draw(self.pen, left + is / 2., y, is, ink);
        }
        self.pen
            .text(label, left + offset, y, sz, ink, false, content);
        if arrow {
            let arrow = if expanded { Icon::Up } else { Icon::Down };
            arrow.draw(self.pen, left + offset + tw + 11., y, 12., ink);
        }
    }
    fn play(&mut self, i: usize, p: &Pane, x: f32, y: f32, d: f32) {
        let c = self.theme();
        let mut accent = self.colors[i];
        let hot = p.track().is_some() && self.hit(Play(i), x - d / 2., y - d / 2., d, d);
        if p.track().is_none() {
            accent = blend(c.card, accent, 0.48);
        } else if hot {
            accent = blend(accent, c.play, 0.14);
        }
        self.pen.dot(x, y, d / 2., accent);
        let icon = if p.running() { Icon::Pause } else { Icon::Play };
        icon.draw(self.pen, x, y, if d < 28. { 15. } else { 22. }, c.play);
    }
    fn slider(&mut self, a: Action, x: f32, y: f32, w: f32, u: f32, accent: Ink) {
        let c = self.theme();
        let hot = self.hit(a, x, y - 12., w, 24.);
        self.pen.rect(x, y - 2., w, 4., c.rail);
        let tx = x + 6. + (w - 12.) * u.clamp(0., 1.);
        let start = if matches!(a, Pan(_)) {
            for j in 0..=10 {
                let at = x + 6. + (w - 12.) * j as f32 / 10.;
                if j == 5 {
                    self.pen.rect(at, y - 13., 1., 26., accent);
                } else {
                    self.pen
                        .rect(at, y + 5., 1., 4., blend(c.rail, c.dim, 0.76));
                }
            }
            x + w * 0.5
        } else {
            x
        };
        self.pen
            .rect(start.min(tx), y - 2., (tx - start).abs(), 4., accent);
        self.pen.dot(tx, y, if hot { 7. } else { 6. }, accent);
    }
    fn clock(&mut self, i: usize, p: &Pane, right: f32, y: f32, size: f32) -> f32 {
        let c = self.theme();
        let label = p.time();
        let size = if label.len() > 15 { size - 1. } else { size };
        let left = right - label.len() as f32 * size * 0.6;
        let hot =
            p.track().is_some() && self.hit(Time(i), left - 3., y - 10., right - left + 6., 20.);
        if hot {
            self.pen
                .rect(left, y + size * 0.58, right - left, 1., self.colors[i]);
        }
        let (first, rest) = label.split_at(label.find(' ').unwrap_or(label.len()));
        self.mono(first, left, y, size, self.colors[i], false);
        self.mono(
            rest,
            left + first.len() as f32 * size * 0.6,
            y,
            size,
            if hot { self.colors[i] } else { c.dim },
            false,
        );
        left
    }
    fn cover(&mut self, t: Option<&Track>, x: f32, y: f32, d: f32, accent: Ink) {
        if let Some(url) = t.and_then(Track::url) {
            if !self.web_art.draw(self.pen, url, x, y, d) {
                self.pen
                    .round(x, y, d, d, d * 0.18, blend(self.theme().card, accent, 0.12));
                Icon::Browser.draw(self.pen, x + d / 2., y + d / 2., d * 0.48, accent);
            }
            return;
        }
        if t.is_some_and(|t| self.art.draw(self.pen, &t.path, x, y, d)) {
            return;
        }
        self.pen
            .round(x, y, d, d, d * 0.18, blend(self.theme().card, accent, 0.12));
        Icon::Speaker.draw(self.pen, x + d / 2., y + d / 2., d * 0.48, accent);
    }
    pub fn draw(&mut self, app: &Player, w: f32, h: f32, mini: bool) {
        self.hits.clear();
        self.web_art.update(app);
        let c = self.theme();
        self.wall.prepare(self.wallpaper, w, h, mini);
        self.wall.background(self.pen, c.bg, c.card, mini);
        if mini {
            self.mini(app, w, h);
            return;
        }
        self.header(app, w);
        let width = pane_width(w, app.count);
        if !self.wall.active() {
            let shade = if self.light { 0x454765 } else { 0x000000 };
            for (i, p) in app.panes[..app.count].iter().enumerate() {
                let layout = Layout::new(width, h, p.eq_open && !p.is_web());
                let x = margin(w) + (width + GUTTER) * i as f32;
                for (spread, alpha) in [(6., 0.025), (3., 0.05), (1., 0.075)] {
                    self.pen.round(
                        x - spread,
                        layout.top + 4. - spread,
                        width + spread * 2.,
                        layout.bottom - layout.top + spread * 2.,
                        PANE_RADIUS + spread,
                        blend(c.bg, shade, alpha),
                    );
                }
            }
        }
        for (i, p) in app.panes[..app.count].iter().enumerate() {
            let left = margin(w) + (width + GUTTER) * i as f32;
            self.pane(i, p, left, width, h, app.companion.connection());
        }
        if let Some(msg) = app.output_error.as_ref().or(app.error.as_ref()) {
            let output = app.output_error.is_some();
            let padding = if output { 60. } else { 36. };
            let width = (w - 40.).min(self.pen.width(msg, 13., false) + padding);
            let left = (w - width) / 2.;
            // Leave the add controls accessible while an output device is missing.
            let top = self
                .hits
                .iter()
                .filter(|hit| matches!(hit.action, AddMenu(_)))
                .map(|hit| hit.y)
                .fold(h, f32::min)
                - 48.;
            let hot = output && self.hit(Output, left, top, width, 40.);
            self.pen.round(
                left,
                top,
                width,
                40.,
                9.,
                if hot { 0x513044 } else { 0x332332 },
            );
            if output {
                Icon::Settings.draw(self.pen, left + width - 23., top + 20., 17., 0xffb5bb);
            }
            self.pen.text(
                msg,
                left + 18.,
                top + 20.,
                13.,
                0xffb5bb,
                false,
                width - padding,
            );
        }
    }

    fn header(&mut self, app: &Player, w: f32) {
        let c = self.theme();
        let a = self.accent;
        let compact = w <= 900.;
        let medium = !compact && w <= 1200.;
        let tiny = w < 820.;
        let mid = 33.;
        let left = if tiny { 9. } else { margin(w) };
        self.wall.header(self.pen, w, c.bg, c.header);
        self.pen.rect(0., 65., w, 1., c.line);
        for (j, r) in [3., 10., 14., 7., 3.].iter().enumerate() {
            let x = left + 3. + 6.8 * j as f32;
            self.pen.line(&[(x, mid - r), (x, mid + r)], 3.8, a);
        }
        if !tiny {
            self.pen
                .text("Mimi", left + 44., mid, 24., c.text, true, 74.);
        }
        let divider = left
            + if tiny {
                40.
            } else if compact {
                112.
            } else if medium {
                116.
            } else {
                125.
            };
        self.pen.rect(divider, 15., 1., 35., c.line);
        let playing = app.any_playing();
        let all = if playing {
            tr("一括停止")
        } else if app.resume[..app.count].contains(&true) {
            tr("一括再開")
        } else {
            tr("一括再生")
        };
        let x = divider
            + if compact {
                5.
            } else if medium {
                13.
            } else {
                12.
            };
        let bw = if tiny { 34. } else { 96. };
        let hot = self.hit(All, x, 15., bw, 35.);
        if hot {
            self.pen.round(x, 15., bw, 35., 7., c.hover);
        }
        let icon = if playing { Icon::Pause } else { Icon::Group };
        icon.draw(self.pen, x + 18., mid, 19., a);
        if !tiny {
            self.pen.text(
                all,
                x + 36.,
                mid,
                13.,
                if hot { a } else { c.soft },
                false,
                bw - 37.,
            );
        }
        let speaker = x
            + bw
            + if compact {
                10.
            } else if medium {
                15.
            } else {
                29.
            };
        Icon::Speaker.draw(self.pen, speaker, mid, 19., c.soft);
        let length = if tiny { 72. } else { 90. };
        self.slider(Master, speaker + 18., mid, length, app.master, a);
        let out = speaker + length + 27.;
        self.mono(
            &format!("{:.0}", app.master * 100.),
            out,
            mid,
            13.,
            c.soft,
            false,
        );

        let mini_x = w - margin(w) - MINI_BUTTON;
        self.button(
            Mini,
            mini_x,
            mid,
            MINI_BUTTON,
            39.,
            "",
            Some(Icon::Mini),
            a,
            false,
        );
        let sets_x = mini_x
            - if compact {
                40.
            } else if medium {
                89.
            } else {
                98.
            };
        let hot = self.hit(Sets, sets_x, 15., mini_x - sets_x - 3., 35.);
        if hot {
            self.pen
                .round(sets_x, 15., mini_x - sets_x - 3., 35., 7., c.hover);
        }
        let ink = if hot { a } else { c.soft };
        Icon::Layers.draw(self.pen, sets_x + 17., mid, 19., ink);
        if !compact {
            self.pen.text(
                tr("セット"),
                sets_x + 36.,
                mid,
                13.,
                ink,
                false,
                mini_x - sets_x - 38.,
            );
        }
        let settings = sets_x
            - if compact {
                22.
            } else if medium {
                23.
            } else {
                32.
            };
        let help = settings - if medium { 34. } else { 38. };
        self.glyph(Settings, Icon::Settings, settings, mid, 18., a);
        if self.update_available {
            self.pen.dot(settings + 8., mid - 8., 5., c.header);
            self.pen.dot(settings + 8., mid - 8., 3.5, a);
        }
        self.glyph(Help, Icon::Help, help, mid, 18., a);
        let nav_w = if w < 960. { 154. } else { 201. };
        let nav = help - nav_w - if compact || medium { 23. } else { 32. };
        self.pen.round(nav, 12., nav_w, 42., 10., c.line);
        self.pen.round(nav + 1., 13., nav_w - 2., 40., 9., c.nav);
        let step = (nav_w - 7.) / 3.;
        for n in 1..=3 {
            let x = nav + 5. + step * (n - 1) as f32;
            let selected = app.count == n;
            let hot = self.hit(Count(n), x, 17., step - 3., 32.);
            if selected || hot {
                self.pen.round(
                    x,
                    17.,
                    step - 3.,
                    32.,
                    7.,
                    blend(c.nav, a, if selected { 0.18 } else { 0.09 }),
                );
            }
            let ink = if selected || hot { a } else { c.soft };
            let center = x + (step - 3.) / 2.;
            Icon::Layout(n).draw(self.pen, center - 8., mid, 22., ink);
            self.pen.center(
                &n.to_string(),
                center + if compact { 11. } else { 15. },
                mid,
                14.,
                ink,
                false,
            );
        }
        let mut x = out
            + if compact {
                38.
            } else if medium {
                46.
            } else {
                58.
            };
        for (action, icon, label) in [
            (Sleep, Icon::Moon, self.sleep_label),
            (Alarm, Icon::Alarm, self.alarm_label),
        ] {
            let lw = if label.is_empty() {
                0.
            } else {
                self.pen.width(label, 12., false) + 6.
            };
            let room = nav - x - if action == Sleep { 64. } else { 21. };
            let visible = lw == 0. || lw <= room;
            let width = 34. + if visible { lw } else { 0. };
            let hot = self.hit(action, x - 17., 15., width, 35.);
            if hot {
                self.pen.round(x - 17., 15., width, 35., 7., c.hover);
            }
            let ink = if hot || !label.is_empty() { a } else { c.soft };
            icon.draw(self.pen, x, mid, 19., ink);
            if visible {
                self.pen.text(label, x + 14., mid, 12., a, false, lw);
            } else {
                self.pen.dot(x + 9., mid - 9., 2., a);
            }
            x += width
                + if compact {
                    3.
                } else if medium {
                    5.
                } else {
                    8.
                };
        }
    }

    fn pane(
        &mut self,
        i: usize,
        p: &Pane,
        left: f32,
        width: f32,
        h: f32,
        connection: &crate::companion::Connection,
    ) {
        let c = self.theme();
        let a = self.colors[i];
        let l = Layout::new(width, h, p.eq_open && !p.is_web());
        let d = l.bottom - l.top;
        let over = self.drop_pane == Some(i);
        if over {
            self.pen.round(
                left - 2.,
                l.top - 2.,
                width + 4.,
                d + 4.,
                PANE_RADIUS + 2.,
                a,
            );
        }
        self.pen.round(left, l.top, width, d, PANE_RADIUS, c.line);
        self.wall.pane(
            self.pen,
            [left + 1., l.top + 1., width - 2., d - 2., PANE_RADIUS - 1.],
            c.bg,
            c.card,
        );
        let x = left + l.inset;
        let right = x + l.content;
        // Anchor the marker and heading to the center of the corner arc.
        let marker = left + PANE_RADIUS;
        self.pen.dot(marker, l.heading, 4., a);
        for (index, ch) in format!("PANE 0{}", i + 1).chars().enumerate() {
            self.pen.center(
                ch.encode_utf8(&mut [0; 4]),
                marker + 17. + index as f32 * 8.9,
                l.heading,
                13.,
                a,
                true,
            );
        }
        self.clock(i, p, right, l.heading, 13.);
        self.cover(p.track(), x, l.title, l.art, a);
        let title_x = x + l.art + 12.;
        let title_width = right - title_x;
        let center = l.title + l.art / 2.;
        let label = p
            .track()
            .map(|t| name(t, crate::i18n::current()))
            .unwrap_or_else(|| tr("音声を追加").into());
        self.pen.text(
            &label,
            title_x,
            center - 10.,
            17.,
            c.text,
            true,
            title_width,
        );
        let mut info = match p.track() {
            Some(t) if t.is_web() => self.browser_info(t),
            Some(t) if art::demo_index(&t.path).is_some() => tr("デモ音源").to_string(),
            Some(t) => t
                .path
                .extension()
                .unwrap_or_default()
                .to_string_lossy()
                .to_uppercase(),
            None => tr("ファイルをドロップ").into(),
        };
        let rate = p.state.rate.max(p.wave.rate);
        if rate != 0 && !p.is_web() {
            let layout = match p.state.channels {
                0 => String::new(),
                1 => "Mono".into(),
                2 => "Stereo".into(),
                n => format!("{n}ch"),
            };
            info.push_str(&format!("  /  {} kHz", rate as f64 / 1000.));
            if !layout.is_empty() {
                info.push_str("  /  ");
                info.push_str(&layout);
            }
        }
        self.pen
            .text(&info, title_x, center + 12., 12., c.dim, false, title_width);
        if p.is_web() {
            self.browser_controls(i, p, connection, [x, l.wave, l.content, l.wave_h]);
        } else {
            self.wave(i, p, x, l.wave, l.content, l.wave_h);
        }
        let center_x = left + width / 2.;
        let controls_x = center_x - l.controls / 2.;
        self.transport(i, p, center_x, &l);
        self.mix(i, p, controls_x, &l);
        if p.eq_open && !p.is_web() {
            self.eq(i, p, controls_x, l.eq, l.controls, l.eq_h);
        }
        if l.rows > 0 {
            self.queue(i, p, left, width, &l);
        }
    }

    fn channel_label(&mut self, i: usize, p: &Pane, side: Channel, x: f32, y: f32, wave: bool) {
        let c = self.theme();
        let cut = !p.is_web() && p.params.cut == Some(side);
        let hot = self.hit(Cut(i, side), x - 9., y - 10., 18., 20.);
        let bg = if wave { c.wave } else { c.card };
        let color = if p.is_web() {
            blend(bg, c.dim, 0.5)
        } else if cut {
            c.hot
        } else if hot {
            self.colors[i]
        } else if wave {
            c.soft
        } else {
            c.dim
        };
        if cut || hot && !p.is_web() {
            self.pen.round(
                x - 8.,
                y - 9.,
                16.,
                18.,
                4.,
                blend(bg, color, if hot { 0.24 } else { 0.14 }),
            );
        }
        let label = if side == Channel::Left { "L" } else { "R" };
        self.pen
            .center(label, x, y, if wave { 11. } else { 12. }, color, cut || hot);
        if cut {
            self.pen
                .line(&[(x - 5., y + 5.), (x + 5., y - 5.)], 1.4, color);
        }
    }
    fn wave(&mut self, i: usize, p: &Pane, x: f32, y: f32, w: f32, h: f32) {
        let c = self.theme();
        let a = self.colors[i];
        self.pen.round(x, y, w, h, 9., c.wave);
        let left = x + 19.;
        let length = w - 25.;
        let duration = p.duration();
        let hot = duration > 0. && self.hit(Seek(i), left, y, length, h);
        let ticks = ((w / if duration >= 3600. { 86. } else { 68. }).floor() as usize).max(3);
        for t in 0..=ticks {
            let u = t as f32 / ticks as f32;
            let tx = left + u * length;
            self.pen.rect(tx, y + 5., 1., h - 24., c.grid);
            if duration > 0. {
                let label = time(duration * t as f64 / ticks as f64);
                let tw = label.len() as f32 * 6.;
                let start = if t == 0 {
                    x + 6.
                } else if t == ticks {
                    tx - tw
                } else {
                    tx - tw / 2.
                };
                self.mono(
                    &label,
                    start,
                    y + h - 9.,
                    10.,
                    blend(c.dim, c.rail, 0.15),
                    false,
                );
            }
        }
        let fraction = p.fraction();
        let position = left + fraction * length;
        let samples = &p.wave.samples;
        let muted = blend(c.wave, a, 0.58);
        let scale = self.pen.s;
        let columns = (length * scale).round().max(1.) as usize;
        let (lo, hi) = p.track().map_or((0., duration), |t| t.bounds(duration));
        let clipped = duration > 0. && (lo > 0. || hi < duration);
        let clip_x = |t: f64| left + length * (t / duration).clamp(0., 1.) as f32;
        let (lo, hi) = if clipped {
            (clip_x(lo), clip_x(hi))
        } else {
            (left, left + length)
        };
        for (k, side) in [Channel::Left, Channel::Right].into_iter().enumerate() {
            let center = y + (h - 20.) * (0.25 + 0.5 * k as f32) + 2.;
            self.pen.rect(left, center, length, 1., c.rail);
            self.channel_label(i, p, side, x + 9.5, center, true);
            let cut = p.params.cut == Some(side);
            if samples.is_empty() {
                continue;
            }
            // Preserve transients even when many samples share a physical column.
            for j in 0..columns {
                let from = j * samples.len() / columns;
                let to = ((j + 1) * samples.len()).div_ceil(columns);
                let peak = samples[from..to].iter().fold(0_f32, |m, v| m.max(v[k]));
                let amp = peak.min(1.) * (h - 20.) * 0.23;
                let tx = left + j as f32 / scale;
                let mut ink = if tx < position { a } else { muted };
                if cut {
                    ink = blend(c.wave, ink, 0.25);
                }
                if clipped && (tx < lo || tx > hi) {
                    ink = blend(c.wave, ink, 0.36);
                }
                self.pen.rect(tx, center - amp, 1. / scale, 2. * amp, ink);
            }
        }
        if clipped {
            for marker in [lo, hi] {
                self.pen.rect(marker - 1., y + 3., 2., h - 21., a);
            }
        }
        if duration > 0. {
            self.pen.rect(position, y, 1., h - 18., a);
            self.pen.poly(
                &[(position - 5., y), (position + 5., y), (position, y + 5.)],
                a,
            );
        }
        if p.current().is_none() {
            let msg = tr("ファイルを追加");
            let hot = self.hit(Add(i), x, y, w, h);
            self.pen.center(
                msg,
                x + w / 2.,
                y + h / 2. - 8.,
                13.,
                if hot { a } else { c.dim },
                false,
            );
        } else if let Some(err) = &p.state.error {
            self.pen
                .round(x + 12., y + h / 2. - 17., w - 24., 34., 6., c.card);
            self.pen
                .text(err, x + 22., y + h / 2., 12., c.hot, false, w - 44.);
        } else {
            let note = if p.analyzing {
                tr("波形を解析中")
            } else if samples.is_empty() {
                tr("波形なし")
            } else {
                ""
            };
            if !note.is_empty() {
                let tw = self.pen.width(note, 11., false) + 12.;
                self.pen.round(x + w - tw - 6., y + 6., tw, 20., 5., c.card);
                self.pen
                    .text(note, x + w - tw, y + 16., 11., c.soft, false, tw);
            }
            if hot && duration > 0. {
                let t = ((self.pointer.0 - left) / length).clamp(0., 1.);
                let label = time(duration * t as f64);
                let tw = label.len() as f32 * 7.2 + 14.;
                let center = self.pointer.0.clamp(x + tw / 2., x + w - tw / 2.);
                self.pen
                    .round(center - tw / 2., y + 5., tw, 21., 5., c.card);
                self.pen.center(&label, center, y + 15., 12., c.text, false);
            }
        }
    }
    fn transport(&mut self, i: usize, p: &Pane, x: f32, l: &Layout) {
        let c = self.theme();
        let accent = self.colors[i];
        let step = l.transport_step();
        let y = l.control;
        for (index, (action, icon)) in [
            (Shuffle(i), Icon::Shuffle),
            (Step(i, -1), Icon::Previous),
            (Skip(i, -10), Icon::Back),
            (Skip(i, 10), Icon::Forward),
            (Step(i, 1), Icon::Next),
            (Repeat(i), Icon::LoopForward),
        ]
        .into_iter()
        .enumerate()
        {
            let k = index as f32 - if index < 3 { 3. } else { 2. };
            let at = x + step * k;
            let edge = step.min(40.);
            let missing = (p.track().is_none() && !matches!(action, Repeat(_)))
                || (p.is_web() && p.duration() <= 0. && matches!(action, Skip(..)));
            let hot = !missing && self.hit(action, at - edge / 2., y - edge / 2., edge, edge);
            let repeat = action == Repeat(i) && p.repeat != 0;
            let disabled = blend(c.card, c.soft, 0.4);
            let ink = if missing {
                disabled
            } else if hot || repeat {
                accent
            } else {
                c.soft
            };
            if hot && !missing {
                self.pen
                    .round(at - edge / 2., y - edge / 2., edge, edge, 7., c.hover);
            }
            icon.draw(
                self.pen,
                at,
                y,
                if matches!(action, Skip(..)) { 26. } else { 22. },
                ink,
            );
            if action == Repeat(i) {
                // Off means one pass. Only the forward path lights on hover.
                Icon::LoopBack.draw(self.pen, at, y, 22., if repeat { ink } else { disabled });
                if p.repeat == 1 {
                    self.pen.center("1", at, y, 10., ink, true);
                }
            }
        }
        self.play(i, p, x, y, l.play_d);
    }
    fn mix(&mut self, i: usize, p: &Pane, x: f32, l: &Layout) {
        let c = self.theme();
        let a = self.colors[i];
        let y = l.mix;
        let rail = l.mixer_rail();
        let right = x + l.controls;
        let pan = right - PAN_LABEL - rail;
        let muted = p.muted || p.params.gain == 0.;
        let hot = self.hit(Mute(i), x - 2., y - 13., 24., 26.);
        let speaker = if muted { Icon::Muted } else { Icon::Speaker };
        speaker.draw(self.pen, x + 10., y, 19., if hot { a } else { c.dim });
        self.slider(
            Volume(i),
            x + 25.,
            y,
            rail,
            p.params.gain,
            if p.muted { c.dim } else { a },
        );
        self.mono(
            &format!("{:.0}", p.params.gain * 100.),
            x + 31. + rail,
            y,
            13.,
            c.soft,
            false,
        );
        self.channel_label(i, p, Channel::Left, pan - 10., y, false);
        self.slider(Pan(i), pan, y, rail, (p.params.pan + 1.) * 0.5, a);
        self.channel_label(i, p, Channel::Right, pan + rail + 10., y, false);

        let mut mx = x;
        let my = l.buttons;
        let bw = (l.controls - 12.) / 3.;
        for (action, icon, label, on) in [
            (Swap(i), Icon::Swap, tr("左右反転"), p.params.swap),
            (Mono(i), Icon::Mono, tr("モノラル"), p.params.mono),
            (EqOpen(i), Icon::Eq(p.eq_open), "EQ", p.eq_on),
        ] {
            if matches!(action, EqOpen(_)) && p.is_web() {
                let dim = blend(c.card, c.dim, 0.55);
                self.pen
                    .round(mx, my - 16.5, bw, 33., 8., blend(c.card, c.button, 0.55));
                Icon::Eq(false).draw(self.pen, mx + bw * 0.5 - 11., my, 16., dim);
                self.pen
                    .center("EQ", mx + bw * 0.5 + 10., my, 12., dim, false);
            } else {
                self.button(action, mx, my, bw, 33., label, Some(icon), a, on);
            }
            mx += bw + 6.;
        }
    }

    fn eq(&mut self, i: usize, p: &Pane, x: f32, y: f32, w: f32, h: f32) {
        let c = self.theme();
        let a = self.colors[i];
        self.pen.round(x, y, w, h, 11., c.line);
        self.pen.round(x + 1., y + 1., w - 2., h - 2., 10., c.wave);
        let caption = crate::PRESETS
            .iter()
            .find(|(_, g)| *g == p.eq)
            .map(|(t, _)| tr(t))
            .or_else(|| {
                self.eq_presets
                    .iter()
                    .find(|(_, g)| *g == p.eq)
                    .map(|(s, _)| s.as_str())
            })
            .unwrap_or_else(|| tr("カスタム"));
        let inset = (w * 0.026).clamp(8., 13.);
        let growth = ((h - 140.) / 95.).clamp(0., 1.);
        let button_y = y + 19. + 7. * growth;
        let button_h = 26. + 4. * growth;
        let power = if p.eq_on { "EQ ON" } else { "EQ OFF" };
        self.button(
            EqToggle(i),
            x + inset,
            button_y,
            70.,
            button_h,
            power,
            None,
            a,
            p.eq_on,
        );
        self.button(
            EqPreset(i),
            x + inset + 76.,
            button_y,
            w - 2. * inset - 76.,
            button_h,
            caption,
            None,
            a,
            false,
        );
        let step = (w - 2. * inset + 8.) / 10.;
        let start = y + 57. + 15. * growth;
        let end = y + h - 54. - 16. * growth;
        let text_gap = 13. + 4. * growth;
        let center = (start + end) / 2.;
        self.pen.rect(x + inset, center, w - 2. * inset, 1., c.rail);
        for (k, freq) in [
            "31", "62", "125", "250", "500", "1k", "2k", "4k", "8k", "16k",
        ]
        .into_iter()
        .enumerate()
        {
            let gain = p.eq[k];
            let tx = x + inset - 4. + (k as f32 + 0.5) * step;
            let ty = center - gain / 12. * (end - start);
            let db = if gain > 0. {
                format!("+{gain}")
            } else {
                gain.to_string()
            };
            let hot = self.hit(
                EqBand(i, k),
                tx - step / 2.,
                start - 6.,
                step,
                end - start + 12.,
            );
            if hot {
                self.pen.round(
                    tx - step / 2. + 2.,
                    start - text_gap - 9.,
                    step - 4.,
                    end - start + 2. * (text_gap + 9.),
                    6.,
                    blend(c.wave, a, 0.11),
                );
            }
            self.pen.center(&db, tx, start - text_gap, 11., a, false);
            self.pen.round(tx - 2., start, 4., end - start, 2., c.rail);
            self.pen
                .rect(tx - 2., ty.min(center), 4., (ty - center).abs(), a);
            self.pen
                .round(tx - 8., ty - 5., 16., 10., 3., if hot { c.text } else { a });
            if hot {
                self.pen.rect(tx - 5., ty, 10., 1., c.play);
            }
            self.pen.center(freq, tx, end + text_gap, 11., c.dim, false);
        }
        let foot = y + h - 16. - 5. * growth;
        let rx = x + w - inset - 78.;
        self.pen.rect(
            x + inset,
            foot - 16. - 4. * growth,
            w - inset * 2.,
            1.,
            c.line,
        );
        let hot = self.hit(
            EqRemember(i),
            x + inset,
            foot - 14.,
            rx - x - inset - 58.,
            28.,
        );
        self.pen.round(
            x + inset,
            foot - 7.,
            14.,
            14.,
            3.,
            if hot || p.remember { a } else { c.rail },
        );
        if p.remember {
            Icon::Check.draw(self.pen, x + inset + 7., foot, 14., c.play);
        } else {
            self.pen.rect(x + inset + 2., foot - 5., 10., 10., c.wave);
        }
        self.pen.text(
            tr("この音声のEQを記憶"),
            x + inset + 22.,
            foot,
            12.,
            if hot { a } else { c.soft },
            false,
            rx - x - inset - 80.,
        );
        self.pen.center("±6 dB", rx - 31., foot, 12., c.dim, false);
        let hot = self.hit(EqReset(i), rx, foot - 14., 78., 28.);
        if hot {
            self.pen.round(rx, foot - 14., 78., 28., 7., c.hover);
        }
        let ink = if hot { a } else { c.soft };
        Icon::Reset.draw(self.pen, rx + 11., foot, 16., ink);
        self.pen
            .text(tr("リセット"), rx + 23., foot, 12., ink, false, 54.);
    }

    fn add_control(&mut self, i: usize, [add, menu]: [Hit; 2]) {
        let c = self.theme();
        let a = self.colors[i];
        let dropping = self.drop_pane == Some(i);
        let hot = self.register(add);
        let open = self.register(menu);
        let Hit { x, y, h, .. } = add;
        let w = add.w + menu.w;
        let mid = y + h / 2.;
        let edge = if dropping || hot || open {
            a
        } else {
            c.button_edge
        };
        let hover = blend(c.button, a, 0.14);
        self.pen.round(x, y, w, h, 8., edge);
        self.pen.round(
            x + 1.,
            y + 1.,
            w - 2.,
            h - 2.,
            7.,
            if dropping || hot { hover } else { c.button },
        );
        let (icon, label) = if dropping {
            (Icon::Drop, tr("ここにドロップ"))
        } else {
            // Only the hovered half changes fill. The divider matches the
            // exact boundary between the file picker and the popup menu.
            if hot || open {
                let bg = if open { hover } else { c.button };
                self.pen.round(menu.x, y + 1., menu.w - 1., h - 2., 7., bg);
                self.pen.rect(menu.x, y + 1., 8., h - 2., bg);
            }
            self.pen.rect(menu.x, y + 1., 1., h - 2., edge);
            Icon::Up.draw(
                self.pen,
                menu.x + menu.w * 0.5,
                mid,
                16.,
                if open { a } else { c.soft },
            );
            (Icon::Add, tr("音声・動画・URL を追加"))
        };
        let width = if dropping { w } else { add.w };
        let start = x + (width - self.pen.width(label, 13., false) - 26.) * 0.5;
        icon.draw(self.pen, start + 9., mid, 19., a);
        self.pen.text(
            label,
            start + 26.,
            mid,
            13.,
            if dropping || hot { a } else { c.soft },
            false,
            width - 26.,
        );
    }
    fn row(&mut self, i: usize, p: &Pane, k: usize, [x, y, w]: [f32; 3]) {
        let c = self.theme();
        let a = self.colors[i];
        let t = &p.queue[k];
        let current = k == p.index;
        let selected = p.selected.contains(&k);
        let hot = self.hit(Choose(i, k), x, y, w, ROW);
        let center = y + ROW / 2.;
        let bg = if selected {
            blend(c.queue, a, 0.19)
        } else if current {
            blend(c.queue, a, 0.12)
        } else if hot {
            c.hover
        } else {
            c.queue
        };
        let ink = if current { a } else { c.text };
        if selected || current || hot {
            self.pen
                .round(x, y, w, ROW, 8., if current || selected { a } else { bg });
            let left = if current {
                3.
            } else if selected {
                1.
            } else {
                0.
            };
            let inset = if selected { 1. } else { 0. };
            self.pen.round(
                x + left,
                y + inset,
                w - left - inset,
                ROW - inset * 2.,
                7.,
                bg,
            );
        }
        if current && p.running() {
            Icon::Speaker.draw(self.pen, x + 19., center, 19., a);
        } else {
            let index = format!("{:02}", k + 1);
            self.pen.center(
                &index,
                x + 19.,
                center,
                if index.len() > 3 { 10. } else { 12. },
                ink,
                false,
            );
        }
        let row = RowLayout::new(x, w);
        self.cover(Some(t), row.cover, center - row.size / 2., row.size, a);
        let RowLayout {
            title,
            edit,
            remove,
            ..
        } = row;
        let hover_edit = self.hit(Edit(i, k), edit - 14., center - 15., 28., 30.);
        let active =
            t.start > 0. || t.end != 0. || t.fade_in != 0. || t.fade_out != 0. || t.volume() != 100;
        let pencil = if hover_edit || active || hot {
            a
        } else {
            blend(bg, c.dim, 0.65)
        };
        Icon::Edit.draw(self.pen, edit, center, 15., pencil);
        let hover_remove = self.hit(Remove(i, k), remove - 15., center - 15., 30., 30.);
        Icon::Close.draw(
            self.pen,
            remove,
            center,
            19.,
            if hover_remove { c.hot } else { c.soft },
        );
        let tx = if let Some(error) = p.row_error(k) {
            let status = tr(error);
            let width = self.pen.width(status, 11., false);
            let start = row.time_right - width;
            self.pen
                .text(status, start, center, 11., c.hot, false, width + 1.);
            start
        } else {
            let secs = p.row_duration(k);
            let stamp = if secs > 0. {
                time(secs)
            } else {
                "--:--".into()
            };
            let size = 12.;
            let start = row.time_right - stamp.len() as f32 * size * 0.6;
            self.mono(&stamp, start, center, size, c.dim, false);
            start
        };
        if active {
            let end = if t.end > 0. {
                time(t.end)
            } else if t.end < 0. {
                format!("{} − {}", tr("末尾"), time(-t.end))
            } else {
                tr("最後").into()
            };
            let clip = format!("{} 〜 {}", time(t.start), end);
            self.pen
                .text(&clip, title, center + 9., 11., a, false, tx - title - 9.);
        }
        self.pen.text(
            &name(t, crate::i18n::current()),
            title,
            center - if active { 8. } else { 0. },
            13.,
            ink,
            false,
            tx - title - 9.,
        );
    }

    fn mini(&mut self, app: &Player, w: f32, h: f32) {
        let c = self.theme();
        let n = app.count;
        let height = h / n as f32;
        let tools = if n == 3 { 26. } else { 46. };
        self.hit(Drag, 0., 0., w, h);
        let mut edge = w - tools;
        for (label, action, icon) in [
            (self.alarm_label, Alarm, Icon::Alarm),
            (self.sleep_label, Sleep, Icon::Moon),
        ] {
            if !label.is_empty() {
                edge -= 22.;
                let hot = self.hit(action, edge, 0., 22., h);
                let a = self.accent;
                self.pen.rect(
                    edge,
                    0.,
                    22.,
                    h,
                    blend(c.bg, a, if hot { 0.24 } else { 0.12 }),
                );
                icon.draw(self.pen, edge + 11., h / 2., 15., a);
            }
        }
        for (i, p) in app.panes[..n].iter().enumerate() {
            let a = self.colors[i];
            let top = height * i as f32;
            let y = top + height / 2. - 0.5;
            let over = self.drop_pane == Some(i);
            if over {
                self.pen.rect(0., top, edge, height, blend(c.bg, a, 0.22));
            }
            self.pen.rect(
                0.,
                top + height - 1.,
                edge,
                1.,
                if over { a } else { c.line },
            );
            self.pen.dot(9.5, y, 2.5, a);
            self.pen.center(&(i + 1).to_string(), 18., y, 11., a, true);
            for (x, dir, icon) in [(36., -1, Icon::Previous), (81., 1, Icon::Next)] {
                let hot =
                    p.track().is_some() && self.hit(Step(i, dir), x - 11., y - 11.5, 22., 23.);
                if hot {
                    self.pen.round(x - 11., y - 11.5, 22., 23., 5., c.hover);
                }
                icon.draw(
                    self.pen,
                    x,
                    y,
                    15.,
                    if hot {
                        a
                    } else if p.track().is_some() {
                        c.soft
                    } else {
                        c.rail
                    },
                );
            }
            self.play(i, p, 58.5, y, 21.);
            let hot = self.hit(MiniVolume(i), 95., y - 12., 48., 24.);
            let open = self.mini_volume == Some(i);
            let ink = if hot || open { a } else { c.soft };
            if hot || open {
                self.pen.round(95., y - 12., 48., 24., 5., c.hover);
            }
            let speaker = if p.muted || p.params.gain == 0. {
                Icon::Muted
            } else {
                Icon::Speaker
            };
            speaker.draw(self.pen, 108., y, 15., ink);
            let num = format!("{:.0}", p.params.gain * 100.);
            self.mono(&num, 138. - num.len() as f32 * 7.2, y, 12., ink, false);
            let right = edge - 6.;
            if open {
                let width = (right - 145.).min(165.);
                self.pen.round(145., y - 12., width, 24., 6., c.rail);
                self.pen.round(146., y - 11., width - 2., 22., 5., c.card);
                self.slider(Volume(i), 155., y, width - 20., p.params.gain, a);
                if right - 152. - width > p.time().len() as f32 * 6.6 {
                    self.clock(i, p, right, y - 2., 11.);
                }
            } else {
                let time_left = self.clock(i, p, right, y - 2., 11.);
                let mut title = p
                    .track()
                    .map(|t| name(t, crate::i18n::current()))
                    .unwrap_or_else(|| tr("未選択").into());
                if p.is_web() && p.remote.mode == "blocked" {
                    title.insert_str(0, tr("ブラウザーで再生を許可 ・ "));
                }
                self.pen
                    .text(&title, 149., y - 2., 12., c.text, false, time_left - 154.);
                let hot = p.duration() > 0.
                    && self.hit(Seek(i), 149., top + height - 9., right - 149., 9.);
                let h = if hot { 5. } else { 3. };
                let sy = top + height - h - 3.;
                self.pen.rect(149., sy, right - 149., h, c.rail);
                self.pen.rect(149., sy, (right - 149.) * p.fraction(), h, a);
            }
        }
        let edge = w - tools;
        self.pen.rect(
            edge,
            0.,
            tools,
            h,
            if self.light { 0xf1effb } else { 0x1e1f28 },
        );
        self.pen.rect(edge, 0., 1., h, c.line);
        let group = if app.any_playing() {
            Icon::Pause
        } else {
            Icon::Group
        };
        for (action, icon) in [(All, group), (Mini, Icon::Expand), (Close, Icon::Close)] {
            let (x, y, width) = match (n, action) {
                (1, All) => continue,
                (2, All) => (edge, height, tools),
                (3, All) => (edge, 0., tools),
                (3, Mini) => (edge, height, tools),
                (3, Close) => (edge, height * 2., tools),
                (_, Mini) => (edge, 0., tools / 2.),
                _ => (edge + tools / 2., 0., tools / 2.),
            };
            let hot = self.hit(action, x, y, width, height);
            if hot {
                self.pen.round(
                    x,
                    y,
                    width,
                    height,
                    3.,
                    if action == Close { 0xc74351 } else { c.hover },
                );
            }
            let ink = if hot && action == Close {
                0xffffff
            } else if hot || action == All {
                self.accent
            } else {
                c.soft
            };
            icon.draw(self.pen, x + width / 2., y + height / 2., 15., ink);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drag_tracks_each_pane_during_one_pass() {
        let positions = [205., 615., 1035., 615., 205.];
        let targets = positions.map(|x| pane_for((x, 520.), 1236., 3, false));
        assert_eq!(targets, [0, 1, 2, 1, 0]);
        for n in 1..=3 {
            for width in [1090., 1236., 1560.] {
                let stride = pane_width(width, n) + GUTTER;
                for i in 0..n {
                    let left = margin(width) + i as f32 * stride;
                    for x in [left, left + stride - GUTTER] {
                        assert_eq!(pane_for((x, 504.), width, n, false), i);
                    }
                }
            }
        }
    }

    #[test]
    fn mini_drop_targets_follow_rows_not_columns() {
        let ys = [0., 29.9, 30., 59.9, 60., 89.9];
        for x in [5., 260., 378.] {
            assert_eq!(
                ys.map(|y| pane_for((x, y), 380., 3, true)),
                [0, 0, 1, 1, 2, 2]
            );
        }
        assert_eq!(pane_for((35., 90.), 520., 2, true), 1);
    }

    #[test]
    fn equalizer_drag_is_vertical_with_six_db_at_top() {
        let hit = Hit {
            action: EqBand(1, 0),
            x: 100.,
            y: 300.,
            w: 30.,
            h: 112.,
        };
        for (y, expected) in [(306., 1.), (356., 0.5), (406., 0.), (610., 0.)] {
            assert_eq!(hit.value((103., y)), expected);
        }
    }

    #[test]
    fn sliders_map_thumb_centers_back_to_the_same_values() {
        for (a, w) in [(Master, 90.), (Volume(0), 165.), (Pan(2), 68.)] {
            let hit = Hit {
                action: a,
                x: 25.,
                y: 10.,
                w,
                h: 24.,
            };
            let extra = if matches!(a, Pan(_)) { 0.7 } else { 0.65 };
            for value in [0., 0.2, 0.5, extra, 1.] {
                let x = hit.x + 6. + value * (w - 12.);
                assert!((hit.value((x, 20.)) - value).abs() < 1e-5);
            }
        }
    }

    #[test]
    fn pan_snaps_to_each_tick_at_minimum_and_maximum_width() {
        for width in [pane_width(1090., 3), 1400.] {
            let layout = Layout::new(width, 790., false);
            let hit = Hit {
                action: Pan(0),
                x: layout.controls - PAN_LABEL - layout.mixer_rail(),
                y: layout.mix - 12.,
                w: layout.mixer_rail(),
                h: 24.,
            };
            let step = (hit.w - 12.) / 10.;
            for tick in 0..=10 {
                for delta in [-0.49, 0., 0.49] {
                    let x = hit.x + 6. + (tick as f32 + delta) * step;
                    assert_eq!(hit.value((x, layout.mix)), tick as f32 / 10.);
                }
            }
        }
    }

    #[test]
    fn compact_layouts_keep_a_full_row_with_and_without_eq() {
        for (n, w) in [(1, 680.), (2, 790.), (3, 1090.), (2, 1130.), (3, 1600.)] {
            for height in 600..=980 {
                let h = height as f32;
                let width = pane_width(w, n);
                let l = Layout::new(width, h, false);
                assert!(l.rows > 0);
                assert!(l.row_top(l.rows) + l.drop <= l.bottom);
                assert_eq!(l.rows, rows_for(w, h, n, false));
                let eq = Layout::new(width, h, true);
                assert!(eq.eq_h >= 140.);
                assert!(eq.eq + eq.eq_h <= eq.queue);
                assert!(eq.rows >= 1, "no queue at {w} × {h}");
                assert_eq!(eq.rows, rows_for(w, h, n, true));
                assert!(eq.row_top(eq.rows) + eq.drop <= eq.bottom);
            }
        }
    }

    #[test]
    fn split_add_stays_clickable_below_the_queue_at_all_scales() {
        for pane in [335., 368., 369., 450., 490., 599., 600., 680.] {
            let pad = (pane * 0.03_f32).round() + 1.;
            for px in 750..=1125 {
                for eq in [false, true] {
                    let height = px as f32 / 1.25;
                    let l = Layout::new(pane, height, eq);
                    let [add, menu] = l.add_buttons(2, pad, pane - pad);
                    let other = Layout::new(pane, height, !eq);
                    assert_eq!(menu.y, other.add_buttons(2, pad, pane - pad)[1].y);
                    assert_ne!(l.rows, 0, "{pane} × {height}, eq={eq}");
                    assert!(l.row_top(l.rows) + 2. <= add.y);
                    assert_eq!((add.action, menu.action), (Add(2), AddMenu(2)));
                    assert!(add.w >= 255. && menu.w >= 38. && add.h >= 28.);
                    assert!(menu.y + menu.h <= l.bottom - 6.);
                    assert!(add.contains((menu.x - 0.1, menu.y)));
                    assert!(!add.contains((menu.x, menu.y)));
                    assert!(menu.contains((menu.x, menu.y)));
                }
            }
        }
    }

    #[test]
    fn starter_tracks_leave_space_for_a_hint_before_the_add_button() {
        for (count, w, h) in [(3, 1090., 600.), (3, 1130., 790.), (2, 1130., 790.)] {
            let l = Layout::new(pane_width(w, count), h, false);
            assert_eq!(l.rows, 4);
            let space = l.bottom - l.drop - l.row_top(4);
            assert!((10.0..ROW).contains(&space));
        }
    }

    #[test]
    fn a_taller_window_never_loses_a_row_at_fractional_dpi() {
        for open in [false, true] {
            let mut minimum = if open { 1 } else { 4 };
            for px in 1050..=2100 {
                let h = px as f32 / 1.75;
                let l = Layout::new(335., h, open);
                assert!(l.rows >= minimum, "lost a row at {h} with EQ {open}");
                minimum = l.rows;
            }
        }
    }

    #[test]
    fn resizing_never_reflows_the_player_or_takes_width_from_the_title() {
        for h in [600., 640.4, 700., 790., 816., 845., 1080.] {
            for open in [false, true] {
                let rows = |l: &Layout| {
                    [
                        l.heading, l.title, l.art, l.wave, l.wave_h, l.control, l.mix, l.buttons,
                        l.eq, l.eq_h, l.queue, l.list,
                    ]
                };
                let min = Layout::new(335., h, open);
                let mut prev = min.content;
                for width in 335..=1600 {
                    let l = Layout::new(width as f32, h, open);
                    assert_eq!(rows(&l), rows(&min));
                    assert!(l.content >= prev);
                    prev = l.content;
                    assert!(l.heading + 10. < l.title);
                    assert!(l.title + l.art < l.wave);
                    assert!(l.content - l.art - 12. >= 250.);
                    assert!(l.wave_h >= if open { 54. } else { 72. });
                    assert!(l.control - l.play_d / 2. >= l.wave + l.wave_h);
                    assert!(l.control + l.play_d / 2. < l.mix - 16.5);
                    assert!(l.mix + 33. < l.buttons);
                    assert!(l.buttons + 16.5 < l.eq);
                }
            }
        }
    }

    #[test]
    fn controls_fit_small_panes_and_stop_growing_on_wide_monitors() {
        let narrow = Layout::new(pane_width(1090., 3), 790., true);
        let wide = Layout::new(1400., 790., true);
        assert!(narrow.mixer_rail() > 100.);
        assert_eq!(wide.controls, CONTROLS_MAX);
        assert_eq!(wide.transport_step(), TRANSPORT_MAX_STEP);
        assert!(wide.content > 2. * wide.controls);
        let mut prev = narrow;
        for width in 336..=1400 {
            let l = Layout::new(width as f32, 790., true);
            // Neither the neighboring skip buttons nor the pane boundary
            // can encroach on the 40 px hit boxes.
            assert!(l.transport_step() >= (40. + l.play_d) / 2.);
            assert!(l.transport_step() * 6. + 40. <= l.controls);
            assert!((0.0..=0.5).contains(&(l.transport_step() - prev.transport_step())));
            assert!((0.0..=0.5).contains(&(l.mixer_rail() - prev.mixer_rail())));
            prev = l;
        }
    }

    #[test]
    fn scroll_grab_preserves_offset_and_reaches_both_ends() {
        for (rows, max, offset) in [(1, 3, 1), (8, 1, 1), (4, 5000, 4721)] {
            let span = rows as f32 * ROW;
            let thumb = thumb_height(span, max, rows);
            let h = Hit {
                x: 30.,
                y: 100.,
                w: 10.,
                h: span,
                action: Scroll(1, max, offset, rows),
            };
            let top = h.y + (span - thumb) * offset as f32 / max as f32;
            for y in [top + 1., top + thumb / 2., top + thumb - 1.] {
                let drag = h.grabbed((33., y));
                let first = (drag.value((33., y)) * max as f32).round() as usize;
                assert_eq!(first, offset);
                assert_eq!(drag.value((33., h.y)), 0.);
                assert_eq!(drag.value((33., h.y + span)), 1.);
            }
        }
    }

    #[test]
    fn demo_localization_keeps_custom_names() {
        let mut player = crate::player::Player::with_mixer(Err("no device".into()));
        crate::store::demos(&mut player);
        let mut t = player.panes[0].queue[0].clone();
        assert!(t.alias.is_empty());
        assert_eq!(name(&t, 1), "夜の雨音");
        assert_eq!(name(&t, 2), "Night rain");
        t.alias = "夜の雨音".into();
        assert_eq!(name(&t, 2), "夜の雨音");
    }

    #[test]
    fn narrow_rows_keep_covers_separate_from_title_number_and_tools() {
        for (n, w) in [(1, 680.), (2, 790.), (3, 1090.), (2, 1130.), (3, 1350.)] {
            let pane = pane_width(w, n);
            let row_width = pane - 2. * ((pane * 0.03).round() + 1.);
            let r = RowLayout::new(0., row_width);
            assert!(r.cover >= 32.);
            assert_eq!(r.size, 32.);
            assert!(r.title >= r.cover + r.size + 6.);
            assert!(r.time_right - 84. - r.title > 80.);
            assert!(r.time_right <= r.edit - 14.);
            assert!(r.edit + 14. <= r.remove - 15.);
            assert!(r.remove + 15. <= row_width);
        }
    }
}
