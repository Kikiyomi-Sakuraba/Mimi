//! Equal travel per step, with finer control at the short end. Text fields
//! keep their exact value even between two notches.
pub const MAX_SECONDS: u16 = 600;

const STEPS: &[f64] = &[
    0., 0.1, 0.2, 0.5, 1., 2., 3., 4., 5., 6., 7., 8., 9., 10., 12., 14., 16., 18., 20., 22., 24.,
    26., 28., 30., 35., 40., 45., 50., 55., 60., 70., 80., 90., 100., 110., 120., 150., 180., 210.,
    240., 270., 300., 360., 420., 480., 540., 600.,
];

// Include both slider endpoints even if a short clip ends between notches.
fn range(min: f64, max: f64) -> &'static [f64] {
    let first = STEPS.partition_point(|&s| s <= min);
    let last = STEPS.partition_point(|&s| s < max);
    &STEPS[first..last]
}

pub fn fraction(seconds: f64, min: f64, max: f64) -> f32 {
    if min >= max || !seconds.is_finite() {
        return 0.;
    }
    let inner = range(min, max);
    let value = seconds.clamp(min, max);
    let i = inner.partition_point(|&s| s < value);
    let left = if i == 0 { min } else { inner[i - 1] };
    let right = inner.get(i).copied().unwrap_or(max);
    ((i as f64 + (value - left) / (right - left)) / (inner.len() + 1) as f64) as f32
}

pub fn seconds(fraction: f32, min: f64, max: f64) -> f64 {
    if min >= max {
        return min;
    }
    let inner = range(min, max);
    let i = (fraction.clamp(0., 1.) * (inner.len() + 1) as f32).round() as usize;
    if i == 0 {
        min
    } else {
        inner.get(i - 1).copied().unwrap_or(max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snaps_to_short_fades_with_exact_bounds_and_dense_steps() {
        for (min, max) in [(0., 300.), (0.1, 4.5), (1., 60.), (1., 600.), (1., 1.)] {
            assert_eq!(seconds(-0.1, min, max), min);
            assert_eq!(seconds(1.1, min, max), max);
            for &n in STEPS.iter().filter(|&&n| (min..=max).contains(&n)) {
                assert_eq!(seconds(fraction(n, min, max), min, max), n);
            }
        }
        assert!(fraction(0.5, 0., 300.) > fraction(0.2, 0., 300.));
        assert!(fraction(10., 1., 600.) > 0.2);
        for (n, delta) in [(1., 1.), (10., 2.), (30., 5.), (60., 10.), (300., 60.)] {
            let step = fraction(2., 1., 600.);
            assert_eq!(seconds(fraction(n, 1., 600.) + step, 1., 600.), n + delta);
        }
    }

    #[test]
    fn custom_values_have_continuous_thumb_positions() {
        let f = |s| fraction(s, 1., 600.);
        assert!(f(240.) < f(247.) && f(247.) < f(270.));
        assert_eq!(f(0.), 0.);
        assert_eq!(f(900.), 1.);
    }
}
