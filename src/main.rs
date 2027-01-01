#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

use crate::i18n::t as tr;
include!(concat!(env!("OUT_DIR"), "/formats.rs"));
mod art;
mod companion;
mod decode;
mod dialogs;
mod i18n;
mod import;
mod loading;
mod resources;
mod shell;
mod store;
mod timers;
mod tips;
mod updates;
use dialogs::{Page, Panel};
use store::Store;
use timers::Timers;
#[cfg(windows)]
mod clipboard;
mod mixer;
mod paint;
mod player;
#[cfg(windows)]
mod tray;
mod view;
mod wall;
#[cfg(windows)]
mod windows_drop;
use paint::{Fonts, Pen};
use player::Player;
use std::{
    num::NonZeroU32,
    path::PathBuf,
    rc::Rc,
    time::{Duration, Instant},
};
use view::{Action, Action::*, Hit, View};
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalSize, PhysicalPosition},
    event::{ElementState, Ime, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, ModifiersState, PhysicalKey},
    window::{CursorIcon, Icon, Window, WindowId, WindowLevel},
};

#[cfg(windows)]
fn pick(window: &Window) -> Vec<PathBuf> {
    rfd::FileDialog::new()
        .set_parent(window)
        .add_filter(
            tr("音源・動画"),
            &[
                "wav", "wave", "flac", "mp3", "ogg", "oga", "m4a", "aac", "aiff", "aif", "mp4",
                "mkv", "caf", "webm", "mov", "m4v", "mka", "mp2", "url",
            ],
        )
        .add_filter(tr("動画リスト"), &["csv", "htm", "html"])
        .add_filter(tr("すべてのファイル"), &["*"])
        .pick_files()
        .unwrap_or_default()
}

#[cfg(not(windows))]
fn pick(_: &Window) -> Vec<PathBuf> {
    use std::os::unix::ffi::OsStrExt;
    let script = r#"import tkinter as tk, tkinter.filedialog as fd,os,sys
root=tk.Tk()
root.withdraw()
for path in fd.askopenfilenames(title='Mimi'):
 sys.stdout.buffer.write(os.fsencode(path)+bytes([0]))"#;
    std::process::Command::new("python3")
        .args(["-c", script])
        .output()
        .ok()
        .into_iter()
        .flat_map(|output| {
            output
                .stdout
                .split(|&v| v == 0)
                .filter(|b| !b.is_empty())
                .map(|b| PathBuf::from(std::ffi::OsStr::from_bytes(b)))
                .collect::<Vec<_>>()
        })
        .collect()
}

// Positions are physical pixels relative to the client area. Each batch carries
// one release position independent of any earlier hover or later mouse event.
enum DropEvent {
    #[cfg(windows)]
    Tray(tray::Command),
    Over((f32, f32)),
    Leave,
    Files((f32, f32), Vec<PathBuf>),
    #[cfg(windows)]
    Links((f32, f32), Result<Vec<player::Track>, &'static str>),
}

struct Display {
    #[cfg(windows)]
    _drop_target: Option<windows_drop::Registration>,
    window: Rc<Window>,
    surface: softbuffer::Surface<Rc<Window>, Rc<Window>>,
}
struct App<'f> {
    #[cfg(windows)]
    tray: Option<tray::Tray>,
    #[cfg(windows)]
    in_tray: bool,
    instance: Option<shell::Instance>,
    web_art: view::WebArt,
    hovered: Instant,
    hint_shown: bool,
    wall: wall::Wall,
    screen: Option<Display>,
    store: Store,
    updates: updates::Checker,
    timers: Timers,
    panel: Panel,
    art: art::Cache,
    imports: loading::Imports,
    last_save: Instant,
    scheduled: Option<Instant>,
    quit: bool,
    toast: Option<(String, Instant)>,
    mini_volume: Option<usize>,
    normal_position: Option<PhysicalPosition<i32>>,
    mini_position: Option<PhysicalPosition<i32>>,
    maximized: bool,
    last_click: Option<(Action, Instant)>,
    row_drag: Option<RowDrag>,
    last_scroll: Instant,
    queue_focus: bool,
    fonts: Fonts<'f>,
    player: Player,
    pointer: (f32, f32),
    size: (f32, f32),
    scale: f32,
    hits: Vec<Hit>,
    pressed: Option<Hit>,
    modifiers: ModifiersState,
    mini: bool,
    previous: LogicalSize<f64>,
    drop_pane: Option<usize>,
    #[cfg(windows)]
    proxy: winit::event_loop::EventLoopProxy<DropEvent>,
    next: Instant,
    diagnostic: Option<Instant>,
    auto_start: bool,
}

