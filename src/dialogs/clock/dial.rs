use super::*;
use std::f32::consts::TAU;
pub(super) type Pt = (f32, f32);
#[derive(Clone, Copy, Default)]
pub(super) struct Dial {
    pub x: f32,
    pub y: f32,
    pub s: f32,
}
impl Dial {
    pub fn pos(self, pt: Pt) -> Pt {
        ((pt.0 - self.x) / self.s, (pt.1 - self.y) / self.s)
    }
    pub fn to_screen(self, pt: Pt) -> Pt {
        (self.x + self.s * pt.0, self.y + self.s * pt.1)
    }
    pub fn point(self, a: f32, r: f32) -> Pt {
        self.to_screen((r * a.sin(), -r * a.cos()))
    }
}
pub(super) fn period(o: Choices) -> f32 {
    if o.half || o.relative {
        720.
    } else {
        1440.
    }
}
fn offset(o: Choices) -> f32 {
    if period(o) == 1440. && !o.midnight_top {
        0.5
    } else {
        0.
    }
}
pub(super) fn angle(o: Choices, n: u16) -> f32 {
    TAU * (n as f32 / period(o) + offset(o))
}
pub(super) fn delta(a: f32, b: f32) -> f32 {
    (a - b).sin().atan2((a - b).cos())
}
pub(super) fn from_angle(o: Choices, a: f32, step: f32) -> u16 {
    let len = period(o);
    let value = (((a / TAU - offset(o)).rem_euclid(1.) * len / step).round() * step) as u16;
    if o.relative {
        if value == 0 {
            step as u16
        } else {
            value
        }
    } else {
        value % (len as u16)
            + if o.half && o.value(TIME) >= 720 {
                720
            } else {
                0
            }
    }
}
pub(super) fn nearest(o: Choices, pt: Pt) -> Option<usize> {
    let a = pt.0.atan2(-pt.1);
    let kind = o.kind(true);
    let mut best = None;
    let mut threshold = 0.073;
    for (i, n) in o.values[kind].iter().enumerate() {
        let dist = delta(angle(o, *n), a).abs();
        if dist < threshold || (dist == threshold && o.indices[kind] == i) {
            threshold = dist;
            best = Some(i);
        }
    }
    best
}

#[derive(Clone, Copy, Default, Debug)]
struct Label {
    x: f32,
    y: f32,
    h: f32,
}
fn labels(o: Choices) -> [Label; 5] {
    let mut items = o.values[o.kind(true)].map(|v| {
        let a = angle(o, v);
        Label {
            x: 196. * a.sin(),
            y: -196. * a.cos(),
            h: if o.relative && v >= 60 && v % 60 != 0 {
                22.
            } else {
                17.
            },
        }
    });
    // Sort each side of the dial by height. Disjoint stacks
    // reserve a separate target even for five identical timestamps.
    for right in [false, true] {
        let mut ids: Vec<_> = (0..5)
            .filter(|&i| (items[i].x >= -0.001) == right)
            .collect();
        ids.sort_by(|a, b| items[*a].y.total_cmp(&items[*b].y));
        // Pool adjacent labels whose natural positions would overlap.
        // Each stack stays centred on the corresponding group of hands.
        let mut stack: Vec<(usize, f32, usize)> = Vec::new();
        let mut offsets = [0.; 5];
        let mut offset = 0.;
        for (index, &i) in ids.iter().enumerate() {
            offset += items[i].h;
            offsets[i] = offset;
            let mut group = (index, items[i].y - offset, 1);
            while let Some(&(first, base, count)) = stack.last() {
                if base <= group.1 {
                    break;
                }
                stack.pop();
                group = (
                    first,
                    (base * count as f32 + group.1 * group.2 as f32) / (count + group.2) as f32,
                    count + group.2,
                );
            }
            stack.push(group);
            offset += items[i].h + 6.;
        }
        for (first, base, count) in stack {
            for &i in &ids[first..first + count] {
                items[i].y = base.clamp(-221., 227. - offset) + offsets[i]
            }
        }
        for &i in &ids {
            let p = &mut items[i];
            let gap = (172f32.powi(2) - (p.y.abs() - p.h).max(0.).powi(2))
                .max(0.)
                .sqrt();
            let x = (gap + 38.).max(p.x.abs() + 18.).min(210.);
            p.x = if right { x } else { -x };
        }
    }
    items
}

