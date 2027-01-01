//! Stereo signal path at the output sample rate. All filter memories are fixed
//! size and owned by the audio callback. No PCM or DSP state is shared by panes.
use super::{Channel, Pair, Params};
use crate::i18n::t as tr;

#[derive(Clone, Copy, Debug)]
pub(super) struct Region {
    pub start: f64,
    pub stop: f64,
    rise: f64,
    fall: f64,
}

impl Region {
    pub fn new(p: Params, duration: f64) -> Result<Self, &'static str> {
        let invalid = tr("再生範囲を確認してください");
        if ![p.start, p.end, p.fade_in, p.fade_out]
            .into_iter()
            .all(f64::is_finite)
            || p.start < 0.
        {
            return Err(invalid);
        }
        let total = if duration > 0. {
            duration
        } else {
            f64::INFINITY
        };
        let stop = if p.end > 0. {
            p.end.min(total)
        } else {
            total + p.end
        };
        if stop <= p.start {
            return Err(invalid);
        }
        let rise = p.fade_in.clamp(0., super::MAX_TRACK_FADE);
        let fall = p.fade_out.clamp(0., super::MAX_TRACK_FADE);
        let scale = if rise + fall > stop - p.start {
            (stop - p.start) / (rise + fall)
        } else {
            1.
        };
        Ok(Self {
            start: p.start,
            stop,
            rise: rise * scale,
            fall: fall * scale,
        })
    }

    /// Re-anchor to the media clock on every block (including seeks and loops).
    pub fn amplitude(self, t: f64) -> f32 {
        let up = if self.rise == 0. {
            1.
        } else {
            (t - self.start) / self.rise
        };
        let down = if self.fall == 0. {
            1.
        } else {
            (self.stop - t) / self.fall
        };
        up.min(down).clamp(0., 1.) as f32
    }

    pub fn fit(self, t: f64) -> f64 {
        if t >= self.start && t < self.stop {
            t
        } else {
            self.start
        }
    }
}

fn slew(rate: f64, seconds: f64) -> f32 {
    (1. - (-1. / (seconds * rate)).exp()) as f32
}

fn approach(value: &mut f32, target: f32, amount: f32) -> f32 {
    *value += (target - *value) * amount;
    if (*value - target).abs() < 0.0001 {
        *value = target;
    }
    *value
}

// Silence must take effect on the first sample, including when an output
// stream has already warmed up its gain while waiting for the first file.
// Resume and all non-zero controls still slew from the current level.
fn gain_step(current: &mut f32, target: f32, amount: f32) -> f32 {
    if target == 0. {
        *current = 0.;
        0.
    } else {
        approach(current, target, amount)
    }
}

fn safe_gain(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0., 1.)
    } else {
        0.
    }
}

const HZ: [f64; 10] = [
    31., 62., 125., 250., 500., 1000., 2000., 4000., 8000., 16000.,
];

// Normalized Audio EQ Cookbook biquads, as used by Web Audio. Use f64 internally
// because at 31 Hz the feedback coefficients are very close to -2 and 1.
#[derive(Clone, Copy, Default)]
struct Band {
    coeff: [f64; 5],
    z1: [f64; 2],
    z2: [f64; 2],
    db: f32,
}

impl Band {
    fn set(&mut self, i: usize, rate: f64, db: f32) {
        if self.db == db {
            return;
        }
        if db == 0. {
            *self = Self::default();
            return;
        }
        self.db = db;
        let (s, c) = (std::f64::consts::TAU * HZ[i].min(rate * 0.47) / rate).sin_cos();
        let a = 10f64.powf(db as f64 / 40.);
        let hi = a + 1.;
        let lo = a - 1.;
        let beta = s * (2. * a).sqrt(); // Shelf slope S = 1.
        let [b0, b1, b2, a0, a1, a2] = match i {
            0 => [
                a * (hi - lo * c + beta),
                2. * a * (lo - hi * c),
                a * (hi - lo * c - beta),
                hi + lo * c + beta,
                -2. * (lo + hi * c),
                hi + lo * c - beta,
            ],
            9 => [
                a * (hi + lo * c + beta),
                -2. * a * (lo + hi * c),
                a * (hi + lo * c - beta),
                hi - lo * c + beta,
                2. * (lo - hi * c),
                hi - lo * c - beta,
            ],
            _ => {
                let alpha = s / (2. * 1.36);
                [
                    1. + alpha * a,
                    -2. * c,
                    1. - alpha * a,
                    1. + alpha / a,
                    -2. * c,
                    1. - alpha / a,
                ]
            }
        };
        self.coeff = [b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0];
    }

