//! Local playback and waveform analysis share one streaming decoder.
use crate::i18n::t as tr;
use std::{
    fs::File,
    io::ErrorKind,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

use symphonia::core::{
    audio::{Channels, SampleBuffer},
    codecs::{Decoder, DecoderOptions},
    errors::Error,
    formats::{FormatOptions, FormatReader, SeekMode, SeekTo},
    io::{MediaSource, MediaSourceStream},
    meta::MetadataOptions,
    probe::Hint,
    units::TimeBase,
};
use symphonia::default::{get_codecs, get_probe};

pub struct Track {
    pub rate: u32,
    /// Duration from the container. May be estimated, or zero if unknown.
    pub seconds: f64,
    format: Box<dyn FormatReader>,
    decoder: Box<dyn Decoder>,
    id: u32,
    base: TimeBase,
    start: u64,
    target_frame: Option<u64>,
    packet: Option<SampleBuffer<f32>>,
    channels: usize,
    // Playback downmixes multichannel content. The waveform shows the original
    // first two channels before gain, channel routing, equalization and panning.
    downmix: bool,
    offset: usize,
}

impl Track {
    pub fn open(path: &Path) -> Result<Self, String> {
        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|s| s.to_str()) {
            hint.with_extension(ext);
        }
        let file = File::open(path).map_err(|e| e.to_string())?;
        Self::new(Box::new(file), &hint)
    }

    fn new(source: Box<dyn MediaSource>, hint: &Hint) -> Result<Self, String> {
        let options = FormatOptions {
            enable_gapless: true,
            ..Default::default()
        };
        let format = get_probe()
            .format(
                hint,
                MediaSourceStream::new(source, Default::default()),
                &options,
                &MetadataOptions::default(),
            )
            .map_err(|e| e.to_string())?
            .format;
        // A container can contain video, cover art, or unsupported codecs first.
        let (track, decoder) = format
            .tracks()
            .iter()
            .find_map(|t| {
                get_codecs()
                    .make(&t.codec_params, &DecoderOptions::default())
                    .ok()
                    .map(|d| (t, d))
            })
            .ok_or(tr("対応する音声トラックがありません"))?;
        let params = &track.codec_params;
        let rate = decoder
            .codec_params()
            .sample_rate
            .or(params.sample_rate)
            .filter(|&r| r > 0)
            .ok_or(tr("サンプルレートを取得できません"))?;
        let base = params.time_base.unwrap_or(TimeBase::new(1, rate));
        let seconds = params.n_frames.unwrap_or(0) as f64 * base.numer as f64 / base.denom as f64;
        Ok(Self {
            rate,
            seconds,
            id: track.id,
            base,
            start: params.start_ts,
            format,
            decoder,
            target_frame: None,
            packet: None,
            channels: 0,
            downmix: true,
            offset: 0,
        })
    }

    pub fn seek(&mut self, seconds: f64) -> Result<(), String> {
        if !seconds.is_finite() || seconds < 0.0 {
            return Err(tr("再生位置が無効です").into());
        }
        // Give compressed formats some pre-roll to rebuild their decoder state.
        // The demuxer lands on a packet boundary. Discard to the exact frame below.
        let ticks = (seconds - 0.2).max(0.0) * self.base.denom as f64 / self.base.numer as f64;
        self.format
            .seek(
                SeekMode::Accurate,
                SeekTo::TimeStamp {
                    ts: self.start.saturating_add(ticks as u64),
                    track_id: self.id,
                },
            )
            .map_err(|e| e.to_string())?;
        self.decoder.reset();
        self.packet = None;
        self.offset = 0;
        self.target_frame = Some((seconds * self.rate as f64).round() as u64);
        Ok(())
    }

    fn refill(&mut self, cancel: Option<&AtomicBool>) -> Result<bool, String> {
        let mut bad_packets = 0;
        loop {
            if cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
                return Err(tr("波形生成を中止しました").into());
            }
            let packet = match self.format.next_packet() {
                Ok(p) => p,
                Err(Error::IoError(e)) if e.kind() == ErrorKind::UnexpectedEof => return Ok(false),
                Err(e) => return Err(e.to_string()),
            };
            if packet.track_id() != self.id {
                continue;
            }
            let audio = match self.decoder.decode(&packet) {
                Ok(audio) => audio,
                Err(Error::DecodeError(_)) if bad_packets < 8 => {
                    bad_packets += 1;
                    continue;
                }
                Err(e) => return Err(e.to_string()),
            };
            let spec = *audio.spec();
            if spec.rate != self.rate || spec.channels.is_empty() {
                return Err(tr("音声の形式が途中で変更されました").into());
            }
            let skip = if let Some(target) = self.target_frame {
                let ticks = packet.ts().saturating_sub(self.start);
                let first = ticks as f64 * self.base.numer as f64 * self.rate as f64
                    / self.base.denom as f64;
                target.saturating_sub(first.round() as u64)
            } else {
                0
            };
            if skip >= audio.frames() as u64 {
                continue;
            }
            self.target_frame = None;
            self.channels = spec.channels.count();
            self.offset = skip as usize * self.channels;
            let samples = self
                .packet
                .get_or_insert_with(|| SampleBuffer::<f32>::new(audio.capacity() as u64, spec));
            if samples.capacity() < audio.capacity() * self.channels {
                *samples = SampleBuffer::<f32>::new(audio.capacity() as u64, spec);
            }
            samples.copy_interleaved_ref(audio);
            if self.downmix && self.channels > 2 {
                for frame in samples.samples_mut().chunks_exact_mut(self.channels) {
                    let pair = downmix(spec.channels, frame);
                    frame[..2].copy_from_slice(&pair);
                }
            }
            return Ok(true);
        }
    }

    /// Original recording layout, known once the decoder has been primed.
    pub fn channels(&self) -> u32 {
        self.channels as u32
    }

    /// Stereo at the source sample rate. Mono is sent to both ears.
    pub fn next_frame(&mut self) -> Result<Option<[f32; 2]>, String> {
        if self.packet.as_ref().is_none_or(|p| self.offset >= p.len()) && !self.refill(None)? {
            return Ok(None);
        }
        let samples = self.packet.as_ref().unwrap().samples();
        let left = samples[self.offset];
        let right = if self.channels == 1 {
            left
        } else {
            samples[self.offset + 1]
        };
        self.offset += self.channels;
        Ok(Some(
            [left, right].map(|v| if v.is_finite() { v } else { 0.0 }),
        ))
    }
}