fn tone(o: Choices, n: u16, accent: u32) -> u32 {
    if !o.half || o.relative {
        return accent;
    }
    // Color follows the actual time even for a hand from the other half-day.
    // Dusk and dawn use the same intermediate hue as the rim.
    let light = (1. - (n as f32 - 720.).abs() / 720.) * 2.;
    if light <= 1. {
        blend(0xa6b9ff, 0xc0a8ff, light)
    } else {
        blend(0xc0a8ff, 0xffc38f, light - 1.)
    }
}
pub(super) fn draw(f: &mut Form, geom: Dial) {
    let o = f.panel.clock.choices;
    let kind = o.kind(true);
    let active = o.indices[kind];
    let vals = o.values[kind];
    let c = tone(o, vals[active], f.accent);
    let Dial { x, y, s } = geom;
    f.panel.clock.dial = Some(geom);
    scenery::face(f.pen, geom, o);
    let hours = period(o) as u16 / 60;
    for i in 0..hours * 6 {
        let a = angle(o, i * 10);
        let major = i % 6 == 0;
        let (r, tint) = if major {
            (142., 0xe5def8)
        } else if i % 3 == 0 {
            (147., 0xa6a6bf)
        } else {
            (150., 0x88869f)
        };
        f.pen.line(
            &[geom.point(a, r), geom.point(a, 154.)],
            if major { 1.6 * s } else { s },
            tint,
        );
        if major && (hours == 12 || i % 12 == 0) {
            let h = i / 6;
            let label = if o.relative {
                if h == 0 {
                    format!("0{}", tr("分"))
                } else {
                    format!("{}{}", h, tr("時間"))
                }
            } else if o.half && h == 0 {
                "12".into()
            } else {
                h.to_string()
            };
            let (u, v) = geom.point(a, 125.);
            let sz = if o.relative { 13. } else { 16. };
            fit(
                f.pen,
                &label,
                (u, v),
                sz * s,
                if o.relative { 42. * s } else { 30. * s },
                if h % 3 == 0 { 0xffffff } else { 0xd0cfe6 },
                h % 3 == 0,
            );
        }
    }
    let tags = labels(o);
    for i in (0..5)
        .filter(|i| *i != active)
        .chain(std::iter::once(active))
    {
        let a = angle(o, vals[i]);
        let point = geom.point(a, 154.);
        let color = if i == active {
            c
        } else {
            blend(0x272944, tone(o, vals[i], 0xcbd0ed), 0.71)
        };
        let start = geom.point(a, if o.relative && i != active { 74. } else { 0. });
        let width = s * if active == i { 3.6 } else { 2. };
        if (6. * a).sin().abs() < if o.relative { 0.95 } else { 0.63 } {
            f.pen.line(
                &[start, geom.point(a, if o.relative { 100. } else { 109. })],
                width,
                color,
            );
            f.pen.line(
                &[geom.point(a, if o.relative { 145. } else { 140. }), point],
                width,
                color,
            );
        } else {
            f.pen.line(&[start, point], width, color);
        }
        f.pen.line(
            &[point, geom.to_screen((tags[i].x, tags[i].y))],
            1.3 * s,
            color,
        );
        if i == active {
            f.pen.dot(point.0, point.1, 10. * s, 0xffffff);
            f.pen.dot(point.0, point.1, 8. * s, c);
        } else {
            f.pen.dot(point.0, point.1, 7. * s, color);
            f.pen.dot(point.0, point.1, 5. * s, 0x222538);
        }
    }
    f.pen
        .dot(x, y, if o.relative { 21. * s } else { 11. * s }, 0xa5b0cc);
    f.pen
        .dot(x, y, if o.relative { 19.5 * s } else { 9.5 * s }, 0x202438);
    if o.relative {
        let path = [
            (-6., -9.),
            (6., -9.),
            (6., -6.),
            (-6., 6.),
            (-6., 9.),
            (6., 9.),
            (6., 6.),
            (-6., -6.),
            (-6., -9.),
        ]
        .map(|p| geom.to_screen(p));
        f.pen.line(&path, 1.6 * s, 0xc1e2fc);
    } else {
        f.pen.dot(x, y, 5. * s, c);
    }
    let captions = PresetLabels::new(f.pen, kind, vals, 66. * s, 15.5 * s, true);
    for (i, p) in tags.iter().enumerate() {
        let (u, v) = geom.to_screen((p.x, p.y));
        let w = 72. * s;
        let h = 2. * p.h * s;
        let hot = f.target(Cmd::Hand(i), [u - w * 0.5, v - h * 0.5, w, h]);
        let color = tone(o, vals[i], f.accent);
        let on = active == i;
        let bg = if on { color } else { f.key };
        let fg = if on {
            contrast(color)
        } else if o.half && !o.relative {
            blend(color, f.fg, if f.bg == 0xffffff { 0.55 } else { 0. })
        } else {
            f.fg
        };
        f.pen.round(
            u - w / 2.,
            v - h / 2.,
            w,
            h,
            8. * s,
            if hot || on { color } else { f.line },
        );
        f.pen
            .round(u - w / 2. + 1., v - h / 2. + 1., w - 2., h - 2., 7. * s, bg);
        captions.draw(f.pen, i, u, v, fg);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn five_coincident_handles_stay_clear() {
        for kind in [TIME, 2] {
            let mut o = Choices {
                relative: kind == 2,
                ..Default::default()
            };
            for n in Choices::limits(kind) {
                o.values[kind] = [n; 5];
                let tags = labels(o);
                for (i, a) in tags.iter().enumerate() {
                    assert!(a.y.abs() + a.h <= 222. && a.x.abs() <= 210.);
                    assert!((a.x.abs() - 36.).hypot((a.y.abs() - a.h).max(0.)) >= 171.9);
                    for b in &tags[..i] {
                        assert!((a.y - b.y).abs() >= a.h + b.h + 5.9);
                    }
                }
            }
        }
    }
    #[test]
    fn half_day_colors_follow_sunlight_in_both_halves() {
        let mut clock = Choices {
            half: true,
            ..Default::default()
        };
        assert_eq!(tone(clock, 0, 0), 0xa6b9ff);
        assert_eq!(tone(clock, 720, 0), 0xffc38f);
        assert_eq!(tone(clock, 360, 0), tone(clock, 1080, 0));
        assert_eq!(tone(clock, 540, 0), tone(clock, 900, 0));
        assert_eq!(tone(clock, 180, 0), tone(clock, 1260, 0));
        assert_ne!(tone(clock, 540, 0), tone(clock, 1260, 0));
        clock.relative = true;
        assert_eq!(tone(clock, 540, 0x123456), 0x123456);
    }
    #[test]
    fn dial_round_trip() {
        for (half, midnight_top) in [(false, false), (true, false), (false, true)] {
            let mut o = Choices {
                half,
                midnight_top,
                ..Default::default()
            };
            for n in 0..1440 {
                o.values[TIME][0] = n;
                assert_eq!(from_angle(o, angle(o, n), 1.), n);
            }
        }
        assert!(delta(-3.1, 3.1) > 0.);
    }
}