    #[inline]
    fn filter(&mut self, pair: &mut [f64; 2]) {
        let [b0, b1, b2, a1, a2] = self.coeff;
        for (ch, sample) in pair.iter_mut().enumerate() {
            let y = b0 * *sample + self.z1[ch];
            self.z1[ch] = b1 * *sample - a1 * y + self.z2[ch];
            self.z2[ch] = b2 * *sample - a2 * y;
            *sample = y;
        }
    }
}

#[derive(Default)]
struct Equalizer {
    bands: [Band; 10],
    wet: f32,
    update_in: u8,
}

impl Equalizer {
    fn update(&mut self, gains: [f32; 10], rate: f64, step: f32) {
        for (i, (band, db)) in self.bands.iter_mut().zip(gains).enumerate() {
            // Avoid prolonged denormal arithmetic after a loud passage followed
            // by digital silence. This threshold is far below audible levels.
            for z in band.z1.iter_mut().chain(&mut band.z2) {
                if z.abs() < 1e-30 {
                    *z = 0.;
                }
            }
            let target = if db.is_finite() {
                (db.clamp(-6., 6.) * 2.).round() * 0.5
            } else {
                0.
            };
            let mut gain = band.db;
            approach(&mut gain, target, step);
            band.set(i, rate, gain);
        }
    }

    fn process(&mut self, dry: Pair, gains: [f32; 10], on: bool, strip: &Smoothing) -> Pair {
        // On bypass, keep the last filter settings until the wet path fades out.
        // Refresh coefficients at control rate, independently of callback size.
        if !on && self.wet == 0. {
            return dry;
        }
        if on && (self.update_in == 0 || self.wet == 0.) {
            self.update(
                gains,
                strip.rate,
                if self.wet == 0. { 1. } else { strip.eq_step },
            );
            self.update_in = 32;
        }
        self.update_in = self.update_in.saturating_sub(1);
        let wet = approach(&mut self.wet, if on { 1. } else { 0. }, strip.step);
        if wet == 0. {
            *self = Self::default();
            return dry;
        }
        let mut filtered = dry.map(f64::from);
        for band in &mut self.bands {
            if band.db != 0. {
                band.filter(&mut filtered);
            }
        }
        std::array::from_fn(|i| dry[i] + wet * (filtered[i] as f32 - dry[i]))
    }
}

struct Smoothing {
    rate: f64,
    step: f32,
    eq_step: f32,
}

pub(super) struct Strip {
    smoothing: Smoothing,
    revision: Option<u64>,
    routing: [Pair; 2],
    pan: f32,
    level: f32,
    eq: Equalizer,
}

impl Strip {
    pub fn new(rate: f64) -> Self {
        Self {
            smoothing: Smoothing {
                rate,
                step: slew(rate, 0.012),
                eq_step: slew(rate / 32., 0.012),
            },
            revision: None,
            routing: [[0.; 2]; 2],
            pan: 0.,
            level: 0.,
            eq: Equalizer::default(),
        }
    }

