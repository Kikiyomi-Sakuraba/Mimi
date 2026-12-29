use super::*;
use crate::i18n::t as tr;
use crate::{companion::Connection, shell};
const TARGETS: [&str; 3] = ["first", "last", "empty"];
const MODES: [&str; 4] = ["play", "append", "next", "replace"];
const FIREFOX: &str = "https://addons.mozilla.org/firefox/addon/mimi-companion/";
const CHROME_MANUAL: &str = "https://github.com/Kikiyomi-Sakuraba/Mimi/releases/tag/v1.0.0";
const CHROME: &str =
    "https://chromewebstore.google.com/detail/mimi-companion/mmhfmoblkiahndlcaedelicofjcpdlbn";

pub(super) fn open(url: &str) -> bool {
    if ![
        FIREFOX,
        CHROME,
        CHROME_MANUAL,
        crate::updates::RELEASES,
        about::PROJECT,
        about::SUPPORT,
        about::SITE,
    ]
    .contains(&url)
        && !crate::player::canonical(url)
    {
        return false;
    }
    #[cfg(windows)]
    {
        use windows::{
            core::{w, HSTRING, PCWSTR},
            Win32::{
                Foundation::HWND,
                UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
            },
        };
        // URL is a canonical HTTPS watch page or a fixed project/store link.
        unsafe {
            ShellExecuteW(
                HWND(0),
                w!("open"),
                &HSTRING::from(url),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
            .0 > 32
        }
    }
    #[cfg(not(windows))]
    {
        std::process::Command::new("xdg-open")
            .arg(url)
            .spawn()
            .is_ok()
    }
}
#[path = "settings_ui.rs"]
mod ui;
const RANGES: [(u32, u32, u32, &str); 4] = [
    (380, 800, 10, "px"),
    (0, 100, 1, "%"),
    (0, 100, 1, "%"),
    (0, 32, 1, "px"),
];

pub(super) fn adjacent(c: Cmd, step: i8) -> Option<Cmd> {
    let next =
        |n: usize, len: usize| (n as isize + step as isize).rem_euclid(len as isize) as usize;
    match c {
        Section(k) => Some(Section(next(k, 6))),
        Language(k) => Some(Language(next(k, crate::i18n::NAMES.len()))),
        Pick(k) => [(0, 3), (6, 3), (30, 3), (33, 4), (60, 3), (63, 5)]
            .into_iter()
            .find(|&(base, n)| (base..base + n).contains(&k))
            .map(|(base, n)| Pick(base + next(k - base, n))),
        _ => None,
    }
}
pub(super) fn draw(
    f: &mut Form<'_, '_, '_>,
    store: &Store,
    app: &Player,
    update: crate::updates::Status,
) {
    let p = &store.data.prefs;
    f.tabs();
    match f.panel.tab {
        0 => f.basic(p, app),
        1 => f.appearance(p),
        2 => f.background(p),
        3 => browser::draw(f, app, p),
        4 => f.files(p),
        _ => f.data_page(store),
    }
    f.rule(515.);
    if f.panel.error.is_empty() {
        f.button(23., 528., 122., tr("操作ガイド"), Pick(14), false);
        let available = matches!(update, crate::updates::Status::Available { .. });
        if available {
            f.text(296., 545., 13., tr("更新があります"), false, 114.);
        }
        f.button(
            407.,
            528.,
            200.,
            concat!("Mimi  ", env!("CARGO_PKG_VERSION"), "  ›"),
            Pick(53),
            available,
        );
        let ink = if available { f.bg } else { f.accent };
        view::Icon::Info.draw(f.pen, f.origin.0 + 427., f.origin.1 + 545., 16., ink);
    } else {
        let error = f.panel.error.clone();
        f.text(23., 544., 12., &error, false, 584.);
    }
}

impl App<'_> {
    pub(crate) fn browser(&mut self) {
        self.show(Settings);
        self.panel.tab = 3
    }
    pub(super) fn settings_action(&mut self, c: Cmd) {
        let available = self.store.available();
        let p = &mut self.store.data.prefs;
        match c {
            Section(tab) => {
                self.panel.tab = tab;
                self.panel.cursor = self.panel.cursor.map(|_| 1 + tab);
                self.panel.hits.clear();
            }
            Language(k) => {
                p.language = k as u8;
                crate::i18n::select(p.language);
                self.fonts.language_changed();
            }
            Pick(n @ 0..=2) => p.theme = n as u8,
            Pick(3) => self.show(Colors),
            Swatch(i) => {
                self.show(Colors);
                self.panel.focus(i);
            }
            Pick(n @ 6..=8) => {
                let mode = (n - 6) as u8;
                if p.width_mode != mode {
                    p.width_mode = mode;
                    p.preferred_pane = None;
                }
            }
            Pick(9) => p.restore ^= true,
            Pick(10) => p.covers ^= true,
            Pick(11) => self.show(Output),
            Pick(48) if available => self.start_repair(),
            Pick(48) => self.panel.error = tr("保存先を確認してください").into(),
            Pick(12) => {
                store::demos(&mut self.player);
                self.end_panel()
            }
            Pick(13) => {
                if !self.store.available()
                    || std::process::Command::new(if cfg!(windows) {
                        "explorer.exe"
                    } else {
                        "xdg-open"
                    })
                    .arg(&self.store.dir)
                    .spawn()
                    .is_err()
                {
                    self.panel.error = tr("保存先を開けません").into()
                }
            }
            Pick(14) => self.show(Help),
            Pick(15) => self.import_lists(),
            Pick(16) => {
                #[cfg(windows)]
                let path = rfd::FileDialog::new()
                    .set_parent(self.window())
                    .add_filter(tr("画像"), &["png", "jpeg", "jpg", "bmp", "webp"])
                    .pick_file();
                #[cfg(not(windows))]
                let path = crate::pick(self.window()).into_iter().next();
                if let Some(file) = path.filter(|p| crate::is_image(p)) {
                    self.set_background(file);
                }
            }
            Pick(53) => self.show(About),
            Pick(54) => p.wallpaper.path = None,
            Pick(55) => self.show(Preview),
            Pick(56) => p.wallpaper.mini ^= true,
            Pick(57) => {
                p.wallpaper = crate::wall::Options {
                    path: p.wallpaper.path.clone(),
                    ..Default::default()
                }
            }
            Pick(n @ 60..=62) => p.wallpaper.fit = (n - 60) as u8,
            Pick(n @ 63..=67) => p.wallpaper.anchor = (n - 63) as u8,
            Nudge(i, step) => {
                let (min, max, delta, _) = RANGES[i];
                let before = [
                    p.mini_width,
                    p.wallpaper.opacity as u32,
                    p.wallpaper.transparency as u32,
                    p.wallpaper.blur as u32,
                ][i];
                self.change_slider(
                    i,
                    before
                        .saturating_add_signed(delta as i32 * step as i32)
                        .clamp(min, max),
                )
            }
            Pick(17) => p.tray ^= true,
            Pick(18) => {
                p.video_art ^= true;
                self.player.video_art = p.video_art;
                self.player.configure_web()
            }
            Pick(19) => p.tips ^= true,

            Pick(n @ 30..=32) => p.open_target = TARGETS[n - 30].into(),
            Pick(n @ 33..=36) => p.open_mode = MODES[n - 33].into(),
            Pick(n @ 37..=39) => {
                let result = match n {
                    37 => shell::register(),
                    38 => shell::unregister(),
                    _ => shell::defaults(),
                };
                match result {
                    Err(e) => self.panel.error = e,
                    Ok(()) if n == 37 => {
                        self.notify(tr("「プログラムから開く」の候補に追加しました"))
                    }
                    Ok(()) if n == 38 => self.notify(tr("Mimi の候補登録を解除しました")),
                    _ => (),
                }
            }
            Pick(40) => self.player.companion.pair(),
            #[cfg(windows)]
            Pick(41) => {
                if let Connection::Waiting { code } = self.player.companion.connection() {
                    if crate::clipboard::copy(self.window(), code).is_some() {
                        self.notify(tr("接続コードをコピーしました"))
                    } else {
                        self.notify(tr("コピーできませんでした。もう一度お試しください"))
                    }
                }
            }
            Pick(42) => {
                if matches!(
                    self.player.companion.connection(),
                    Connection::Waiting { .. }
                ) {
                    self.player.companion.forget();
                }
            }
            Pick(47) => self.autoplay(None),
            Pick(49) => self.show(Check(Confirm::Forget)),
            Pick(43) => {
                p.web_window ^= true;
                self.player.web_window = p.web_window
            }
            Pick(44) => {
                p.url_start ^= true;
                self.player.url_start = p.url_start
            }
            Pick(n @ (45 | 46 | 68)) => {
                let url = match n {
                    45 => FIREFOX,
                    46 => CHROME,
                    _ => CHROME_MANUAL,
                };
                if !open(url) {
                    self.notify(tr(
                        "ブラウザーを開けませんでした。連携ガイドに掲載の URL をお使いください",
                    ))
                }
            }
            _ => self.end_panel(),
        }
    }
}
impl Panel {
    pub(super) fn devices(&mut self, output: &str) {
        self.options = vec![String::new()];
        self.options.extend(Player::devices());
        self.device = self.options.iter().position(|s| s == output);
        self.offset = self.device.unwrap_or_default().saturating_sub(5);
        if self.device.is_none() {
            self.error = tr("以前の機器が見つかりません。出力先を選択してください。").into()
        }
    }
}
impl App<'_> {
    pub(super) fn output_action(&mut self, c: Cmd) {
        match c {
            Section(0) => {
                let name = self
                    .panel
                    .device
                    .and_then(|i| self.panel.options.get(i))
                    .unwrap_or(&self.player.output)
                    .clone();
                self.panel.devices(&name);
                return;
            }
            Alt => self.player.recover_output(),
            Pick(k) => {
                self.panel.device = Some(k);
                return;
            }
            Apply => {
                let Some(name) = self.panel.device.and_then(|i| self.panel.options.get(i)) else {
                    self.panel.error = tr("出力機器を選んでください。").into();
                    return;
                };
                if *name != self.player.output || self.player.output_failed() {
                    self.player.set_output(name);
                }
            }
            _ => return,
        }
        if self.player.output_failed() {
            self.panel.error = self
                .player
                .output_error
                .clone()
                .unwrap_or_else(|| tr("出力先に接続できませんでした").into())
        } else {
            self.toast = None;
            self.end_panel()
        }
    }
    pub(crate) fn set_background(&mut self, path: std::path::PathBuf) {
        let old = &mut self.store.data.prefs.wallpaper;
        old.path = Some(path);
        self.wall = Default::default();
        self.schedule();
    }
    pub(super) fn settings_slider(&mut self, x: f32) {
        let Some(cmd @ Adjust(i)) = self.panel.slider else {
            return;
        };
        let Some((_, r)) = self.panel.hits.iter().find(|v| v.0 == cmd) else {
            return;
        };
        let (min, max, step, _) = RANGES[i];
        let n = ((x - r[0]) / r[2]).clamp(0., 1.) * ((max - min) / step) as f32;
        self.change_slider(i, min + n.round() as u32 * step)
    }
    fn change_slider(&mut self, i: usize, v: u32) {
        let p = &mut self.store.data.prefs;
        match i {
            0 => p.mini_width = v,
            1 => p.wallpaper.opacity = v as u8,
            2 => p.wallpaper.transparency = v as u8,
            3 => p.wallpaper.blur = v as u8,
            _ => (),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn choice_keys_wrap_inside_group_and_slider_does_not_latch() {
        use KeyCode::*;
        assert!(adjacent(Language(0), -1) == Some(Language(5)));
        assert!(adjacent(Language(5), 1) == Some(Language(0)));
        let mut panel = Panel::new(Settings, vec![]);
        panel.hits = [Section(4), Pick(30), Pick(31), Pick(32), Adjust(1)]
            .map(|cmd| (cmd, [0.; 4]))
            .into();
        panel.cursor = Some(1);
        assert!(panel.key(ArrowLeft, None, false, false) == Some(Pick(32)));
        assert!(panel.key(ArrowRight, None, false, false) == Some(Pick(30)));
        panel.cursor = Some(4);
        assert!(panel.key(ArrowLeft, None, false, false) == Some(Nudge(1, -1)));
        assert!(panel.key(Space, None, false, false).is_none());
        assert!(panel.key(Enter, None, false, false).is_none());
        assert!(panel.key(Tab, None, true, true) == Some(Section(5)));
        assert!(panel.key(Escape, None, false, false) == Some(Close));
    }

    #[test]
    fn settings_fit_smallest_window_and_controls_remain_reachable() {
        let data = crate::paint::system_fonts();
        if data.is_empty() {
            return;
        }
        let mut fonts = crate::paint::Fonts::new(&data);
        let mut store = Store::open(true);
        store.data.prefs.wallpaper.path = Some("壁紙.png".into());
        let player = Player::with_mixer(Err("test".into()));
        let mut panel = Panel::new(Settings, vec![]);
        for scale in [1., 1.25, 1.5] {
            let mut pixels =
                tiny_skia::Pixmap::new((680. * scale) as u32, (600. * scale) as u32).unwrap();
            for tab in 0..6 {
                panel.tab = tab;
                let mut pen = Pen {
                    pix: pixels.as_mut(),
                    fonts: &mut fonts,
                    s: scale,
                };
                super::super::draw(
                    &mut panel,
                    &mut pen,
                    &player,
                    &store,
                    &Timers::default(),
                    crate::updates::Status::Idle,
                    (0., 0.),
                    (680., 600.),
                    scale > 1.,
                );
                assert_eq!(
                    panel
                        .hits
                        .iter()
                        .filter(|v| matches!(v.0, Section(_)))
                        .count(),
                    6
                );
                for &(cmd, [x, y, w, h]) in &panel.hits {
                    assert!(x >= 0. && y >= 0. && x + w <= 680. && y + h <= 600.);
                    assert!(panel.hit((x + w * 0.5, y + h * 0.5)) == Some(cmd));
                }
            }
        }
    }
}
