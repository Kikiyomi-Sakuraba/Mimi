//! Hue and saturation/value share one coordinate system for paint and input.
//! Keep HSV while dragging. Rounding through RGB loses hue on grey and both
//! hue and saturation at black.
use super::{Cmd, Hue, Pen, Shade};
use std::f32::consts::TAU;

const RADIUS: f32 = 118.;
const BAND: f32 = 21.;
const HALF: f32 = 62.;

#[derive(Clone, Copy, Default, Debug)]
pub(in crate::dialogs) struct Hsv {
    hue: f32, // turns, clockwise from the top
    saturation: f32,
    value: f32,
}

fn spectrum(hue: f32) -> [f32; 3] {
    [0., 4., 2.].map(|offset| (((6. * hue + offset) % 6. - 3.).abs() - 1.).clamp(0., 1.))
}

impl Hsv {
    pub(super) fn sync(&mut self, rgb: u32) {
        if self.rgb() == rgb {
            return;
        }
        let [r, g, b] = [16, 8, 0].map(|n| ((rgb >> n) & 255u32) as f32 / 255.);
        let max = r.max(g).max(b);
        let delta = max - r.min(g).min(b);
        self.value = max;
        if max > 0. {
            self.saturation = delta / max;
        }
        if delta > 0. {
            let turn = if r == max {
                (g - b) / delta
            } else if g == max {
                2. + (b - r) / delta
            } else {
                4. + (r - g) / delta
            };
            self.hue = turn.rem_euclid(6.) / 6.;
        }
    }

    pub(super) fn rgb(self) -> u32 {
        spectrum(self.hue).into_iter().fold(0, |rgb, c| {
            let v = self.value * (1. - self.saturation * (1. - c));
            (rgb << 8) | (v * 255.).round() as u32
        })
    }

    pub(super) fn drag(&mut self, cmd: Cmd, (x, y): (f32, f32)) {
        match cmd {
            Hue if x != 0. || y != 0. => self.hue = angle(x, y),
            Shade => {
                self.saturation = (0.5 + x / (2. * HALF)).clamp(0., 1.);
                self.value = (0.5 - y / (2. * HALF)).clamp(0., 1.);
            }
            _ => (),
        }
    }
}

fn angle(x: f32, y: f32) -> f32 {
    x.atan2(-y).rem_euclid(TAU) / TAU
}

pub(super) fn hit((x, y): (f32, f32)) -> Option<Cmd> {
    if x.abs().max(y.abs()) <= HALF + 4. {
        Some(Shade)
    } else if (RADIUS - BAND - 3. ..=RADIUS + 3.).contains(&x.hypot(y)) {
        Some(Hue)
    } else {
        None
    }
}

fn marker(pen: &mut Pen, x: f32, y: f32, rgb: u32) {
    pen.dot(x, y, 8., 0x242332);
    pen.dot(x, y, 7., 0xffffff);
    pen.dot(x, y, 5., rgb);
}

pub(super) fn draw(pen: &mut Pen, (cx, cy): (f32, f32), color: Hsv) {
    // Sample at device pixel centers. Only the one-pixel edge of the ring
    // needs blending. Pixels in the window buffer are in BGR order.
    let s = pen.s;
    let stride = pen.pix.width() as usize * 4;
    let pixels = pen.pix.data_mut();
    let [red, green, blue] = spectrum(color.hue);
    let extent = RADIUS + 1. / s;
    let left = ((cx - extent) * s) as usize;
    let right = (((cx + extent) * s).ceil() as usize).min(stride / 4);
    let top = ((cy - extent) * s) as usize;
    let bottom = (((cy + extent) * s).ceil() as usize).min(pixels.len() / stride);
    for row in top..bottom {
        let y = (row as f32 + 0.5) / s - cy;
        for col in left..right {
            let x = (col as f32 + 0.5) / s - cx;
            let start = row * stride + col * 4;
            let px = &mut pixels[start..start + 3];
            if x.abs().max(y.abs()) <= HALF {
                let sat = 0.5 + x / (2. * HALF);
                let value = 0.5 - y / (2. * HALF);
                for (out, channel) in px.iter_mut().zip([blue, green, red]) {
                    *out = (255. * value * (1. - sat * (1. - channel))).round() as u8;
                }
            } else {
                let radius = (x * x + y * y).sqrt();
                let edge = (RADIUS - radius).min(radius - (RADIUS - BAND));
                let alpha = (0.5 + edge * s).clamp(0., 1.);
                if alpha > 0. {
                    for (out, c) in px.iter_mut().zip(spectrum(angle(x, y)).into_iter().rev()) {
                        *out = (*out as f32 * (1. - alpha) + 255. * c * alpha).round() as u8;
                    }
                }
            }
        }
    }
    let (sin, cos) = (color.hue * TAU).sin_cos();
    let r = RADIUS - BAND / 2.;
    let pure = Hsv {
        hue: color.hue,
        saturation: 1.,
        value: 1.,
    };
    marker(pen, cx + r * sin, cy - r * cos, pure.rgb());
    marker(
        pen,
        cx + (2. * color.saturation - 1.) * HALF,
        cy + (1. - 2. * color.value) * HALF,
        color.rgb(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip_srgb() {
        let mut color = Hsv::default();
        for rgb in (0..=0xffffff).step_by(239) {
            color.sync(rgb);
            assert_eq!(color.rgb(), rgb);
        }
    }
    #[test]
    fn shade_drag_clamps_and_remembers_hue_on_grey_and_black() {
        let mut c = Hsv::default();
        c.sync(0x00ff00);
        c.drag(Shade, (120., 120.));
        assert_eq!(c.rgb(), 0);
        c.sync(0);
        c.drag(Shade, (-90., -90.));
        assert_eq!(c.rgb(), 0xffffff);
        c.sync(0xffffff);
        c.drag(Shade, (HALF, -HALF));
        assert_eq!(c.rgb(), 0x00ff00);
        c.drag(Hue, (0., -110.));
        assert_eq!(c.rgb(), 0xff0000);
        c.drag(Hue, (0., 110.));
        assert_eq!(c.rgb(), 0x00ffff);
    }
    #[test]
    fn hit_regions_do_not_overlap() {
        assert!(hit((0., 0.)) == Some(Shade));
        assert!(hit((HALF, HALF)) == Some(Shade));
        assert!(hit((0., 80.)).is_none());
        assert!(hit((RADIUS, 0.)) == Some(Hue));
        assert!(hit((105., 105.)).is_none());
    }
}