    pub fn mix(&mut self, revision: u64, p: Params, input: &[Pair], output: &mut [Pair]) {
        // Rows are output channels, columns are original file channels.
        // With one source muted, mono sends the survivor to both ears at unity.
        let routing = match (p.cut, p.mono) {
            (Some(Channel::Left), true) => [[0., 1.]; 2],
            (Some(Channel::Right), true) => [[1., 0.]; 2],
            (None, true) => [[0.5; 2]; 2],
            (cut, false) => {
                let mut rows = [
                    [if cut == Some(Channel::Left) { 0. } else { 1. }, 0.],
                    [0., if cut == Some(Channel::Right) { 0. } else { 1. }],
                ];
                if p.swap {
                    rows.swap(0, 1);
                }
                rows
            }
        };
        let pan = if p.pan.is_finite() {
            p.pan.clamp(-1., 1.)
        } else {
            0.
        };
        // Both per-track correction and alarms allow up to 150%.
        // The stereo limiter still runs after this stage.
        let gain = if p.gain.is_finite() {
            p.gain.clamp(0., 1.5)
        } else {
            0.
        };
        let on = p.eq.iter().any(|v| *v != 0.);
        if self.revision != Some(revision) {
            // Reset on seek/source change. Do not leak the previous channel's
            // history, panning or gain into a newly selected recording.
            self.revision = Some(revision);
            self.routing = routing;
            self.pan = pan;
            self.level = gain;
            self.eq = Equalizer::default();
            if on {
                self.eq.update(p.eq, self.smoothing.rate, 1.);
                self.eq.wet = 1.;
            }
        }
        let step = self.smoothing.step;
        for (&[l, r], dest) in input.iter().zip(output) {
            let mut routed = [0.; 2];
            for (i, v) in routed.iter_mut().enumerate() {
                let [a, b] = &mut self.routing[i];
                *v = l * approach(a, routing[i][0], step) + r * approach(b, routing[i][1], step);
            }
            let filtered = self.eq.process(routed, p.eq, on, &self.smoothing);
            let pair = stereo_pan(filtered, approach(&mut self.pan, pan, step));
            let volume = gain_step(&mut self.level, gain, step);
            dest[0] += pair[0] * volume;
            dest[1] += pair[1] * volume;
        }
    }

    pub fn silence(&mut self) {
        self.revision = None;
    }
}

// StereoPannerNode folds the opposite channel in, preserving one-sided sources.
fn stereo_pan([l, r]: Pair, pan: f32) -> Pair {
    if pan == 0. {
        return [l, r];
    }
    let (s, c) = (pan.abs() * std::f32::consts::FRAC_PI_2).sin_cos();
    if pan < 0. {
        [l + r * s, r * c]
    } else {
        [l * c, r + l * s]
    }
}

pub(super) struct Master {
    step: f32,
    attack: f32,
    release: f32,
    level: f32,
    sleep: f32,
    envelope: f32,
}

impl Master {
    pub fn new(rate: f64) -> Self {
        Self {
            step: slew(rate, 0.012),
            attack: slew(rate, 0.002),
            release: slew(rate, 0.150),
            level: 0.,
            sleep: 1.,
            envelope: 0.,
        }
    }