// Keep dialogue in the center channel audible on headphones. As in a Web Audio
// 5.1 to stereo downmix, omit the low-frequency effects channel.
fn downmix(layout: Channels, frame: &[f32]) -> [f32; 2] {
    use std::f32::consts::FRAC_1_SQRT_2 as gain;
    let mut out = [0.0; 2];
    for (channel, &value) in layout.iter().zip(frame) {
        match channel {
            Channels::FRONT_LEFT => out[0] += value,
            Channels::FRONT_RIGHT => out[1] += value,
            Channels::REAR_LEFT | Channels::SIDE_LEFT => out[0] += gain * value,
            Channels::REAR_RIGHT | Channels::SIDE_RIGHT => out[1] += gain * value,
            Channels::LFE1 | Channels::LFE2 => (),
            _ => {
                out[0] += gain * value;
                out[1] += gain * value;
            }
        }
    }
    out
}

#[derive(Clone, Default)]
pub struct Waveform {
    pub samples: Vec<[f32; 2]>,
    pub rate: u32,
    pub seconds: f64,
}

/// Per-ear absolute maxima. Decoding uses a separate reader so analysis never
/// seeks the playing track, and the cancellation flag is checked per packet.
pub fn peaks(path: &Path, bins: usize, cancel: &AtomicBool) -> Result<Waveform, String> {
    if cancel.load(Ordering::Relaxed) {
        return Err(tr("波形生成を中止しました").into());
    }
    analyze(Track::open(path)?, bins, cancel)
}

fn maximum(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [a[0].max(b[0]), a[1].max(b[1])]
}

