//! Keep a draft until Apply. Selecting a pane to inspect its color never
//! disconnects it from the base. Only an actual edit or tr("色を指定") does.
use crate::i18n::t as tr;
mod wheel;
use super::*;
use store::palette::{palette, readable};
pub(super) use wheel::Hsv;

const LABELS: [&str; 4] = ["基本色", "ペイン 1", "ペイン 2", "ペイン 3"];
fn center((x, y): (f32, f32)) -> (f32, f32) {
    (x + 151., y + 183.)
}

fn parse_color(text: &str) -> Option<u32> {
    let text = text.trim();
    let hex = text.strip_prefix('#').unwrap_or(text);
    if hex.len() != 6 || !hex.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(hex, 16).ok()
}

impl Panel {
    pub(super) fn manual_color(&mut self) {
        if self.page == Some(Colors) && (1..4).contains(&self.focus) {
            self.auto_colors[self.focus - 1] = false;
        }
    }

    fn color_values(&self) -> Result<[u32; 4], usize> {
        let read = |i: usize| parse_color(&self.fields[i]).ok_or(i);
        let seed = read(0)?;
        let mut manual = [None; 3];
        for (i, c) in manual.iter_mut().enumerate() {
            if !self.auto_colors[i] {
                *c = Some(read(i + 1)?);
            }
        }
        Ok(palette(seed, manual))
    }

    // Preview the draft behind the dialog without writing to preferences.
    pub(crate) fn display_palette(&self, prefs: &store::Preferences, light: bool) -> [u32; 4] {
        let draft = if self.page == Some(Colors) {
            self.color_values().ok()
        } else {
            None
        };
        draft
            .unwrap_or_else(|| prefs.raw_palette())
            .map(|c| readable(c, light))
    }

    fn sync_colors(&mut self) {
        if let Ok(values) = self.color_values() {
            for (i, auto) in self.auto_colors.into_iter().enumerate() {
                if auto && parse_color(&self.fields[i + 1]) != Some(values[i + 1]) {
                    self.set(i + 1, format!("#{:06X}", values[i + 1]));
                }
            }
        }
        for (shade, field) in self.shades.iter_mut().zip(&self.fields) {
            if let Some(rgb) = parse_color(field) {
                shade.sync(rgb);
            }
        }
    }

    fn wheel_point(&self, (x, y): (f32, f32)) -> (f32, f32) {
        let (cx, cy) = center(self.anchor);
        (x - cx, y - cy)
    }

    pub(super) fn color_hit(&self, at: (f32, f32)) -> Option<Cmd> {
        wheel::hit(self.wheel_point(at))
    }

    pub(super) fn drag_color(&mut self, cmd: Cmd, at: (f32, f32)) {
        let point = self.wheel_point(at);
        let i = self.focus;
        self.shades[i].drag(cmd, point);
        let rgb = self.shades[i].rgb();
        self.manual_color();
        self.set(i, format!("#{rgb:06X}"));
        self.error.clear();
    }
}

pub(super) fn draw(f: &mut Form<'_, '_, '_>, w: f32, h: f32) {
    f.panel.sync_colors();
    let (x, y) = f.origin;
    let focus = f.panel.focus;
    wheel::draw(f.pen, center(f.origin), f.panel.shades[focus]);
    f.text(37., 337., 13., tr("カラーコード"), true, 94.);
    f.field(132., 319., 134., focus, "#RRGGBB");

    for (i, name) in LABELS.iter().enumerate() {
        let mid = 91. + i as f32 * 61.;
        let bounds = [x + 294., y + mid - 26., w - 316., 52.];
        let hot = f.target(Pick(i), bounds);
        let active = i == focus;
        if active || hot {
            let [l, t, width, height] = bounds;
            f.pen.round(
                l,
                t,
                width,
                height,
                10.,
                if active { f.accent } else { f.key },
            );
            f.pen.round(
                l + 1.,
                t + 1.,
                width - 2.,
                height - 2.,
                9.,
                if active {
                    blend(f.bg, f.accent, 0.09)
                } else {
                    f.key
                },
            );
        }
        f.pen.dot(x + 320., y + mid, 14., f.line);
        f.pen.dot(x + 320., y + mid, 13., f.panel.shades[i].rgb());
        f.text(347., mid, 14., tr(name), false, 71.);
        if i == 0 {
            f.text(434., mid, 13., tr("共通の操作ボタンの色"), true, 174.);
        } else {
            f.segments(
                425.,
                mid - 17.,
                189.,
                &[
                    (
                        if i == 1 {
                            tr("基本色を使う")
                        } else {
                            tr("おまかせ")
                        },
                        Section(i * 2),
                    ),
                    (tr("色を指定"), Section(i * 2 + 1)),
                ],
                usize::from(!f.panel.auto_colors[i - 1]),
            );
        }
    }
    f.text(
        298.,
        326.,
        12.,
        tr("外側の円で色相を選びます。"),
        true,
        w - 316.,
    );
    f.text(
        298.,
        347.,
        12.,
        tr("内側は右ほど鮮やかに、上ほど明るくなります。"),
        true,
        w - 316.,
    );
    f.button(23., h - 54., 144., tr("配色をリセット"), Alt, false);
    f.footer(w, h, tr("適用"));
}