    pub fn process(&mut self, input: Pair, gain: f32, sleep: f32) -> Pair {
        let level = gain_step(&mut self.level, safe_gain(gain), self.step);
        let attenuation = gain_step(&mut self.sleep, safe_gain(sleep), self.step);
        let peak = input[0].abs().max(input[1].abs()) * level;
        if !peak.is_finite() || !input[0].is_finite() || !input[1].is_finite() {
            return [0.; 2];
        }
        let k = if peak > self.envelope {
            self.attack
        } else {
            self.release
        };
        self.envelope += k * (peak - self.envelope);
        if self.envelope < 1e-15 {
            self.envelope = 0.;
        }
        // Hard knee, -2 dBFS, 20:1 above the threshold. One detector for
        // both ears, followed by a digital ceiling during the attack transient.
        const THRESHOLD: f32 = 0.794_328_2;
        let ratio = if self.envelope > THRESHOLD {
            (THRESHOLD / self.envelope).powf(1. - 1. / 20.)
        } else {
            1.
        };
        let linked = ratio.min(1. / peak.max(1.));
        input.map(|sample| sample * level * linked * attenuation)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clips_use_absolute_time_and_proportional_envelopes() {
        let p = Params {
            start: 7.,
            end: -2.,
            fade_in: 5.,
            fade_out: 5.,
            ..Params::default()
        };
        let c = Region::new(p, 10.).unwrap();
        assert_eq!(c.start, 7.);
        assert_eq!(c.stop, 8.);
        assert_eq!(
            [7., 7.25, 7.5, 7.75, 8.].map(|t| c.amplitude(t)),
            [0., 0.5, 1., 0.5, 0.]
        );
        assert_eq!(c.fit(7.2), 7.2);
        assert_eq!(c.fit(8.), 7.);
        assert!(Region::new(p, 9.).is_err());
        let p = Params {
            end: 18.,
            fade_in: 2.,
            fade_out: 1.,
            ..p
        };
        let c = Region::new(p, 10.).unwrap();
        assert_eq!(c.stop, 10.);
        assert_eq!(c.amplitude(8.), 0.5);
        assert_eq!(c.amplitude(9.5), 0.5);
        assert!(Region::new(
            Params {
                start: f64::NAN,
                ..p
            },
            10.
        )
        .is_err());
    }

    #[test]
    fn five_minute_fades_are_not_capped_at_thirty_seconds() {
        let clip = Region::new(
            Params {
                fade_in: 300.,
                fade_out: 300.,
                ..Params::default()
            },
            900.,
        )
        .unwrap();
        assert_eq!(
            [0., 150., 300., 600., 750., 900.].map(|t| clip.amplitude(t)),
            [0., 0.5, 1., 1., 0.5, 0.]
        );
    }

    fn sample(p: Params, input: Pair) -> Pair {
        let mut strip = Strip::new(48_000.);
        let mut out = [[0.; 2]];
        strip.mix(1, p, &[input], &mut out);
        out[0]
    }

    #[test]
    fn alarm_boost_precedes_the_stereo_peak_limiter() {
        let voice = |gain| Params {
            gain,
            ..Params::default()
        };
        let quiet = [0.25, -0.125];
        assert_eq!(sample(voice(1.5), quiet), [0.375, -0.1875]);
        assert_eq!(sample(voice(2.), quiet), [0.375, -0.1875]);
        assert_eq!(sample(voice(f32::NAN), quiet), [0.; 2]);
        let mut master = Master::new(48000.);
        for _ in 0..24000 {
            master.process([0.; 2], 1., 1.);
        }
        let loud = sample(voice(1.5), [1., -0.5]);
        for _ in 0..24000 {
            let [l, r] = master.process(loud, 1., 1.);
            assert!(l > 0. && l <= 1. && r == -l * 0.5);
        }
        assert_eq!(master.process(sample(voice(0.), quiet), 1., 1.), [0.; 2]);
    }

    #[test]
    fn routing_and_crossfeed_match_stereo_panner() {
        let p = Params::default();
        let signal = [0.5, -0.25];
        assert_eq!(sample(p, signal), signal);
        assert_eq!(sample(Params { swap: true, ..p }, signal), [-0.25, 0.5]);
        assert_eq!(
            sample(
                Params {
                    mono: true,
                    swap: true,
                    ..p
                },
                signal
            ),
            [0.125; 2]
        );
        assert_eq!(sample(Params { gain: 0., ..p }, signal), [0.; 2]);
        for i in -5..=5 {
            let pan = i as f32 / 5.;
            let (l, r) = if i < 0 { (0, 1) } else { (1, 0) };
            let mut source = [0.; 2];
            source[r] = 1.;
            let stereo = sample(Params { pan, ..p }, source);
            assert!((stereo[l] - (pan.abs() * std::f32::consts::FRAC_PI_2).sin()).abs() < 1e-6);
            assert!((stereo[0] * stereo[0] + stereo[1] * stereo[1] - 1.).abs() < 1e-5);
        }
    }

    #[test]
    fn channel_cut_is_before_swap_mono_and_pan() {
        let source = [0.75, -0.125];
        let p = Params {
            cut: Some(Channel::Left),
            ..Params::default()
        };
        assert_eq!(sample(p, source), [0., -0.125]);
        assert_eq!(sample(Params { swap: true, ..p }, source), [-0.125, 0.]);
        assert_eq!(
            sample(
                Params {
                    cut: Some(Channel::Right),
                    ..p
                },
                source
            ),
            [0.75, 0.]
        );
        for swap in [false, true] {
            let mono = Params {
                mono: true,
                swap,
                ..p
            };
            assert_eq!(sample(mono, source), [-0.125; 2]);
            assert_eq!(
                sample(
                    Params {
                        cut: Some(Channel::Right),
                        ..mono
                    },
                    source
                ),
                [0.75; 2]
            );
            for pan in [-1., -0.4, 0., 0.4, 1.] {
                assert_eq!(sample(Params { pan, swap, ..p }, [1., 0.]), [0.; 2]);
            }
        }
    }

    #[test]
    fn per_pane_controls_slew_and_reset_on_seek() {
        let p = Params::default();
        let mut strip = Strip::new(48000.);
        strip.mix(9, p, &[[1., 0.]], &mut [[0.; 2]]);
        let mut out = [[0.; 2]; 576];
        strip.mix(9, Params { swap: true, ..p }, &[[1., 0.]; 576], &mut out);
        // One 12 ms time constant moves 1 - e^-1 of the way to the target.
        assert!((out[575][0] - (-1f32).exp()).abs() < 0.001);
        let mut first = [[0.; 2]];
        strip.mix(10, Params { swap: true, ..p }, &[[1., 0.]], &mut first);
        assert_eq!(first[0], [0., 1.]);
    }

    #[test]
    fn ten_bands_match_filter_centers_and_bypass_cleanly() {
        for (index, hz) in HZ.into_iter().enumerate() {
            for db in [-6., 3.5] {
                let mut p = Params::default();
                p.eq[index] = db;
                let mut strip = Strip::new(48_000.);
                let input: Vec<_> = (0..60_000)
                    .map(|n| {
                        [
                            (std::f64::consts::TAU * hz * n as f64 / 48_000.).sin() as f32,
                            0.,
                        ]
                    })
                    .collect();
                let mut out = vec![[0.; 2]; input.len()];
                strip.mix(1, p, &input, &mut out);
                assert!(out.iter().all(|frame| frame[1] == 0.));
                let energy = |buf: &[Pair]| {
                    buf[12000..]
                        .iter()
                        .map(|s| f64::from(s[0]).powi(2))
                        .sum::<f64>()
                };
                let measured = 10. * (energy(&out) / energy(&input)).log10();
                let expected = if index == 0 || index == 9 {
                    db * 0.5
                } else {
                    db
                };
                assert!(
                    (measured - f64::from(expected)).abs() < 0.015,
                    "{hz}Hz {measured}dB"
                );
                out.fill([0.; 2]);
                strip.mix(1, Params::default(), &input, &mut out);
                assert_eq!(&out[12000..], &input[12000..]);
            }
        }
    }

    #[test]
    fn mute_has_no_tail_on_warmed_stream_or_new_source() {
        let mut master = Master::new(48_000.);
        let mut strip = Strip::new(48_000.);
        let mut frame = [[0.; 2]];
        for _ in 0..4800 {
            master.process([0.; 2], 1., 1.);
        }
        assert_eq!(master.process([1.; 2], 0., 1.), [0.; 2]);
        let resumed = master.process([1.; 2], 1., 1.)[0];
        assert!(resumed > 0. && resumed < 0.01);
        assert_eq!(master.process([1.; 2], 1., 0.), [0.; 2]);
        strip.mix(1, Params::default(), &[[1.; 2]], &mut frame);
        let muted = Params {
            gain: 0.,
            ..Params::default()
        };
        for id in [1, 2] {
            frame.fill([0.; 2]);
            strip.mix(id, muted, &[[1.; 2]], &mut frame);
            assert_eq!(frame[0], [0.; 2]);
        }
    }

    #[test]
    fn stereo_compression_has_headroom_and_preserves_balance() {
        let mut m = Master::new(48000.);
        let mut pair = [0.; 2];
        for _ in 0..24000 {
            pair = m.process([0.65, 0.], 0.8, 1.);
        }
        assert!((pair[0] - 0.52).abs() < 1e-5);
        for _ in 0..24000 {
            pair = m.process([2., -1.], 1., 1.);
            assert!(pair[0] <= 1.000001 && pair[0] == -2. * pair[1]);
        }
        let expected_db = -2. + (20. * 2f32.log10() + 2.) / 20.;
        assert!((20. * pair[0].log10() - expected_db).abs() < 0.01);
        for _ in 0..24000 {
            pair = m.process([2., -1.], 1., 0.);
        }
        assert_eq!(pair, [0.; 2]);
    }
}