const PRESETS: [(&str, [f32; 10]); 6] = [
    ("フラット", [0.; 10]),
    (
        "囁きを明瞭に",
        [-1., -1., -1., -1.5, -1., 0., 1., 0.5, 0., 0.],
    ),
    (
        "サ行をやわらかく",
        [0., 0., 0., 0., 0., 0., 0., -1., -2.5, -0.5],
    ),
    (
        "耳かきを穏やかに",
        [0., 0., 0., 0., 0., 0., -0.5, -2., -1.5, -1.],
    ),
    (
        "低い振動を抑える",
        [-5., -4., -1., 0., 0., 0., 0., 0., 0., 0.],
    ),
    (
        "おやすみ",
        [-1., -0.5, 0., 0., 0., 0., -1., -1.5, -2., -2.5],
    ),
];
type RowTarget = (usize, usize, Option<(f32, f32, f32)>);
#[derive(Copy, Clone)]
struct RowDrag {
    src: usize,
    k: usize,
    origin: (f32, f32),
    number: bool,
    moved: bool,
    was_selected: bool,
}
fn min_size(count: usize) -> LogicalSize<f64> {
    LogicalSize::new([680., 790., 1090.][count - 1], 600.)
}
impl App<'_> {
    fn notify(&mut self, text: impl Into<String>) {
        self.toast = Some((text.into(), Instant::now() + Duration::from_secs(5)))
    }
    fn light(&self) -> bool {
        match self.store.data.prefs.theme {
            1 => true,
            2 => false,
            _ => self.window().theme() == Some(winit::window::Theme::Light),
        }
    }
    fn hit(&self) -> Option<Hit> {
        if self.panel.page.is_some() {
            return None;
        }
        self.hits
            .iter()
            .rev()
            .find(|h| h.contains(self.pointer))
            .copied()
    }
    fn at(&self) -> usize {
        view::pane_for(self.pointer, self.size.0, self.player.count, self.mini)
    }
    fn window(&self) -> &Window {
        &self.screen.as_ref().unwrap().window
    }
    fn cursor(&mut self, x: f32, y: f32) {
        self.pointer = (x / self.scale, y / self.scale);
        let icon = if self.panel.page.is_some() {
            match self.panel.hit(self.pointer) {
                Some(dialogs::Cmd::Hand(_)) => CursorIcon::Grab,
                Some(dialogs::Cmd::Field(_)) => CursorIcon::Text,
                Some(dialogs::Cmd::Hue | dialogs::Cmd::Shade) => CursorIcon::Crosshair,
                Some(dialogs::Cmd::Adjust(_) | dialogs::Cmd::Slide(..)) => CursorIcon::EwResize,
                Some(_) => CursorIcon::Pointer,
                None => CursorIcon::Default,
            }
        } else {
            match self.hit().map(|h| h.action) {
                Some(Volume(_) | Master | Pan(_) | Seek(_)) => CursorIcon::EwResize,
                Some(EqBand(..) | Scroll(..)) => CursorIcon::NsResize,
                Some(Drag) => CursorIcon::Grab,
                Some(_) => CursorIcon::Pointer,
                None => CursorIcon::Default,
            }
        };
        self.window().set_cursor(icon)
    }
    fn schedule(&mut self) {
        self.scheduled = Some(Instant::now() + Duration::from_millis(450))
    }
    fn request_quit(&mut self) {
        match self.store.save(&self.player) {
            Ok(()) => self.quit = true,
            Err(e) => {
                self.show(Page::Check(dialogs::Confirm::Quit));
                self.panel.error = e.to_string();
            }
        }
    }
    #[cfg(windows)]
    fn restore_window(&mut self) {
        if self.in_tray {
            self.in_tray = false;
            self.window().set_visible(true);
            if let Some(t) = self.tray.as_mut() {
                t.set_visible(false);
            }
        }
        self.window().set_minimized(false);
        self.window().focus_window();
        self.window().request_redraw();
    }
    #[cfg(windows)]
    fn sync_tray(&mut self) {
        if self.in_tray {
            if let Some(t) = &self.tray {
                t.update(&self.timers)
            }
            return;
        }
        if self.mini || !self.store.data.prefs.tray || self.window().is_minimized() != Some(true) {
            return;
        }
        if self.tray.is_none() {
            match tray::Tray::attach(self.window(), self.proxy.clone()) {
                Ok(t) => self.tray = Some(t),
                Err(e) => {
                    self.store.data.prefs.tray = false;
                    self.player.error = Some(e);
                    return;
                }
            }
        }
        if let Some(t) = &self.tray {
            t.update(&self.timers)
        }
        if self.tray.as_mut().is_some_and(|t| t.set_visible(true)) {
            self.in_tray = true;
            self.window().set_visible(false);
        } else {
            self.store.data.prefs.tray = false;
            self.player.error = Some(tr("通知領域にアイコンを表示できませんでした").into());
        }
    }
    fn drag_event(&mut self, event: DropEvent) {
        #[cfg(windows)]
        if let DropEvent::Tray(c) = event {
            match c {
                tray::Command::Restore => self.restore_window(),
                tray::Command::Toggle => {
                    self.player.toggle_all();
                    self.schedule()
                }
                tray::Command::CancelSleep => {
                    self.timers.cancel_sleep(&mut self.player);
                    if self.panel.page == Some(Page::Sleep) {
                        self.end_panel()
                    }
                }
                tray::Command::StopAlarm => {
                    self.timers.stop();
                    if self.panel.page == Some(Page::Ringing) {
                        self.end_panel()
                    }
                }
                tray::Command::Quit => {
                    self.request_quit();
                    if !self.quit {
                        self.restore_window()
                    }
                }
            }
            return;
        }
        if self.panel.page == Some(Page::Batch) {
            match event {
                DropEvent::Files(_, files) => self.load_batch(player::pages::local_rows(files)),
                #[cfg(windows)]
                DropEvent::Links(_, tracks) => self.load_batch(tracks),
                _ => (),
            }
            self.drop_pane = None;
            self.window().request_redraw();
            return;
        }
        if self.panel.page.is_some() {
            if let DropEvent::Files(_, files) = event {
                if self.panel.page == Some(Page::Alarm) {
                    if let Some(file) = files.into_iter().find(|f| supported(f) && f.is_file()) {
                        self.timers.stop_preview();
                        self.panel.wall_path = Some(file);
                        self.schedule();
                        self.window().request_redraw()
                    }
                } else if self.panel.page == Some(Page::Wallpaper)
                    || self.panel.page == Some(Page::Settings) && self.panel.tab == 2
                {
                    if let Some(file) = files.into_iter().find(|f| is_image(f) && f.is_file()) {
                        if self.panel.page == Some(Page::Wallpaper) {
                            self.panel.wall_path = Some(file)
                        } else {
                            self.set_background(file)
                        };
                        self.window().request_redraw()
                    }
                }
            }
            self.drop_pane = None;
            return;
        }
        let pane = |(x, y): (f32, f32)| {
            view::pane_for(
                (x / self.scale, y / self.scale),
                self.size.0,
                self.player.count,
                self.mini,
            )
        };
        match event {
            #[cfg(windows)]
            DropEvent::Tray(_) => unreachable!(),
            DropEvent::Over(point) => {
                self.pressed = None;
                self.row_drag = None;
                let i = pane(point);
                if self.drop_pane == Some(i) {
                    return;
                }
                self.drop_pane = Some(i)
            }
            DropEvent::Leave => self.drop_pane = None,
            #[cfg(windows)]
            DropEvent::Links(point, rows) => {
                let i = pane(point);
                self.drop_pane = None;
                self.add_rows(i, rows)
            }
            DropEvent::Files(point, mut files) => {
                let i = pane(point);
                self.drop_pane = None;
                if files.len() == 1 && is_image(&files[0]) && files[0].is_file() {
                    self.show(Page::Wallpaper);
                    self.panel.wall_path = files.pop();
                    self.window().request_redraw();
                    return;
                }
                self.add_paths(i, files);
            }
        }
        self.window().request_redraw();
    }
    fn move_visible(&self, pos: Option<PhysicalPosition<i32>>) {
        if let Some(p) = pos {
            if self.window().available_monitors().any(|m| {
                let o = m.position();
                let s = m.size();
                p.x >= o.x - 8
                    && p.y >= o.y - 8
                    && p.x + 70 < o.x + s.width as i32
                    && p.y + 26 < o.y + s.height as i32
            }) {
                self.window().set_outer_position(p)
            }
        }
    }
    fn resize_mini(&mut self) {
        self.mini_volume = None;
        self.pressed = None;
        self.row_drag = None;
        if !self.mini {
            self.maximized = self.window().is_maximized();
            self.normal_position = self.window().outer_position().ok();
            if !self.maximized {
                self.previous = self
                    .window()
                    .inner_size()
                    .to_logical(self.window().scale_factor())
            }
            self.mini = true;
            let w = self.window();
            w.set_maximized(false);
            w.set_min_inner_size(None::<LogicalSize<f64>>);
            w.set_decorations(false);
            w.set_resizable(false);
            let s = LogicalSize::new(
                self.store.data.prefs.mini_width as f64,
                30. * self.player.count as f64,
            );
            w.set_min_inner_size(Some(s));
            w.set_max_inner_size(Some(s));
            let _ = w.request_inner_size(s);
            w.set_window_level(WindowLevel::AlwaysOnTop);
            self.move_visible(self.mini_position);
        } else {
            self.mini_position = self.window().outer_position().ok();
            self.mini = false;
            let w = self.window();
            w.set_window_level(WindowLevel::Normal);
            w.set_max_inner_size(None::<LogicalSize<f64>>);
            w.set_decorations(true);
            w.set_resizable(true);
            w.set_min_inner_size(Some(min_size(self.player.count)));
            let _ = w.request_inner_size(self.previous);
            self.move_visible(self.normal_position);
            if self.maximized {
                w.set_maximized(true)
            }
        }
        self.hits.clear()
    }
    fn change_count(&mut self, n: usize) {
        let old = self.player.count;
        if old == n {
            return;
        }
        let mut s: LogicalSize<f64> = self
            .window()
            .inner_size()
            .to_logical(self.window().scale_factor());
        let maximized = self.window().is_maximized();
        if !maximized {
            let limit = self
                .window()
                .current_monitor()
                .map_or(16384., |m| m.size().width as f64 / m.scale_factor() - 30.);
            s.width = self.store.data.prefs.layout_width(old, n, s.width, limit);
        }
        self.player.set_count(n);
        self.window().set_min_inner_size(Some(min_size(n)));
        if !maximized {
            let _ = self.window().request_inner_size(s);
        }
        self.schedule();
        self.hits.clear();
        self.queue_focus = false;
    }
    fn add_paths(&mut self, i: usize, paths: Vec<PathBuf>) {
        self.imports.submit(i, paths);
        self.next = Instant::now();
    }
    fn add_rows(&mut self, i: usize, rows: Result<Vec<player::Track>, &'static str>) {
        match rows {
            Err(message) => self.notify(message),
            Ok(rows) if rows.is_empty() => self.notify(tr("対応する音源や動画が見つかりません")),
            Ok(rows) => {
                let count = rows.len();
                if i < self.player.count {
                    self.player.active = i;
                }
                self.player.add_tracks(i, rows);
                self.hits.clear();
                self.schedule();
                if count > 1 {
                    self.notify(trf!(
                        "ペイン {} に {count} 件追加しました",
                        i + 1,
                        count = count
                    ));
                }
            }
        }
    }
    fn action(&mut self, a: Action, u: f32) {
        self.schedule();
        let app = &mut self.player;
        match a {
            Scroll(i, max, _, _) => app.panes[i].scroll = (u * max as f32).round() as usize,
            All => app.toggle_all(),
            Master => app.set_master((u * 100.).round() / 100.),
            Count(n) => self.change_count(n),
            Mini => self.resize_mini(),
            Drag => {
                let _ = self.window().drag_window();
            }
            Close => self.request_quit(),
            Help => self.show(Page::Help),
            Settings => self.show(Page::Settings),
            Sleep => self.show(Page::Sleep),
            Alarm => self.show(Page::Alarm),
            Output => self.show(Page::Output),
            AddMenu(i) => {
                self.show(Page::AddMenu(i));
                if let Some(hit) = self.hits.iter().find(|h| h.action == AddMenu(i)) {
                    self.panel.anchor = (hit.x + hit.w, hit.y - 5.);
                }
            }
            WebFocus(i) => app.web_focus(i),
            Autoplay(i) => self.autoplay(Some(i)),
            WebConfirm(i) => self.show(Page::Check(dialogs::Confirm::Web(i))),
            Playlist(i) => self.show(Page::Library(Some(i))),
            Save(i) => self.show(Page::Name(Some(i), None)),
            Sets => self.show(Page::Library(None)),
            Clear(i) => {
                if !app.panes[i].queue.is_empty() {
                    self.show(Page::Check(dialogs::Confirm::Clear(i)))
                }
            }
            Edit(i, k) => self.show(Page::Edit(i, k)),
            Add(i) => {
                #[cfg(windows)]
                let files = import::pick(self.window());
                #[cfg(not(windows))]
                let files = pick(self.window());
                self.add_paths(i, files);
            }
            Play(i) => app.toggle(i),
            Time(i) => {
                let b = !app.panes[i].remaining;
                if self.modifiers.shift_key() {
                    for p in &mut app.panes {
                        p.remaining = b
                    }
                } else {
                    app.panes[i].remaining = b
                }
            }
            Seek(i) => {
                let p = &app.panes[i];
                let d = p.duration();
                if d > 0. {
                    let t = d * u as f64;
                    if self.modifiers.shift_key() || self.modifiers.alt_key() {
                        if let Some(mut row) = p.track().cloned() {
                            if self.modifiers.shift_key() {
                                row.start = t
                            } else {
                                row.end = t
                            }
                            let (start, end) = row.bounds(d);
                            if end - start >= 0.1 {
                                app.edit(i, p.index, row)
                            } else {
                                self.notify(tr("開始と終了の間を0.1秒以上あけてください"))
                            }
                        }
                    } else {
                        app.seek(i, t)
                    }
                }
            }
            Step(i, n) => app.step(i, n),
            Skip(i, n) => app.seek(i, app.panes[i].state.position + n as f64),
            Repeat(i) => app.cycle_repeat(i),
            Shuffle(i) => app.shuffle(i),
            Choose(i, k) => app.choose(
                i,
                k,
                self.modifiers.control_key(),
                self.modifiers.shift_key(),
            ),
            Remove(i, k) => app.remove(i, k),
            MiniVolume(i) => {
                self.mini_volume = if self.mini_volume == Some(i) {
                    None
                } else {
                    Some(i)
                }
            }
            EqOpen(i) => {
                app.panes[i].eq_open ^= true;
                self.hits.clear()
            }
            EqRemember(i) => app.toggle_remember(i),
            EqPreset(i) => self.show(Page::Presets(i)),
            Volume(i)
            | Pan(i)
            | Swap(i)
            | Mono(i)
            | Cut(i, _)
            | Mute(i)
            | EqToggle(i)
            | EqReset(i)
            | EqBand(i, _) => {
                let p = &mut app.panes[i];
                match a {
                    Volume(_) => {
                        p.muted = false;
                        p.params.gain = (u * 100.).round() / 100.
                    }
                    Pan(_) => p.params.pan = u * 2. - 1.,
                    Swap(_) => p.params.swap ^= true,
                    Mono(_) => p.params.mono ^= true,
                    Cut(_, side) => {
                        if p.is_web() {
                            return;
                        }
                        p.params.cut = (p.params.cut != Some(side)).then_some(side);
                    }
                    Mute(_) => p.muted ^= true,
                    EqToggle(_) => p.eq_on ^= true,
                    EqReset(_) => p.eq = [0.; 10],
                    EqBand(_, k) => {
                        p.eq[k] = (u * 24.).round() * 0.5 - 6.;
                        p.eq_on = true
                    }
                    _ => unreachable!(),
                }
                app.apply(i)
            }
        }
    }
    fn row_target(&self) -> Option<RowTarget> {
        let (x, y) = self.pointer;
        if x < 0. || x >= self.size.0 || y < 0. || y >= self.size.1 {
            return None;
        }
        let i = self.at();
        let mut last = None;
        for h in &self.hits {
            if let Choose(j, k) = h.action {
                if i != j {
                    continue;
                }
                if y < h.y - 14. {
                    return None;
                }
                if y < h.y + h.h {
                    let after = y > h.y + 0.5 * h.h;
                    return Some((
                        j,
                        k + usize::from(after),
                        Some((h.x, if after { h.y + h.h } else { h.y }, h.w)),
                    ));
                }
                last = Some((h.x, h.y + h.h, h.w));
            }
        }
        if last.is_none() && y < self.size.1 * 0.56 {
            return None;
        }
        Some((i, self.player.panes[i].queue.len(), last))
    }
    fn row_motion(&mut self) {
        let Some(d) = &mut self.row_drag else { return };
        if (self.pointer.0 - d.origin.0).hypot(self.pointer.1 - d.origin.1) < 5. && !d.moved {
            return;
        }
        d.moved = true;
        let drag = *d;
        if drag.number {
            if let Some(Hit {
                action: Choose(i, k),
                ..
            }) = self.hit()
            {
                if i == drag.src {
                    self.player.choose(i, k, false, true)
                }
            }
        }
        if self.last_scroll.elapsed().as_millis() >= 120 {
            let i = self.at();
            let mut rows = self
                .hits
                .iter()
                .filter(|h| matches!(h.action,Choose(j,_)if j==i));
            if let (Some(first), Some(last)) = (rows.clone().next(), rows.next_back()) {
                let y = self.pointer.1;
                if y > first.y - 25. && y < first.y + 10. {
                    self.scroll(i, true)
                } else if y > last.y + last.h - 10. && y < last.y + last.h + 28. {
                    self.scroll(i, false)
                }
            }
            self.last_scroll = Instant::now();
        }
    }
    fn scroll(&mut self, i: usize, up: bool) {
        let p = &mut self.player.panes[i];
        let rows = view::rows_for(
            self.size.0,
            self.size.1,
            self.player.count,
            p.eq_open && !p.is_web(),
        )
        .max(1);
        let end = p.queue.len().saturating_sub(rows);
        p.scroll = if up {
            p.scroll.saturating_sub(1)
        } else {
            p.scroll.saturating_add(1)
        }
        .min(end)
    }
    fn wheel(&mut self, up: bool) {
        if self.clock_wheel(up) {
            return;
        }
        if self.panel.page.is_some() {
            if let Some(dialogs::Cmd::Adjust(i)) = self.panel.hit(self.pointer) {
                self.panel_action(dialogs::Cmd::Nudge(i, if up { 1 } else { -1 }));
                self.schedule();
            } else {
                self.panel.scroll(up);
            }
            return;
        }
        let amount = if up { 1. } else { -1. } * if self.modifiers.shift_key() { 5. } else { 1. };
        match self.hit().map(|h| h.action) {
            Some(MiniVolume(i) | Volume(i)) => self.action(
                Volume(i),
                (self.player.panes[i].params.gain + amount / 100.).clamp(0., 1.),
            ),
            Some(Master) => self.action(Master, (self.player.master + amount / 100.).clamp(0., 1.)),
            Some(Pan(i)) => self.action(
                Pan(i),
                (self.player.panes[i].params.pan * 0.5 + 0.5 + amount.signum() * 0.1).clamp(0., 1.),
            ),
            Some(EqBand(i, k)) => self.action(
                EqBand(i, k),
                ((self.player.panes[i].eq[k] + amount.signum() * 0.5 + 6.) / 12.).clamp(0., 1.),
            ),
            _ if !self.mini && self.pointer.1 > self.size.1 * 0.4 => self.scroll(self.at(), up),
            _ => (),
        }
    }
    fn mouse_press(&mut self, right: bool) {
        if self.clock_press(right) {
            return;
        }
        self.schedule();
        if self.panel.page.is_some() {
            if let Some(c) = self.panel.hit(self.pointer) {
                self.panel.clear_cursor();
                if let (Some(Page::Library(_)), dialogs::Cmd::Pick(k)) = (self.panel.page, c) {
                    if !right {
                        self.panel.library_drag = Some((k, self.pointer))
                    } else {
                        self.panel_action(dialogs::Cmd::Rename(k))
                    }
                } else if !right {
                    self.panel_action(c)
                }
            } else if matches!(self.panel.page, Some(Page::Menu(..) | Page::AddMenu(_))) {
                self.end_panel()
            }
            return;
        }
        if !self.mini && self.pointer.1 > 67. {
            self.player.active = self.at()
        }
        let h = self.hit();
        if !matches!(h.map(|v| v.action), Some(MiniVolume(_) | Volume(_))) {
            self.mini_volume = None
        }
        self.queue_focus = matches!(h.map(|v| v.action), Some(Choose(..)));
        let Some(h) = h else {
            if right && !self.mini && self.pointer.1 > self.size.1 * 0.55 {
                self.queue_menu(self.at());
                return;
            }
            self.player.deselect();
            return;
        };
        let h = h.grabbed(self.pointer);
        if !right {
            self.pressed = Some(h)
        }
        if let Choose(i, k) = h.action {
            let ctrl = self.modifiers.control_key();
            let shift = self.modifiers.shift_key();
            let number = self.pointer.0 < h.x + 32.;
            let selected = self.player.panes[i].selected.contains(&k);
            if right {
                if !selected {
                    self.player.choose(i, k, false, false)
                }
                self.show(Page::Menu(i, k));
                return;
            }
            let double = !ctrl
                && !shift
                && !number
                && self
                    .last_click
                    .is_some_and(|(a, t)| a == h.action && t.elapsed().as_millis() < 440);
            if double {
                self.player.choose(i, k, false, false);
                self.activate_row(i, k);
                self.last_click = None;
                return;
            }
            self.last_click = Some((h.action, Instant::now()));
            if !selected || number || shift {
                self.player.choose(i, k, ctrl, shift)
            }
            self.row_drag = Some(RowDrag {
                src: i,
                k,
                origin: self.pointer,
                number,
                moved: false,
                was_selected: selected && !shift && !number,
            });
            return;
        }
        if !right && matches!(h.action, EqBand(..) | Pan(_)) {
            if self
                .last_click
                .is_some_and(|(a, t)| a == h.action && t.elapsed() < Duration::from_millis(440))
            {
                self.last_click = None;
                self.pressed = None;
                self.action(h.action, 0.5);
                return;
            }
            self.last_click = Some((h.action, Instant::now()));
        } else {
            self.last_click = None;
        }
        if right {
            return;
        }
        if matches!(h.action, Seek(_)) && (self.modifiers.shift_key() || self.modifiers.alt_key()) {
            self.pressed = None
        }
        self.action(h.action, h.value(self.pointer))
    }
    fn queue_menu(&mut self, i: usize) {
        let pane = &self.player.panes[i];
        if pane.track().is_some() {
            let k = pane.selected.iter().copied().min().unwrap_or(pane.index);
            if pane.selected.is_empty() {
                self.player.choose(i, k, false, false)
            }
            self.show(Page::Menu(i, k));
        }
    }
    fn release(&mut self) {
        self.clock_release();
        self.panel.slider = None;
        self.library_release();
        self.panel.range = None;
        if self.pressed.is_some_and(|h| matches!(h.action, Volume(_))) {
            self.mini_volume = None;
        }
        self.pressed = None;
        let Some(d) = self.row_drag.take() else {
            return;
        };
        if d.moved {
            self.last_click = None;
            if !d.number {
                if let Some((dest, at, _)) = self.row_target() {
                    self.player
                        .transfer(d.src, dest, at, self.modifiers.control_key());
                    self.hits.clear();
                    self.schedule()
                }
            }
        } else if d.was_selected {
            self.player
                .choose(d.src, d.k, self.modifiers.control_key(), false)
        }
    }
    fn render(&mut self) {
        let hover = self.hit().map(|h| h.action);
        let light = self.light();

        let [accent, first, second, third] =
            self.panel.display_palette(&self.store.data.prefs, light);
        let colors = [first, second, third];
        let line = self
            .row_drag
            .filter(|d| d.moved && !d.number)
            .and_then(|_| self.row_target());
        let display = self.screen.as_mut().unwrap();
        let size = display.window.inner_size();
        let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else {
            return;
        };
        if display.surface.resize(w, h).is_err() {
            return;
        }
        let Ok(mut buffer) = display.surface.buffer_mut() else {
            return;
        };
        let (pw, ph) = (w.get() as f32, h.get() as f32);
        let min = min_size(self.player.count);
        let (mw, mh) = if self.mini {
            (380., 30. * self.player.count as f32)
        } else {
            (min.width as f32, min.height as f32)
        };
        self.scale = (display.window.scale_factor() as f32)
            .min(pw / mw)
            .min(ph / mh);
        self.size = (pw / self.scale, ph / self.scale);
        for p in &mut self.player.panes[..self.player.count] {
            let slots = view::rows_for(
                self.size.0.max(mw),
                self.size.1.max(600.),
                self.player.count,
                p.eq_open && !p.is_web(),
            )
            .max(1);
            if !self.mini {
                p.scroll = p.scroll.min(p.queue.len().saturating_sub(slots))
            }
        }

        let Some(pix) = tiny_skia::PixmapMut::from_bytes(
            bytemuck::cast_slice_mut(&mut buffer[..]),
            size.width,
            size.height,
        ) else {
            return;
        };
        let mut pen = Pen {
            pix,
            fonts: &mut self.fonts,
            s: self.scale,
        };
        self.art.enabled = self.store.data.prefs.covers;
        let update = self.updates.status(self.store.data.prefs.updates.preview);
        let mut v = View {
            update_available: matches!(update, updates::Status::Available { .. }),
            pen: &mut pen,
            hits: vec![],
            hover,
            pointer: self.pointer,
            drop_pane: self.drop_pane,

            art: &mut self.art,
            web_art: &mut self.web_art,
            eq_presets: &self.store.data.eq_presets,
            wall: &mut self.wall,
            wallpaper: &self.store.data.prefs.wallpaper,
            light,
            colors,
            accent,
            mini_volume: self.mini_volume,
            sleep_label: &self.timers.sleep_label,
            alarm_label: &self.timers.alarm_label,
        };
        v.draw(&self.player, self.size.0, self.size.1, self.mini);
        self.hits = v.hits;
        if let Some((i, _, Some((x, y, w)))) = line {
            pen.round(x, y - 1.5, w, 3., 1.5, colors[i])
        }
        if !self.mini {
            dialogs::draw(
                &mut self.panel,
                &mut pen,
                &self.player,
                &self.store,
                &self.timers,
                update,
                self.pointer,
                self.size,
                light,
            );
            let status = self
                .toast
                .as_ref()
                .map(|(message, _)| message.as_str())
                .or_else(|| {
                    (self.panel.page.is_none() && self.imports.scanning())
                        .then_some(tr("ファイルを探しています…"))
                });
            if let Some(msg) = status {
                let w = (pen.width(msg, 13., false) + 40.).min(self.size.0 - 40.);
                let x = (self.size.0 - w) / 2.;
                let top = if self.panel.page.is_none() {
                    self.size.1 - 111.
                } else {
                    self.size.1 - 55.
                };
                pen.round(x, top, w, 38., 9., 0x3e3855);
                pen.text(msg, x + 20., top + 19., 13., 0xffffff, false, w - 40.);
            }
        }
        if self.hint_shown && self.store.data.prefs.tips {
            if self.panel.page.is_some() {
                if let Some(label) = self.panel.tip(self.pointer) {
                    tips::balloon(&mut pen, label, self.pointer, light)
                }
            } else if let Some(&hit) = self.hits.iter().rev().find(|h| h.contains(self.pointer)) {
                tips::draw(&mut pen, &self.player, hit, self.pointer, light)
            }
        }
        display.window.pre_present_notify();
        let _ = buffer.present();
    }
    fn keyboard(&mut self, code: KeyCode, text: Option<&str>, repeat: bool) {
        use KeyCode::*;
        let ctrl = self.modifiers.control_key();
        let shift = self.modifiers.shift_key();
        if code == F1
            && !repeat
            && !matches!(
                self.panel.page,
                Some(Page::Help | Page::Autoplay(_) | Page::Ringing | Page::Check(_))
            )
        {
            self.show(Page::Help);
            return;
        }
        if self.panel.page.is_some() {
            #[cfg(windows)]
            if ctrl && code == KeyV && self.panel.page == Some(Page::Batch) {
                if !repeat {
                    self.paste_batch();
                }
                return;
            }
            #[cfg(windows)]
            if ctrl && self.panel.field_text().is_some() {
                if code == KeyV {
                    let text = clipboard::paste(self.window());
                    if let Some(text) = text {
                        self.panel.enter(&text);
                        self.update_preview()
                    }
                    return;
                }
                if code == KeyC {
                    let _ = clipboard::copy(self.window(), self.panel.field_text().unwrap_or(""));
                    return;
                }
            }
            if !repeat || !matches!(code, Enter | Escape | NumpadEnter) {
                if let Some(c) = self.panel.key(code, text, ctrl, shift) {
                    self.panel_action(c)
                }
            }
            self.update_preview();
            self.schedule();
            return;
        }
        if repeat && !matches!(code, ArrowLeft | ArrowRight | ArrowUp | ArrowDown) {
            return;
        }
        let i = self.player.active;
        let sel = self.player.panes[i].selection();
        self.schedule();
        let command = match code {
            KeyM if ctrl => Mini,
            Comma if ctrl => Settings,
            #[cfg(windows)]
            KeyV if ctrl && !self.mini => {
                if !repeat {
                    self.add_rows(i, clipboard::links(self.window()));
                }
                return;
            }
            Escape if self.mini_volume.is_some() => {
                self.mini_volume = None;
                return;
            }
            Escape if self.mini => Mini,
            Escape => {
                self.player.deselect();
                self.queue_focus = false;
                return;
            }
            KeyO if ctrl && !self.mini => Add(i),
            KeyZ if ctrl && !self.mini => {
                self.player.undo();
                self.hits.clear();
                return;
            }
            KeyA if ctrl && !self.mini => {
                self.queue_focus = true;
                self.player.select_all(i);
                return;
            }
            Delete if !self.mini && self.queue_focus => {
                self.player.delete_selected(i);
                self.hits.clear();
                return;
            }
            F10 | ContextMenu if !self.mini && (shift || code == ContextMenu) => {
                self.queue_menu(i);
                if let Some(Page::Menu(_, k)) = self.panel.page {
                    self.panel.anchor = self
                        .hits
                        .iter()
                        .find(|h| h.action == Choose(i, k))
                        .map_or((self.size.0 * 0.4, self.size.1 * 0.45), |h| {
                            (h.x + 45., h.y + 15.)
                        });
                    self.panel.first();
                }
                return;
            }
            ArrowUp | ArrowDown if !self.mini => {
                let p = &self.player.panes[i];
                let k = sel
                    .unwrap_or(p.index)
                    .saturating_add_signed(if code == ArrowUp { -1 } else { 1 })
                    .min(p.queue.len().saturating_sub(1));
                self.player.choose(i, k, false, shift);
                self.queue_focus = true;
                let p = &mut self.player.panes[i];
                let h = view::rows_for(
                    self.size.0,
                    self.size.1,
                    self.player.count,
                    p.eq_open && !p.is_web(),
                )
                .max(1);
                p.scroll = p.scroll.min(k).max((k + 1).saturating_sub(h));
                return;
            }
            Enter | NumpadEnter if !self.mini && self.queue_focus && sel.is_some() => {
                self.activate_row(i, sel.unwrap());
                return;
            }
            Enter | NumpadEnter => Play(i),
            Space if !self.queue_focus || self.mini => All,
            F1 => Action::Help,
            Home | End => {
                let d = self.player.panes[i].duration();
                if code == Home || d > 0. {
                    self.player.seek(i, if code == Home { 0. } else { d })
                }
                return;
            }
            ArrowLeft => Skip(i, -5),
            ArrowRight => Skip(i, 5),
            Digit1 => Play(0),
            Digit2 if self.player.count >= 2 => Play(1),
            Digit3 if self.player.count >= 3 => Play(2),
            _ => return,
        };
        self.action(command, 0.);
    }
}
fn is_image(path: &std::path::Path) -> bool {
    path.extension().and_then(|v| v.to_str()).is_some_and(|v| {
        matches!(
            v.to_ascii_lowercase().as_str(),
            "jpg" | "png" | "jpeg" | "bmp" | "webp"
        )
    })
}
fn supported(path: &std::path::Path) -> bool {
    path.extension().and_then(|v| v.to_str()).is_some_and(|s| {
        matches!(
            s.to_ascii_lowercase().as_str(),
            "wav"
                | "wave"
                | "flac"
                | "mp3"
                | "mp2"
                | "mp1"
                | "ogg"
                | "oga"
                | "m4a"
                | "aac"
                | "aiff"
                | "aif"
                | "mp4"
                | "m4v"
                | "mov"
                | "mkv"
                | "mka"
                | "caf"
                | "webm"
                | "alac"
        )
    })
}
fn icon() -> Option<Icon> {
    let image = image::load_from_memory(include_bytes!("art/mimi.png"))
        .ok()?
        .to_rgba8();
    let (w, h) = image.dimensions();
    Icon::from_rgba(image.into_raw(), w, h).ok()
}
impl ApplicationHandler<DropEvent> for App<'_> {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.screen.is_some() {
            return;
        }
        if let Some(m) = el.primary_monitor() {
            let area = m.size().to_logical::<f64>(m.scale_factor());
            self.previous.width = self
                .previous
                .width
                .min(area.width - 32.)
                .max(min_size(self.player.count).width);
            self.previous.height = self.previous.height.min(area.height - 92.).max(600.);
        }
        let attrs = Window::default_attributes()
            .with_title("Mimi")
            .with_window_icon(icon())
            .with_inner_size(self.previous)
            .with_min_inner_size(min_size(self.player.count));
        #[cfg(windows)]
        let attrs = {
            use winit::platform::windows::WindowAttributesExtWindows;
            attrs.with_drag_and_drop(false)
        };
        let window = Rc::new(el.create_window(attrs).expect("window"));
        #[cfg(windows)]
        let drop_target = windows_drop::Registration::attach(&window, self.proxy.clone())
            .map_err(|e| {
                self.player.error = Some(trf!(
                    "ドラッグを使用できません。＋追加から選択してください ({e})",
                    e = e
                ));
            })
            .ok();
        let context = softbuffer::Context::new(window.clone()).expect("context");
        let surface = softbuffer::Surface::new(&context, window.clone()).expect("surface");
        self.screen = Some(Display {
            #[cfg(windows)]
            _drop_target: drop_target,
            window,
            surface,
        });
        if self.store.legacy {
            self.show(Page::Check(dialogs::Confirm::Migrate))
        } else if self.store.available()
            && self.updates.check(&mut self.store.data.prefs.updates, true)
        {
            self.schedule();
        }
        self.window().request_redraw();
    }
    fn user_event(&mut self, _: &ActiveEventLoop, event: DropEvent) {
        self.drag_event(event)
    }
    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let clear_hint = matches!(
            &event,
            WindowEvent::CursorMoved { .. }
                | WindowEvent::KeyboardInput { .. }
                | WindowEvent::MouseInput { .. }
                | WindowEvent::MouseWheel { .. }
                | WindowEvent::CursorLeft { .. }
                | WindowEvent::Focused(false)
        );
        let had_hint = self.hint_shown;
        if clear_hint {
            self.hovered = Instant::now();
            self.hint_shown = false;
        }
        match event {
            WindowEvent::CloseRequested => self.request_quit(),
            WindowEvent::RedrawRequested => {
                self.render();
                return;
            }
            WindowEvent::Resized(size) => {
                self.pressed = None;
                self.hits.clear();
                if !self.mini && !self.window().is_maximized() {
                    let s: LogicalSize<f64> = size.to_logical(self.window().scale_factor());
                    if s.width >= 640. && s.height >= 500. {
                        self.store
                            .data
                            .prefs
                            .resized(self.player.count, s.width.round() as u32);
                        self.store.data.prefs.height = s.height.round() as u32;
                        self.schedule()
                    }
                }
            }
            WindowEvent::ThemeChanged(_) | WindowEvent::ScaleFactorChanged { .. } => {
                self.pressed = None
            }
            WindowEvent::ModifiersChanged(m) => self.modifiers = m.state(),
            WindowEvent::Ime(Ime::Commit(s)) => {
                self.panel.preedit.clear();
                self.panel.enter(&s)
            }
            WindowEvent::Ime(Ime::Preedit(s, _)) => self.panel.preedit = s,
            WindowEvent::KeyboardInput { event, .. } if event.state.is_pressed() => {
                if let PhysicalKey::Code(k) = event.physical_key {
                    self.keyboard(k, event.text.as_deref(), event.repeat)
                }
            }
            WindowEvent::Focused(false) => {
                self.pressed = None;
                self.modifiers = ModifiersState::default();
                self.panel.range = None;
                self.panel.slider = None;
                self.panel.library_drag = None;
                self.panel.cancel_clock_drag();
                if matches!(self.panel.page, Some(Page::Menu(..) | Page::AddMenu(_))) {
                    self.end_panel()
                }
                self.row_drag = None;
                self.mini_volume = None;
            }
            WindowEvent::CursorLeft { .. } => {
                if self.drop_pane.is_none() {
                    self.pointer = (-1., -1.)
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                #[cfg(not(windows))]
                if self.drop_pane.is_some() {
                    self.pointer = (
                        position.x as f32 / self.scale,
                        position.y as f32 / self.scale,
                    );
                    return self
                        .drag_event(DropEvent::Over((position.x as f32, position.y as f32)));
                }
                let before = self.hit().map(|h| h.action);
                self.cursor(position.x as f32, position.y as f32);
                self.panel
                    .clock_move(self.pointer, self.modifiers.shift_key());
                if self.panel.page.is_some() {
                    if let Some(Page::Menu(..) | Page::AddMenu(_)) = self.panel.page {
                        self.panel.menu_motion(self.pointer, Instant::now());
                    }
                    if self.panel.slider.is_some() {
                        self.drag_control()
                    }
                    if self.panel.range.is_some() {
                        self.set_range(self.pointer.0)
                    }
                } else if self.row_drag.is_some() {
                    self.row_motion()
                } else if let Some(h) = self.pressed {
                    if matches!(
                        h.action,
                        Pan(_) | Seek(_) | Master | Volume(_) | EqBand(..) | Scroll(..)
                    ) {
                        self.action(h.action, h.value(self.pointer))
                    }
                } else if !had_hint
                    && before == self.hit().map(|h| h.action)
                    && !matches!(before, Some(Seek(_)))
                    && self.drop_pane.is_none()
                {
                    return;
                }
            }
            WindowEvent::MouseInput { state, button, .. }
                if matches!(button, MouseButton::Left | MouseButton::Right) =>
            {
                if state == ElementState::Pressed {
                    self.mouse_press(button == MouseButton::Right)
                } else {
                    self.release()
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let delta = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32,
                };
                if delta != 0. {
                    self.wheel(delta > 0.)
                }
            }
            #[cfg(not(windows))]
            WindowEvent::HoveredFile(_) => {
                return self.drag_event(DropEvent::Over((
                    self.pointer.0 * self.scale,
                    self.pointer.1 * self.scale,
                )))
            }
            #[cfg(not(windows))]
            WindowEvent::HoveredFileCancelled => return self.drag_event(DropEvent::Leave),
            #[cfg(not(windows))]
            WindowEvent::DroppedFile(file) => {
                return self.drag_event(DropEvent::Files(
                    (self.pointer.0 * self.scale, self.pointer.1 * self.scale),
                    vec![file],
                ))
            }
            _ => return,
        }
        if self.quit {
            el.exit()
        } else {
            self.window().request_redraw()
        }
    }
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        if self.quit {
            el.exit();
            return;
        }
        let now = Instant::now();
        if self.panel.menu_tick(now) {
            self.window().request_redraw();
        }
        if now >= self.next {
            #[cfg(windows)]
            self.sync_tray();
            let was = self.timers.ringing;
            let was_sleep = self.timers.sleep.is_some();
            let mut changed =
                self.timers
                    .tick(timers::now(), &mut self.player, &self.store.data.prefs);
            if was_sleep && self.timers.sleep.is_none() && self.panel.page == Some(Page::Sleep) {
                self.end_panel();
                self.notify(tr("スリープタイマーで再生を停止しました"));
            }
            if !was && self.timers.ringing {
                #[cfg(windows)]
                self.restore_window();
                #[cfg(not(windows))]
                self.window().set_minimized(false);
                if matches!(self.panel.page, Some(Page::Check(dialogs::Confirm::Loud))) {
                    self.end_panel()
                }
                if self.panel.page == Some(Page::Alarm) {
                    self.end_panel()
                }
                self.show(Page::Ringing);
                self.window()
                    .request_user_attention(Some(winit::window::UserAttentionType::Critical));
            } else if was && !self.timers.ringing && self.panel.page == Some(Page::Ringing) {
                self.end_panel()
            }
            if !self.timers.ringing {
                if let Some(e) = self.timers.error.take() {
                    if self.mini {
                        self.resize_mini()
                    }
                    self.notify(e);
                    changed = true;
                }
            }
            // A queued shell open must not mutate indices beneath a row editor
            // or confirmation. Deliver the batch when the modal has finished.
            if matches!(self.panel.page, None | Some(Page::Settings | Page::Help))
                && self.panel.resume.is_none()
                && self.row_drag.is_none()
            {
                if let Some(batch) = self.instance.as_mut().and_then(shell::Instance::poll) {
                    #[cfg(windows)]
                    self.restore_window();
                    let prefs = &self.store.data.prefs;
                    if let Some(i) = self.player.external(
                        batch.into_iter().map(Into::into).collect(),
                        &prefs.open_target,
                        &prefs.open_mode,
                    ) {
                        self.player.active = i;
                        self.hits.clear();
                        self.schedule();
                    }
                    changed = true
                }
            }
            // Don't replace a demo or its selection underneath an open editor.
            if self.panel.page.is_none() && self.row_drag.is_none() && self.pressed.is_none() {
                if let Some((pane, rows)) = self.imports.poll() {
                    self.add_rows(pane, rows);
                    changed = true;
                }
                changed |= self.imports.scanning();
            }
            changed |= self.player.tick();
            if let Some(note) = self.player.output_notice.take() {
                self.notify(note);
                changed = true;
            }
            if self.updates.poll() {
                changed = true;
                if let updates::Status::Available { version, .. } =
                    self.updates.status(self.store.data.prefs.updates.preview)
                {
                    self.notify(trf!(
                        "Mimi {version} を入手できます。設定のバージョン表示から確認できます",
                        version = version
                    ));
                }
            }
            changed |= self.panel.pair_countdown_changed(&self.player.companion);
            if self.panel.page == Some(Page::Repair) {
                changed |= self.repair_tick()
            }
            if self.panel.page.is_none() && std::mem::take(&mut self.player.request_pairing) {
                self.browser();
                changed = true
            }
            if !self.hint_shown
                && self.store.data.prefs.tips
                && self.pointer.0 >= 0.
                && self.hovered.elapsed() >= Duration::from_millis(570)
                && self.pressed.is_none()
                && self.row_drag.is_none()
                && self.drop_pane.is_none()
                && self.panel.library_drag.is_none()
                && self.panel.slider.is_none()
                && self.panel.range.is_none()
            {
                self.hint_shown = true;
                changed = true
            }
            changed |= self.art.tick();
            if self.wall.tick() {
                if let Some(msg) = self.wall.error().map(str::to_owned) {
                    self.notify(msg)
                }
                changed = true;
            }
            if self.auto_start
                && (self.diagnostic.is_none() || self.player.panes.iter().all(|p| !p.analyzing))
            {
                self.player.toggle_all();
                self.auto_start = false;
                changed = true;
            }
            if self.toast.as_ref().is_some_and(|v| now >= v.1) {
                changed = true;
                self.toast = None
            }
            if self.row_drag.is_some_and(|r| r.moved) {
                self.row_motion();
                changed = true
            }
            if changed && self.window().is_minimized() != Some(true) {
                self.window().request_redraw()
            }
            if self.scheduled.is_some_and(|t| now >= t)
                || now.duration_since(self.last_save) >= Duration::from_secs(8)
            {
                self.last_save = now;
                self.scheduled = None;
                if let Err(e) = self.store.save(&self.player) {
                    self.notify(trf!("保存できません　{e}", e = e));
                    self.window().request_redraw()
                }
            }
            if let Some(deadline) = self.diagnostic {
                if now >= deadline {
                    println!(
                        "positions {:?} peaks {:?} playing {:?}",
                        self.player.panes.each_ref().map(|p| p.state.position),
                        self.player.panes.each_ref().map(|p| p.wave.samples.len()),
                        self.player.panes.each_ref().map(|p| p.state.playing)
                    );
                    self.diagnostic = Some(now + Duration::from_secs(1))
                }
            }
            let delay = if self.player.any_playing()
                || self.timers.ringing
                || self.timers.previewing()
                || self.timers.sleep.is_some()
            {
                80
            } else {
                170
            };
            self.next = now + Duration::from_millis(delay);
        }
        el.set_control_flow(ControlFlow::WaitUntil(
            self.panel
                .menu_deadline()
                .unwrap_or(self.next)
                .min(self.next),
        ));
    }
}
fn main() {
    let event_loop = EventLoop::<DropEvent>::with_user_event()
        .build()
        .expect("desktop");

    let mut files = vec![];
    let mut play = false;
    let mut demo = false;
    let mut temp = false;
    let mut diagnostic = None;
    for arg in std::env::args_os().skip(1) {
        if arg == "--play" {
            play = true
        } else if arg == "--diagnostics" {
            diagnostic = Some(Instant::now())
        } else if arg == "--demo" {
            demo = true
        } else if arg == "--temporary" {
            temp = true
        } else {
            let p = PathBuf::from(arg);
            if supported(&p) {
                files.push(p)
            }
        }
    }
    let temporary = temp || diagnostic.is_some() || demo;
    i18n::select(0);

    let instance = if temporary {
        None
    } else {
        match shell::Instance::start(&files) {
            Ok(None) => return,
            Ok(first) => first,
            Err(e) => {
                #[cfg(windows)]
                rfd::MessageDialog::new()
                    .set_title("Mimi")
                    .set_description(&e)
                    .set_level(rfd::MessageLevel::Error)
                    .show();
                #[cfg(not(windows))]
                eprintln!("{e}");
                return;
            }
        }
    };
    let data = paint::system_fonts();

    let mut store = Store::open(temporary);
    i18n::select(store.data.prefs.language);
    let mut player = Player::new();
    if !temporary && store.available() {
        player.companion = companion::Companion::new();
    }
    if diagnostic.is_some() || demo || (temp && !files.is_empty()) {
        player.set_count(3);
        if demo {
            store::demos(&mut player)
        }
        for (i, f) in files.into_iter().enumerate() {
            player.add(i % 3, vec![f], false)
        }
    } else {
        if !store.legacy {
            store.restore(&mut player)
        }
        if !files.is_empty() {
            play = false
        }
    }

    let previous = if diagnostic.is_some() {
        LogicalSize::new(1236., 720.)
    } else {
        LogicalSize::new(
            store.data.prefs.widths[player.count - 1] as f64,
            store.data.prefs.height as f64,
        )
    };
    let mut app = App {
        hovered: Instant::now(),
        hint_shown: false,
        instance,
        web_art: Default::default(),
        #[cfg(windows)]
        tray: None,
        #[cfg(windows)]
        in_tray: false,
        wall: wall::Wall::default(),
        screen: None,
        fonts: Fonts::new(&data),
        player,
        store,
        updates: Default::default(),
        panel: Panel::default(),
        timers: Timers::default(),
        art: art::Cache::new(),
        imports: loading::Imports::default(),
        pointer: (-1., -1.),
        size: (previous.width as f32, previous.height as f32),
        scale: 1.,
        hits: vec![],
        pressed: None,
        modifiers: ModifiersState::default(),
        mini: false,
        previous,
        drop_pane: None,
        #[cfg(windows)]
        proxy: event_loop.create_proxy(),
        next: Instant::now(),
        diagnostic,
        auto_start: play,
        last_save: Instant::now(),
        scheduled: None,
        quit: false,
        toast: None,
        mini_volume: None,
        normal_position: None,
        mini_position: None,
        maximized: false,
        last_click: None,
        row_drag: None,
        last_scroll: Instant::now(),
        queue_focus: false,
    };
    if let Some(msg) = app.store.warning.clone() {
        app.notify(msg)
    }
    event_loop.run_app(&mut app).expect("event loop")
}