fn analyze(mut track: Track, bins: usize, cancel: &AtomicBool) -> Result<Waveform, String> {
    track.downmix = false;
    if bins == 0 {
        return Ok(Waveform::default());
    }
    // MP3 durations can be estimated or absent. Keep a small oversampled
    // envelope, merging adjacent buckets if the recording outlasts its estimate.
    const DETAIL: usize = 4;
    let width = bins
        .checked_mul(DETAIL)
        .ok_or(tr("波形の幅が大きすぎます"))?;
    let mut envelope = vec![[0.0; 2]; width];
    let mut span = (track.seconds * track.rate as f64).round() as u64;
    if span == 0 {
        span = width as u64;
    }
    let mut n = 0u64;
    while track.refill(Some(cancel))? {
        let samples = track.packet.as_ref().unwrap().samples();
        for frame in samples.chunks_exact(track.channels) {
            if n == span {
                for i in 0..width / 2 {
                    envelope[i] = maximum(envelope[i * 2], envelope[i * 2 + 1]);
                }
                envelope[width / 2..].fill([0.0; 2]);
                span *= 2;
            }
            let index = (n * width as u64 / span) as usize;
            let left = frame[0].abs();
            let right = frame.get(1).copied().unwrap_or(left).abs();
            envelope[index] = maximum(envelope[index], [left, right]);
            n += 1;
        }
    }
    if n == 0 {
        return Err(tr("音声サンプルがありません").into());
    }
    let mut result = vec![[0.0; 2]; bins];
    for (i, value) in envelope.into_iter().enumerate() {
        let index = (i as u64 * span / n / DETAIL as u64) as usize;
        if index >= bins {
            break;
        }
        result[index] = maximum(result[index], value);
    }
    Ok(Waveform {
        samples: result,
        rate: track.rate,
        seconds: n as f64 / track.rate as f64,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::Cursor;

    // Generate a tiny PCM fixture in memory. No filesystem or sound device needed.
    pub(crate) fn wav(channels: u16, samples: &[i16]) -> Track {
        let bytes = (samples.len() * 2) as u32;
        let stride = channels * 2;
        let mut data = b"RIFF".to_vec();
        data.extend((36 + bytes).to_le_bytes());
        data.extend(b"WAVEfmt ");
        data.extend(16u32.to_le_bytes());
        data.extend(1u16.to_le_bytes());
        data.extend(channels.to_le_bytes());
        data.extend(8000u32.to_le_bytes());
        data.extend((8000 * u32::from(stride)).to_le_bytes());
        data.extend(stride.to_le_bytes());
        data.extend(16u16.to_le_bytes());
        data.extend(b"data");
        data.extend(bytes.to_le_bytes());
        data.extend(samples.iter().flat_map(|v| v.to_le_bytes()));
        Track::new(
            Box::new(Cursor::new(data)),
            Hint::new().with_extension("wav"),
        )
        .unwrap()
    }

    #[test]
    fn mono_and_seek_across_packets() {
        let samples: Vec<_> = (0i16..8000).collect();
        let mut t = wav(1, &samples);
        assert_eq!((t.rate, t.seconds), (8000, 1.0));
        for position in [0, 4123, 13, 7999] {
            t.seek(position as f64 / 8000.0).unwrap();
            let expected = position as f32 / 32768.0;
            assert_eq!(t.next_frame().unwrap(), Some([expected, expected]));
        }
        assert_eq!(t.next_frame().unwrap(), None);
        t.seek(0.0).unwrap();
        assert_eq!(t.next_frame().unwrap(), Some([0.0; 2]));
        assert!(t.seek(f64::NAN).is_err());
    }

    #[test]
    fn stereo_and_signed_peaks() {
        let input = [0, -16384, 8192, 0, -32768, 0, 8192, 4096];
        let mut t = wav(2, &input);
        assert_eq!(t.next_frame().unwrap(), Some([0.0, -0.5]));
        let out = analyze(wav(2, &input), 2, &AtomicBool::new(false)).unwrap();
        assert_eq!(out.samples, [[0.25, 0.5], [1.0, 0.125]]);
    }

    #[test]
    fn unknown_duration_preserves_early_and_late_peaks() {
        let mut samples = [0i16; 8000];
        samples[12] = -8192;
        samples[7999] = 16384;
        let mut t = wav(1, &samples);
        t.seconds = 0.0;
        let out = analyze(t, 4, &AtomicBool::new(false)).unwrap();
        assert_eq!(out.seconds, 1.0);
        assert_eq!(out.samples, [[0.25; 2], [0.0; 2], [0.0; 2], [0.5; 2]]);
    }

    #[test]
    fn cancelled_waveform_does_not_decode() {
        let cancel = AtomicBool::new(true);
        assert!(analyze(wav(1, &[1; 32]), 4, &cancel).is_err());
    }

    #[test]
    fn surround_keeps_center_voice_and_omits_lfe() {
        let layout = Channels::FRONT_LEFT
            | Channels::FRONT_RIGHT
            | Channels::FRONT_CENTRE
            | Channels::LFE1
            | Channels::REAR_LEFT
            | Channels::REAR_RIGHT;
        let pair = downmix(layout, &[0., 0., 1., 1., 0., 0.]);
        assert_eq!(pair, [std::f32::consts::FRAC_1_SQRT_2; 2]);
    }
}