impl App<'_> {
    pub(super) fn color_action(&mut self, c: Cmd) {
        self.panel.sync_colors();
        match c {
            Pick(i) => self.panel.focus(i),
            Section(k @ 2..=7) => {
                let i = k / 2;
                self.panel.auto_colors[i - 1] = k % 2 == 0;
                self.panel.focus(i);
            }
            Alt => {
                self.panel.auto_colors = [true; 3];
                self.panel.set(0, format!("#{:06X}", store::DARK[0]));
                self.panel.sync_colors();
                self.panel.focus(0);
            }
            Apply => {
                let [base, a, b, d] = match self.panel.color_values() {
                    Ok(values) => values,
                    Err(i) => {
                        self.panel.focus(i);
                        self.panel.error = trf!(
                            "{}のカラーコードを #RRGGBB の形式で指定してください。",
                            tr(LABELS[i])
                        );
                        return;
                    }
                };
                let p = &mut self.store.data.prefs;
                p.base_color = Some(base);
                p.custom = base != store::DARK[0] || self.panel.auto_colors.contains(&false);
                p.auto = Some(self.panel.auto_colors);
                p.colors = [a, b, d];
                self.end_panel()
            }
            _ => (),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn editing_one_field_does_not_unlink_other_panes() {
        let mut p = Panel::new(Colors, vec!["#ffffff".into(); 4]);
        p.auto_colors = [true; 3];
        p.sync_colors();
        p.focus(2);
        p.enter("#122334");
        p.focus(0);
        p.enter("ff0000");
        p.sync_colors();
        assert_eq!(p.auto_colors, [true, false, true]);
        assert_eq!(
            p.color_values().unwrap()[..3],
            [0xff0000, 0xff0000, 0x122334]
        );
        p.enter("x");
        assert!(p.color_values().is_err());
    }

    #[test]
    fn preview_follows_the_base_but_does_not_write_preferences() {
        let prefs = store::Preferences::default();
        let original = prefs.raw_palette();
        let mut p = Panel::new(Colors, original.map(|rgb| format!("#{rgb:06X}")).into());
        p.auto_colors = prefs.auto_colors();
        p.anchor = (17., 79.);
        let (x, y) = center(p.anchor);
        p.sync_colors();
        p.drag_color(Hue, (x, y + 110.));
        p.drag_color(Shade, (x + 80., y - 80.));
        p.sync_colors();
        assert_eq!(&p.color_values().unwrap()[..2], &[0xffff, 0xffff]);
        assert_eq!(p.fields[1], "#00FFFF");
        assert_eq!(p.display_palette(&prefs, false)[1], 0xffff);
        p.key(KeyCode::ArrowUp, None, false, false);
        assert_eq!(p.focus, 3);
        p.drag_color(Shade, (x, y + 80.));
        p.sync_colors();
        assert_eq!(p.auto_colors, [true, true, false]);
        assert_eq!(p.color_values().unwrap()[3], 0);
        assert_eq!(prefs.raw_palette(), original);
        p.enter("oops");
        assert_eq!(p.color_values(), Err(3));
        p.auto_colors[2] = true;
        p.sync_colors();
        assert!(parse_color(&p.fields[3]).is_some());
    }

    #[test]
    fn wheel_and_controls_fit_small_windows_at_fractional_dpi() {
        let data = crate::paint::system_fonts();
        if data.is_empty() {
            return;
        }
        let mut fonts = crate::paint::Fonts::new(&data);
        let store = Store::open(true);
        let player = Player::with_mixer(Err("test".into()));
        let mut panel = Panel::new(Colors, vec!["#00ff00".into(); 4]);
        for scale in [1., 1.25, 1.5, 2.] {
            let mut pixels =
                tiny_skia::Pixmap::new((680. * scale) as u32, (600. * scale) as u32).unwrap();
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
            let (cx, cy) = center(panel.anchor);
            assert!(panel.hit((cx, cy)) == Some(Shade));
            assert!(panel.hit((cx, cy - 110.)) == Some(Hue));
            // Device pixel at the top of the ring must be red, not blue.
            let red = pixels
                .pixel((cx * scale) as u32, ((cy - 110.) * scale) as u32)
                .unwrap();
            assert!(red.blue() > 250 && red.red() < 5 && red.green() < 5);
            for &(cmd, [x, y, w, h]) in &panel.hits {
                assert!(x >= 0. && y >= 0. && x + w <= 680. && y + h <= 600.);
                assert!(panel.hit((x + 12., y + h / 2.)) == Some(cmd));
            }
        }
    }
}
