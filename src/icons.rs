//! Mimi's controls in a 24-unit coordinate system. Paths scale with the
//! window and DPI, without maintaining an atlas of rasterized icons.
use crate::paint::{Ink, Pen};
use tiny_skia::PathBuilder;

#[derive(Clone, Copy)]
pub(crate) enum Icon {
    Play,
    Pause,
    Group,
    Previous,
    Next,
    Back,
    Forward,
    Shuffle,
    LoopForward,
    LoopBack,
    Speaker,
    Muted,
    Swap,
    Mono,
    Eq(bool),
    Down,
    Up,
    Save,
    Folder,
    Browser,
    External,
    Add,
    Trash,
    Edit,
    List,
    Drop,
    Close,
    Mini,
    Expand,
    Help,
    Info,
    Settings,
    Palette,
    Image,
    Layers,
    Moon,
    Alarm,
    Check,
    Reset,
    Layout(usize),
}

struct Shape {
    path: PathBuilder,
    x: f32,
    y: f32,
    dx: f32,
    dy: f32,
}
impl Shape {
    fn x(&self, x: f32) -> f32 {
        self.x + (x - 12.) * self.dx
    }
    fn y(&self, y: f32) -> f32 {
        self.y + (y - 12.) * self.dy
    }
    fn line(&mut self, points: &[u8]) {
        self.path
            .move_to(self.x(points[0] as f32), self.y(points[1] as f32));
        for p in points[2..].chunks_exact(2) {
            self.path.line_to(self.x(p[0] as f32), self.y(p[1] as f32));
        }
    }
    fn quad(&mut self, u: f32, v: f32, x: f32, y: f32) {
        self.path
            .quad_to(self.x(u), self.y(v), self.x(x), self.y(y));
    }
    fn ring(&mut self, x: f32, y: f32, r: f32) {
        self.path
            .push_circle(self.x(x), self.y(y), r * self.dy.abs());
    }
}

