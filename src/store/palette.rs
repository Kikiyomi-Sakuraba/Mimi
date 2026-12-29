//! Same seed, hue offsets, collision handling and theme contrast as Mimi's look.js.
//! User input is stored in sRGB. Only the foreground ink is adjusted for contrast.
use super::{Preferences, DARK, LIGHT};

fn rgb(c: u32) -> [f64; 3] {
    [16, 8, 0].map(|n| ((c >> n) & 255u32) as f64 / 255.)
}
fn hex(v: [f64; 3]) -> u32 {
    v.into_iter()
        .fold(0, |c, x| (c << 8) | (x * 255.).round() as u32)
}
fn color(seed: u32, i: usize, turn: f64) -> u32 {
    if seed == DARK[0] && turn == 0. {
        return DARK[i];
    }
    let [r, g, b] = rgb(seed);
    let angle = (3f64.sqrt() * (g - b)).atan2(2. * r - g - b).to_degrees();
    let (offset, l, s) = if i == 1 {
        (-94., 0.65, 0.62)
    } else {
        (126., 0.75, 0.92)
    };
    let hue = angle + offset + turn;
    hex([0., 8., 4.].map(|n| {
        let k = (n + hue / 30. + 24.) % 12.;
        l - s * (1. - l) * (k - 3.).min(9. - k).clamp(-1., 1.)
    }))
}
pub(crate) fn palette(seed: u32, mut chosen: [Option<u32>; 3]) -> [u32; 4] {
    chosen[0].get_or_insert(seed);
    for i in 1..=2 {
        if chosen[i].is_some() {
            continue;
        }
        let mut best = -1.;
        let mut value = 0;
        for turn in [0., 60., -60., 120., -120., 180.] {
            let next = color(seed, i, turn);
            let distance = chosen
                .iter()
                .flatten()
                .map(|&c| {
                    rgb(c)
                        .into_iter()
                        .zip(rgb(next))
                        .map(|(a, b)| (a - b).powi(2))
                        .sum::<f64>()
                })
                .fold(f64::INFINITY, f64::min);
            if distance > best {
                best = distance;
                value = next;
            }
            if distance > 0.35 * 0.35 {
                break;
            }
        }
        chosen[i] = Some(value);
    }
    let [a, b, c] = chosen.map(Option::unwrap);
    [seed, a, b, c]
}
fn luminance(v: [f64; 3]) -> f64 {
    v.into_iter()
        .zip([0.2126, 0.7152, 0.0722])
        .map(|(x, f)| {
            f * if x <= 0.04045 {
                x / 12.92
            } else {
                ((x + 0.055) / 1.055).powf(2.4)
            }
        })
        .sum()
}
pub(crate) fn readable(c: u32, light: bool) -> u32 {
    if let Some(k) = DARK.iter().position(|&v| v == c) {
        return if light { LIGHT[k] } else { c };
    }
    let source = rgb(c);
    let end = if light { 0. } else { 1. };
    for step in 0..=100 {
        let v = source.map(|x| x + (end - x) * step as f64 / 100.);
        let y = luminance(v);
        if if light { y <= 0.15 } else { y >= 0.32 } {
            return hex(v);
        }
    }
    c
}

impl Preferences {
    pub fn auto_colors(&self) -> [bool; 3] {
        self.auto.unwrap_or([!self.custom; 3])
    }
    fn seed(&self) -> u32 {
        self.base_color
            .unwrap_or(if self.custom { self.colors[0] } else { DARK[0] })
    }
    pub fn raw_palette(&self) -> [u32; 4] {
        let auto = self.auto_colors();
        palette(
            self.seed(),
            std::array::from_fn(|i| (!auto[i]).then_some(self.colors[i])),
        )
    }
    pub fn colors(&self, light: bool) -> [u32; 3] {
        let [_, a, b, c] = self.raw_palette();
        [a, b, c].map(|v| readable(v, light))
    }
    pub fn accent(&self, light: bool) -> u32 {
        readable(self.seed(), light)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_and_mixed_colors() {
        let mut p: Preferences = serde_json::from_str("{}").unwrap();
        assert_eq!(p.colors(false), DARK);
        assert_eq!(p.colors(true), LIGHT);
        p.custom = true;
        p.colors = [0x7af4ba, 0xab6666, 0x0101ff];
        assert_eq!(p.raw_palette(), [0x7af4ba, 0x7af4ba, 0xab6666, 0x0101ff]);
        p.base_color = Some(0x121212);
        p.auto = Some([true, true, false]);
        let [base, first, _, last] = p.raw_palette();
        assert_eq!((base, first, last), (0x121212, 0x121212, 0x0101ff));
        assert_ne!(palette(DARK[0], [None, None, Some(DARK[1])])[2], DARK[1]);
    }
    #[test]
    fn both_theme_contrasts() {
        for c in [0xffffff, 0, 0xFFFF00, 0x002224, 0xfa0190, 0x999999] {
            assert!(luminance(rgb(readable(c, true))) < 0.154);
            assert!(luminance(rgb(readable(c, false))) > 0.315);
        }
    }
}
