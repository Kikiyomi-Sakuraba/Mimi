//! Settings and timer controls. Each label is part of its control's hit area.
use super::*;

impl Form<'_, '_, '_> {
    pub(super) fn target(&mut self, command: Cmd, rect: [f32; 4]) -> bool {
        let hovered = self.panel.hit_region(rect);
        let focused = self.panel.cursor == Some(self.panel.hits.len());
        self.panel.hits.push((command, rect));
        hovered || focused
    }

    pub(super) fn external(&mut self, x: f32, y: f32, w: f32, label: &str, cmd: Cmd) {
        let (x, y) = (x + self.origin.0, y + self.origin.1);
        let hot = self.target(cmd, [x, y, w, 34.]);
        self.pen.round(
            x,
            y,
            w,
            34.,
            7.,
            blend(self.bg, self.accent, if hot { 0.22 } else { 0.10 }),
        );
        let left = x + ((w - self.pen.width(label, 13., true) - 20.) * 0.5).max(6.);
        self.pen
            .text(label, left, y + 17., 13., self.accent, true, w - 30.);
        view::Icon::External.draw(self.pen, x + w - (left - x) - 7., y + 17., 15., self.accent);
    }

    pub(super) fn switch(&mut self, x: f32, y: f32, w: f32, label: &str, c: Cmd, on: bool) {
        let (x, y) = (x + self.origin.0, y + self.origin.1);
        let hot = self.target(c, [x, y, w, 34.]);
        let l = x + w - 36.;
        if !label.is_empty() {
            self.pen.text(
                label,
                x,
                y + 17.,
                14.,
                if hot { self.accent } else { self.fg },
                false,
                w - 46.,
            );
        }
        if hot {
            self.pen.round(
                l - 3.,
                y + 4.,
                42.,
                26.,
                13.,
                blend(self.bg, self.accent, 0.26),
            );
        }
        let rail = if on {
            self.accent
        } else {
            blend(self.bg, self.sub, 0.48)
        };
        self.pen.round(l, y + 7., 36., 20., 10., rail);
        self.pen.dot(
            l + if on { 26. } else { 10. },
            y + 17.,
            7.,
            if on && self.bg != 0xffffff {
                self.bg
            } else {
                0xffffff
            },
        );
    }

    pub(super) fn segments(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        items: &[(&str, Cmd)],
        selected: usize,
    ) {
        let (x, y) = (x + self.origin.0, y + self.origin.1);
        self.pen.round(x, y, w, 34., 8., self.key);
        let segment = (w - 4.) / items.len() as f32;
        for (j, &(label, c)) in items.iter().enumerate() {
            let left = x + 2. + segment * j as f32;
            let hot = self.target(c, [left, y, segment, 34.]);
            let active = selected == j;
            if active || hot {
                self.pen.round(
                    left,
                    y + 2.,
                    segment,
                    30.,
                    6.,
                    if hot {
                        self.accent
                    } else {
                        blend(self.key, self.accent, 0.62)
                    },
                );
                self.pen.round(
                    left + 1.,
                    y + 3.,
                    segment - 2.,
                    28.,
                    5.,
                    if active {
                        self.bg
                    } else {
                        blend(self.key, self.accent, 0.12)
                    },
                );
            } else if j > 0 && j - 1 != selected {
                self.pen.rect(left, y + 9., 1., 16., self.line);
            }
            let font = if self.pen.width(label, 13., active) <= segment - 8. {
                13.
            } else if self.pen.width(label, 12., active) <= segment - 6. {
                12.
            } else {
                11.
            };
            self.pen.center(
                label,
                left + segment / 2.,
                y + 17.,
                font,
                if active { self.accent } else { self.fg },
                active,
            );
        }
    }
}
impl Panel {
    fn hit_region(&self, [x, y, w, h]: [f32; 4]) -> bool {
        (x..x + w).contains(&self.point.0) && (y..y + h).contains(&self.point.1)
    }
}