impl Icon {
    pub(crate) fn draw(self, pen: &mut Pen, x: f32, y: f32, size: f32, ink: Ink) {
        use Icon::*;
        let u = size / 24.;
        let mut g = Shape {
            path: PathBuilder::new(),
            x,
            y,
            dx: if matches!(self, Forward | Next) {
                -u
            } else {
                u
            },
            dy: if matches!(self, Up) { -u } else { u },
        };
        match self {
            Play => pen.poly(
                &[
                    (x - 6. * u, y - 8.5 * u),
                    (x + 9. * u, y),
                    (x - 6. * u, y + 8.5 * u),
                ],
                ink,
            ),
            Pause => {
                for i in [-4., 4.] {
                    pen.round(x + (i - 2.8) * u, y - 8. * u, 5.6 * u, 16. * u, u, ink);
                }
            }
            Group => {
                g.line(&[4, 5, 14, 12, 4, 19, 4, 5]);
                g.line(&[16, 5, 22, 12, 16, 19]);
            }
            Previous | Next => {
                pen.round(g.x(6.) - 1.8 * u, g.y(4.), 3.6 * u, 16. * u, u * 0.8, ink);
                pen.poly(
                    &[(g.x(20.), g.y(4.)), (g.x(6.), y), (g.x(20.), g.y(20.))],
                    ink,
                );
            }
            Back | Forward | Reset => {
                g.line(&[5, 4, 5, 9, 10, 9]);
                g.line(&[5, 9]);
                g.path
                    .cubic_to(g.x(9.), g.y(1.), g.x(20.), g.y(4.), g.x(20.), g.y(13.));
                g.path
                    .cubic_to(g.x(20.), g.y(22.5), g.x(6.), g.y(24.), g.x(4.), g.y(15.));
                if !matches!(self, Reset) {
                    pen.center("10", x, y + 1.2 * u, 9. * u, ink, false);
                }
            }
            Shuffle => {
                g.line(&[3, 6, 5, 6]);
                g.path
                    .cubic_to(g.x(12.), g.y(6.), g.x(12.), g.y(18.), g.x(19.), g.y(18.));
                g.line(&[19, 18, 21, 18]);
                g.line(&[18, 15, 21, 18, 18, 21]);
                g.line(&[3, 18]);
                g.quad(7., 18., 9., 15.);
                g.line(&[15, 8]);
                g.quad(17., 6., 21., 6.);
                g.line(&[18, 3, 21, 6, 18, 9]);
            }
            LoopForward => {
                g.line(&[3, 11, 3, 9]);
                g.quad(3., 5., 7., 5.);
                g.line(&[7, 5, 20, 5]);
                g.line(&[17, 2, 20, 5, 17, 8]);
            }
            LoopBack => {
                g.line(&[21, 13, 21, 15]);
                g.quad(21., 19., 17., 19.);
                g.line(&[17, 19, 4, 19]);
                g.line(&[7, 16, 4, 19, 7, 22]);
            }
            Speaker | Muted => {
                g.line(&[3, 9, 7, 9, 12, 4, 12, 20, 7, 15, 3, 15, 3, 9]);
                if matches!(self, Muted) {
                    g.line(&[16, 9, 22, 15]);
                    g.line(&[16, 15, 22, 9]);
                } else {
                    g.line(&[16, 8]);
                    g.quad(20., 12., 16., 16.);
                    g.line(&[19, 5]);
                    g.quad(26., 12., 19., 19.);
                }
            }
            Swap => {
                g.line(&[2, 8, 21, 8, 17, 4]);
                g.line(&[21, 16, 2, 16, 6, 20]);
            }
            Mono => {
                g.ring(9., 12., 6.);
                g.ring(15., 12., 6.);
            }
            Eq(_) => {
                for (a, b) in [(4, 14), (12, 10), (20, 16)] {
                    g.line(&[a, 4, a, b - 2]);
                    g.line(&[a, b + 2, a, 20]);
                    g.line(&[a - 3, b, a + 3, b]);
                }
            }
            Down | Up => g.line(&[5, 9, 12, 16, 19, 9]),
            Save => {
                g.line(&[3, 3, 17, 3, 21, 7, 21, 21, 3, 21, 3, 3]);
                g.line(&[8, 3, 8, 9, 16, 9, 16, 3]);
                g.line(&[7, 21, 7, 13, 17, 13, 17, 21]);
            }
            Folder => {
                g.line(&[2, 6]);
                g.quad(2., 4., 4., 4.);
                g.line(&[4, 4, 9, 4, 11, 7, 20, 7]);
                g.quad(22., 7., 22., 9.);
                g.line(&[22, 9, 22, 18]);
                g.quad(22., 20., 20., 20.);
                g.line(&[20, 20, 4, 20]);
                g.quad(2., 20., 2., 18.);
                g.line(&[2, 18, 2, 6]);
                g.line(&[3, 10, 21, 10]);
            }
            External => {
                g.line(&[5, 19, 19, 5]);
                g.line(&[7, 5, 19, 5, 19, 17]);
            }
            Browser => {
                g.line(&[3, 4, 21, 4, 21, 20, 3, 20, 3, 4]);
                g.line(&[3, 9, 21, 9]);
                for i in [6., 9.] {
                    pen.dot(g.x(i), g.y(6.5), u * 0.9, ink);
                }
            }
            Add => {
                g.line(&[5, 12, 19, 12]);
                g.line(&[12, 5, 12, 19]);
            }
            Trash => {
                g.line(&[3, 6, 21, 6]);
                g.line(&[9, 3, 15, 3]);
                g.line(&[6, 6, 7, 21, 17, 21, 18, 6]);
                g.line(&[10, 10, 10, 17]);
                g.line(&[14, 10, 14, 17]);
            }
            Edit => {
                g.line(&[4, 15, 16, 3]);
                g.quad(17.5, 1.5, 19., 3.);
                g.line(&[19, 3, 21, 5]);
                g.quad(22.5, 6.5, 21., 8.);
                g.line(&[21, 8, 9, 20, 3, 21, 4, 15, 9, 20]);
                g.line(&[14, 5, 19, 10]);
            }
            List => {
                for b in [6, 12, 18] {
                    g.line(&[3, b, 4, b]);
                    g.line(&[8, b, 21, b]);
                }
            }
            Drop => {
                g.line(&[12, 16, 12, 3]);
                g.line(&[7, 8, 12, 3, 17, 8]);
                g.line(&[3, 15, 3, 20, 21, 20, 21, 15]);
            }
            Close => {
                g.line(&[6, 6, 18, 18]);
                g.line(&[18, 6, 6, 18]);
            }
            Mini => {
                g.line(&[2, 4, 22, 4, 22, 20, 2, 20, 2, 4]);
                g.line(&[12, 12, 19, 12, 19, 17, 12, 17, 12, 12]);
            }
            Expand => {
                g.line(&[3, 10, 3, 4, 9, 4]);
                g.line(&[21, 14, 21, 20, 15, 20]);
                g.line(&[3, 4, 9, 10]);
                g.line(&[21, 20, 15, 14]);
            }
            Info => {
                g.ring(12., 12., 10.);
                g.line(&[12, 11, 12, 17]);
                pen.dot(x, g.y(7.), 1.25 * u, ink);
            }
            Help => {
                g.ring(12., 12., 10.);
                g.line(&[9, 9]);
                g.quad(9.5, 5.5, 12.5, 6.3);
                g.quad(16.8, 7.5, 13.7, 11.2);
                g.quad(12., 12.5, 12., 14.);
                pen.dot(x, g.y(17.3), 1.1 * u, ink);
            }
            Settings => {
                g.ring(12., 12., 4.);
                g.line(&[
                    10, 2, 14, 2, 15, 5, 17, 6, 19, 4, 21, 7, 20, 9, 21, 11, 23, 11, 23, 14, 20,
                    15, 19, 17, 20, 19, 18, 21, 16, 20, 14, 21, 14, 23, 10, 23, 10, 21, 8, 20, 6,
                    21, 4, 18, 5, 16, 4, 14, 1, 14, 1, 11, 4, 10, 5, 8, 3, 6, 6, 4, 8, 5, 10, 4,
                    10, 2,
                ]);
            }
            Palette => {
                g.line(&[12, 2]);
                g.path
                    .cubic_to(g.x(6.), g.y(2.), g.x(2.), g.y(6.), g.x(2.), g.y(12.));
                g.path
                    .cubic_to(g.x(2.), g.y(18.), g.x(7.), g.y(22.), g.x(12.), g.y(22.));
                g.quad(16., 22., 14., 18.5);
                g.quad(12., 15., 16., 15.);
                g.path
                    .cubic_to(g.x(20.), g.y(15.), g.x(22.), g.y(14.), g.x(22.), g.y(11.));
                g.path
                    .cubic_to(g.x(22.), g.y(6.), g.x(17.), g.y(2.), g.x(12.), g.y(2.));
                for (px, py) in [(6., 13.), (8., 8.), (13., 6.), (18., 9.)] {
                    pen.dot(g.x(px), g.y(py), u * 1.4, ink);
                }
            }
            Image => {
                g.line(&[3, 4, 21, 4, 21, 20, 3, 20, 3, 4]);
                g.ring(8., 9., 1.6);
                g.line(&[4, 19, 9, 14, 12, 17, 17, 11, 21, 15]);
            }
            Layers => {
                g.line(&[2, 8, 12, 3, 22, 8, 12, 13, 2, 8]);
                g.line(&[2, 12, 12, 17, 22, 12]);
                g.line(&[2, 16, 12, 21, 22, 16]);
            }
            Moon => {
                g.line(&[20, 14]);
                g.path
                    .cubic_to(g.x(18.), g.y(24.), g.x(2.), g.y(22.), g.x(2.), g.y(12.));
                g.quad(2., 5., 10., 3.);
                g.path
                    .cubic_to(g.x(6.), g.y(10.), g.x(13.), g.y(18.), g.x(20.), g.y(14.));
            }
            Alarm => {
                g.ring(12., 13., 8.);
                g.line(&[12, 8, 12, 13, 15, 15]);
                g.line(&[5, 19, 4, 21]);
                g.line(&[19, 19, 20, 21]);
                g.line(&[2, 6, 6, 2]);
                g.line(&[18, 2, 22, 6]);
            }
            Check => g.line(&[4, 12, 9, 17, 20, 6]),
            Layout(n) => {
                let a = 22. / n as f32;
                for j in 0..n {
                    let left = 2. + j as f32 * a;
                    let right = left + a - 2.;
                    g.path.move_to(g.x(left), g.y(5.));
                    g.quad(left, 4., left + 1., 4.);
                    g.path.line_to(g.x(right - 1.), g.y(4.));
                    g.quad(right, 4., right, 5.);
                    g.path.line_to(g.x(right), g.y(19.));
                    g.quad(right, 20., right - 1., 20.);
                    g.path.line_to(g.x(left + 1.), g.y(20.));
                    g.quad(left, 20., left, 19.);
                    g.path.close();
                }
            }
        }
        pen.stroke(
            g.path,
            if matches!(self, Forward | Back) {
                1.45 * u
            } else {
                1.7 * u
            },
            ink,
        );
    }
}
