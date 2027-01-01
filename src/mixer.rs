//! One bounded decode-ahead queue per pane and a single system output stream.
//! The callback never opens a file, waits for a lock, or allocates a sample buffer.
use crate::decode::Track;
use crate::i18n::t as tr;
#[path = "dsp.rs"]
mod dsp;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};
use dsp::{Master, Region, Strip};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex};

pub const MAX_TRACK_FADE: f64 = 300.;
const FRAMES: usize = 512;
const MIN_BLOCKS: usize = 16;
type Pair = [f32; 2];

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Channel {
    Left,
    Right,
}

#[derive(Clone, Copy)]
pub struct Params {
    pub gain: f32,
    pub pan: f32,
    pub swap: bool,
    pub mono: bool,
    pub cut: Option<Channel>,
    pub repeat: bool,
    /// Ten gains in dB, low to high. Pass all zeros to bypass the EQ.
    pub eq: [f32; 10],
    pub start: f64,
    /// Absolute seconds, zero for the full track, negative from the tail.
    pub end: f64,
    pub fade_in: f64,
    pub fade_out: f64,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            gain: 1.,
            pan: 0.,
            swap: false,
            mono: false,
            cut: None,
            repeat: false,
            eq: [0.; 10],
            start: 0.,
            end: 0.,
            fade_in: 0.,
            fade_out: 0.,
        }
    }
}

#[derive(Clone, Default)]
pub struct Status {
    pub rate: u32,
    pub channels: u32,
    pub seconds: f64,
    pub position: f64,
    pub playing: bool,
    pub ended: bool,
    pub error: Option<String>,
}

struct Block {
    frames: [Pair; FRAMES],
    start: f64,
    len: usize,
    last: bool,
}

struct Source {
    track: Track,
    phase: u64,
    time: f64,
    left: Option<Pair>,
    right: Option<Pair>,
}

impl Source {
    fn new(track: Track) -> Self {
        Self {
            track,
            phase: 0,
            time: 0.,
            left: None,
            right: None,
        }
    }

    fn prime(&mut self, time: f64, seek: bool) -> Result<(), String> {
        if seek {
            self.track.seek(time)?;
        }
        self.time = time;
        self.phase = 0;
        self.left = self.track.next_frame()?;
        self.right = self.track.next_frame()?;
        Ok(())
    }

    // Keep the fractional source position and both samples across block boundaries.
    fn read(&mut self, rate: f64, stop: f64) -> Result<Block, String> {
        // Count integral ticks to avoid losing or duplicating a frame each loop.
        let step = self.track.rate as u64;
        let scale = (1. / rate) as f32;
        let mut block = Block {
            frames: [[0.; 2]; FRAMES],
            start: self.time,
            len: 0,
            last: false,
        };
        // Use the frame count to the exclusive end, never truncate a full
        // recording at an estimated metadata duration.
        let remaining = ((stop - self.time) * rate).round() as usize;
        for dest in block.frames.iter_mut().take(remaining) {
            let Some(a) = self.left else { break };
            // Never interpolate across the exclusive clip boundary into
            // content that the user deliberately cut off.
            let b = if remaining - block.len <= (rate as usize).div_ceil(step as usize) {
                let until_next = (rate as u64 - self.phase) as f64 / step as f64;
                if until_next >= (remaining - block.len) as f64 {
                    a
                } else {
                    self.right.unwrap_or(a)
                }
            } else {
                self.right.unwrap_or(a)
            };
            for c in 0..2 {
                dest[c] = a[c] + (b[c] - a[c]) * (self.phase as f32 * scale);
            }
            block.len += 1;
            self.phase += step;
            while self.phase >= rate as u64 {
                self.phase -= rate as u64;
                self.left = self.right;
                if self.left.is_none() {
                    break;
                }
                self.right = self.track.next_frame()?;
            }
        }
        if block.len == 0 && self.time == 0. {
            return Err(tr("再生可能な音声がありません").into());
        }
        self.time += block.len as f64 / rate;
        block.last = self.left.is_none() || block.len == remaining;
        Ok(block)
    }
}

struct State {
    queue: VecDeque<Block>,
    offset: usize,
    path: Option<PathBuf>,
    file_id: u64,
    revision: u64,
    quit: bool,
    status: Status,
    params: Params,
    // Measured by the independent waveform reader, more accurate than
    // container estimates for some variable-bitrate recordings.
    measured: Option<f64>,
}

impl State {
    fn new(rate: u32) -> Self {
        let capacity = MIN_BLOCKS.max((rate as usize).div_ceil(6 * FRAMES));
        Self {
            queue: VecDeque::with_capacity(capacity),
            offset: 0,
            path: None,
            file_id: 0,
            revision: 0,
            quit: false,
            status: Status::default(),
            params: Params::default(),
            measured: None,
        }
    }

    // Invalidate work in progress immediately, even if the decoder is blocked in I/O.
    fn seek(&mut self, position: f64) {
        self.revision += 1;
        self.queue.clear();
        self.offset = 0;
        self.status.position = position;
        self.status.ended = false;
        self.status.error = None;
    }

    fn replace(&mut self, path: Option<PathBuf>) {
        self.file_id += 1;
        self.path = path;
        self.status = Status::default();
        self.measured = None;
        self.seek(if self.path.is_some() {
            self.params.start.max(0.)
        } else {
            0.
        });
    }

    fn set(&mut self, params: Params) {
        let edited = self.params.start != params.start || self.params.end != params.end;
        self.params = params;
        if edited && self.path.is_some() {
            // Discard queued samples made for the old boundary. A new range
            // containing the current position must not rewind this track.
            let pos = Region::new(params, self.status.seconds)
                .map(|r| r.fit(self.status.position))
                .unwrap_or(params.start.max(0.));
            self.seek(pos);
        }
    }

    fn duration(&mut self, seconds: f64) {
        if self.path.is_none() || !seconds.is_finite() || seconds <= 0. {
            return;
        }
        self.measured = Some(seconds);
        let old = self.status.seconds;
        self.status.seconds = seconds;
        let previous = Region::new(self.params, old);
        let actual = Region::new(self.params, seconds);
        let stop_changed =
            self.params.end != 0. && previous.map(|r| r.stop) != actual.map(|r| r.stop);
        if !self.status.ended
            && old != seconds
            && (stop_changed || previous.is_err() || actual.is_err())
        {
            self.seek(
                actual
                    .map(|r| r.fit(self.status.position))
                    .unwrap_or_default(),
            );
        }
    }

    fn fail(&mut self, msg: String) {
        self.status.error = Some(msg);
        self.status.playing = false;
        self.queue.clear();
        self.offset = 0;
    }
}

struct Voice {
    state: Mutex<State>,
    wake: Condvar,
}

impl Voice {
    fn change(&self, op: impl FnOnce(&mut State)) {
        op(&mut self.state.lock().unwrap());
        self.wake.notify_one();
    }

    fn decode(&self, rate: f64) {
        let mut source: Option<Source> = None;
        let (mut file_id, mut revision) = (0, 0);
        let mut wrap = false;
        loop {
            let mut state = self.state.lock().unwrap();
            while !state.quit
                && revision == state.revision
                && (!state.status.playing
                    || state.queue.len() >= state.queue.capacity()
                    || (wrap && !state.params.repeat))
            {
                state = self.wake.wait(state).unwrap();
            }
            if state.quit {
                return;
            }
            if revision != state.revision {
                revision = state.revision;
                wrap = false;
                let reopen = file_id != state.file_id || source.is_none();
                file_id = state.file_id;
                let requested = state.status.position;
                let params = state.params;
                let measured = state.measured;
                let path = state.path.clone();
                drop(state);
                let Some(path) = path else {
                    source = None;
                    continue;
                };
                let mut seconds = 0.;
                let result = (|| {
                    if reopen {
                        source = None;
                        source = Some(Source::new(Track::open(&path)?));
                    }
                    let src = source.as_mut().unwrap();
                    seconds = measured.unwrap_or(src.track.seconds);
                    let region = Region::new(params, seconds)?;
                    if seconds == 0. && params.end < 0. {
                        return Err(tr("音源の長さが分かるまで末尾からの指定は使えません").into());
                    }
                    let pos = requested.clamp(region.start, region.stop);
                    src.prime(pos, !reopen || pos > 0.)?;
                    if src.left.is_none() && pos == region.start {
                        return Err(tr("再生範囲を確認してください").into());
                    }
                    Ok((pos, src.track.rate, src.track.channels()))
                })();
                let mut state = self.state.lock().unwrap();
                if state.revision == revision {
                    state.status.seconds = state.measured.unwrap_or(seconds);
                    match result {
                        Ok((pos, rate, channels)) => {
                            state.status.position = pos;
                            state.status.rate = rate;
                            state.status.channels = channels;
                        }
                        Err(msg) => state.fail(msg),
                    }
                }
                continue;
            }
            let params = state.params;
            let seconds = state.status.seconds;
            drop(state);
            let Some(src) = source.as_mut() else { continue };
            let result = (|| {
                let region = Region::new(params, seconds)?;
                if wrap {
                    src.prime(region.start, true)?
                }
                let stop = if params.end == 0. {
                    f64::INFINITY
                } else {
                    region.stop
                };
                let block = src.read(rate, stop)?;
                if wrap && block.len == 0 {
                    return Err(tr("再生できる区間がありません").into());
                }
                Ok(block)
            })();
            let mut state = self.state.lock().unwrap();
            if revision != state.revision {
                continue;
            }
            match result {
                Ok(block) => {
                    wrap = block.last;
                    state.queue.push_back(block);
                }
                Err(msg) => state.fail(msg),
            }
        }
    }

    fn mix(&self, dest: &mut [Pair], strip: &mut Strip, rate: f64) -> bool {
        // Retry only for brief contention with the GUI's status polling. A
        // preempted worker must never block the device or the other panes.
        let Some(mut state) = (0..32).find_map(|_| match self.state.try_lock() {
            Ok(guard) => Some(guard),
            Err(_) => {
                std::hint::spin_loop();
                None
            }
        }) else {
            return false;
        };
        if !state.status.playing {
            strip.silence();
            return false;
        }
        let params = state.params;
        let revision = state.revision;
        let Ok(region) = Region::new(params, state.status.seconds) else {
            return false;
        };
        let mut input = [[0.; 2]; FRAMES];
        let mut written = 0;
        let mut refill = false;
        while written < dest.len() {
            let Some(block) = state.queue.front() else {
                break;
            };
            let count = (block.len - state.offset).min(dest.len() - written);
            let end = state.offset + count;
            let src = &block.frames[state.offset..end];
            let dst = &mut input[written..written + count];
            if params.fade_in > 0. || params.fade_out > 0. {
                for (j, (frame, out)) in src.iter().zip(dst).enumerate() {
                    let at = block.start + (state.offset + j) as f64 / rate;
                    let a = region.amplitude(at);
                    *out = frame.map(|v| v * a);
                }
            } else {
                dst.copy_from_slice(src);
            }
            let position = block.start + end as f64 / rate;
            let finished = end == block.len;
            let last = block.last;
            state.status.position = position;
            state.offset = end;
            written += count;
            if finished {
                state.offset = 0;
                state.queue.pop_front();
                refill = true;
                if last && !state.params.repeat {
                    state.status.playing = false;
                    state.status.ended = true;
                    state.status.position = region.start;
                    state.queue.clear();
                    break;
                }
            }
        }
        drop(state);
        strip.mix(revision, params, &input[..written], dest);
        refill
    }
}

struct Bus {
    voices: [Voice; 3],
    gain: AtomicU32,
    sleep: AtomicU32,
    // A failed stream can never be rearmed. Recovery constructs a fresh mixer
    // and restores tracks in the paused state after user confirmation.
    failed: Arc<AtomicBool>,
}

impl Bus {
    fn new(rate: u32) -> Self {
        Self {
            voices: std::array::from_fn(|_| Voice {
                state: Mutex::new(State::new(rate)),
                wake: Condvar::new(),
            }),
            gain: AtomicU32::new(1.0f32.to_bits()),
            sleep: AtomicU32::new(1.0f32.to_bits()),
            failed: Arc::new(AtomicBool::new(false)),
        }
    }

    fn pause_all(&self) {
        for voice in &self.voices {
            voice.change(|s| s.status.playing = false);
        }
    }
}

struct Renderer {
    strips: [Strip; 3],
    master: Master,
    rate: f64,
    channels: usize,
}

impl Renderer {
    fn new(cfg: &cpal::StreamConfig) -> Self {
        let rate = cfg.sample_rate.0 as f64;
        Self {
            strips: std::array::from_fn(|_| Strip::new(rate)),
            master: Master::new(rate),
            rate,
            channels: cfg.channels as usize,
        }
    }
    fn render<T: SizedSample + FromSample<f32>>(&mut self, bus: &Bus, data: &mut [T]) {
        // Check the physical output gate independently of UI polling. Failed
        // audio hardware must not continue consuming the playback queues.
        if bus.failed.load(Ordering::Acquire) {
            data.fill(T::from_sample(0.));
            return;
        }
        let mut refill = [false; 3];
        for chunk in data.chunks_mut(FRAMES * self.channels) {
            let mut buf = [[0.; 2]; FRAMES];
            let mixed = &mut buf[..chunk.len() / self.channels];
            for (i, (voice, strip)) in bus.voices.iter().zip(&mut self.strips).enumerate() {
                refill[i] |= voice.mix(mixed, strip, self.rate);
            }
            // Read after mixing: the first playable block must honor any
            // mute issued before play(), even partway into a device buffer.
            let gain = f32::from_bits(bus.gain.load(Ordering::Relaxed));
            let sleep = f32::from_bits(bus.sleep.load(Ordering::Relaxed));
            for (&sample, out) in mixed.iter().zip(chunk.chunks_exact_mut(self.channels)) {
                let [l, r] = self.master.process(sample, gain, sleep);
                if self.channels == 1 {
                    out[0] = T::from_sample((l + r) * 0.5);
                } else {
                    out[0] = T::from_sample(l);
                    out[1] = T::from_sample(r);
                    out[2..].fill(T::from_sample(0.));
                }
            }
        }
        if bus.failed.load(Ordering::Acquire) {
            data.fill(T::from_sample(0.));
            return;
        }
        // A device buffer may span many blocks. Wake the decoder once
        // after the whole buffer to avoid competing for the queue mid-mix.
        for (voice, needed) in bus.voices.iter().zip(refill) {
            if needed {
                voice.wake.notify_one();
            }
        }
    }
}

fn output<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    cfg: &cpal::StreamConfig,
    bus: Arc<Bus>,
) -> Result<cpal::Stream, cpal::BuildStreamError> {
    let mut renderer = Renderer::new(cfg);
    let failed = bus.failed.clone();
    device.build_output_stream(
        cfg,
        move |data: &mut [T], _| renderer.render(&bus, data),
        move |_| failed.store(true, Ordering::Release),
        None,
    )
}

pub struct Mixer {
    bus: Arc<Bus>,
    name: String,
    _stream: cpal::Stream,
    #[cfg(windows)]
    _changes: endpoint::Registration,
}

impl Mixer {
    pub fn new() -> Result<Self, String> {
        Self::for_device("")
    }

    pub fn devices() -> Vec<String> {
        cpal::default_host()
            .output_devices()
            .into_iter()
            .flatten()
            .filter_map(|d| d.name().ok())
            .collect()
    }

    fn find_device(name: &str) -> Result<cpal::Device, String> {
        let host = cpal::default_host();
        let device = if name.is_empty() {
            host.default_output_device()
        } else {
            let mut matches = host
                .output_devices()
                .map_err(|e| e.to_string())?
                .filter(|d| d.name().is_ok_and(|n| n == name));
            let first = matches.next();
            if matches.next().is_some() {
                return Err(
                    tr("同名の出力機器が複数あります。OSで既定の機器を選んでください").into(),
                );
            }
            first
        }
        .ok_or(tr("出力デバイスが見つかりません"))?;
        Ok(device)
    }

    pub fn for_device(name: &str) -> Result<Self, String> {
        let device = Self::find_device(name)?;
        let supported = device.default_output_config().map_err(|e| e.to_string())?;
        let cfg = supported.config();
        let bus = Arc::new(Bus::new(cfg.sample_rate.0));
        #[cfg(windows)]
        let changes = endpoint::Registration::new(bus.failed.clone(), name)
            .map_err(|e| trf!("出力機器の変更を監視できません {e}", e = e))?;
        // Close the gap between selecting a device and registering the
        // notification callback. WASAPI compares endpoint IDs, not handles.
        #[cfg(windows)]
        {
            use cpal::platform::DeviceInner::Wasapi;
            let current = Self::find_device(name)?;
            if !matches!((device.as_inner(), current.as_inner()), (Wasapi(a), Wasapi(b)) if a == b)
            {
                return Err(tr("出力先が切り替わりました。再接続してください。").into());
            }
        }
        let stream = match supported.sample_format() {
            SampleFormat::F32 => output::<f32>(&device, &cfg, bus.clone()),
            SampleFormat::I16 => output::<i16>(&device, &cfg, bus.clone()),
            SampleFormat::U16 => output::<u16>(&device, &cfg, bus.clone()),
            SampleFormat::I32 => output::<i32>(&device, &cfg, bus.clone()),
            SampleFormat::F64 => output::<f64>(&device, &cfg, bus.clone()),
            f => return Err(trf!("未対応の出力形式 {f:?}", f = f)),
        }
        .map_err(|e| e.to_string())?;
        stream.play().map_err(|e| e.to_string())?;
        let mixer = Self {
            bus,
            name: name.into(),
            _stream: stream,
            #[cfg(windows)]
            _changes: changes,
        };
        for i in 0..3 {
            let bus = mixer.bus.clone();
            std::thread::Builder::new()
                .name(format!("decode-{i}"))
                .spawn(move || bus.voices[i].decode(cfg.sample_rate.0 as f64))
                .map_err(|e| e.to_string())?;
        }
        Ok(mixer)
    }

    #[cfg(test)]
    pub(crate) fn simulate_disconnect(&self) {
        self.bus.failed.store(true, Ordering::Release);
    }

    #[cfg(windows)]
    pub(crate) fn take_available(&self) -> bool {
        self._changes.available()
    }

    pub fn output_failed(&self) -> bool {
        if self.bus.failed.load(Ordering::Acquire) {
            self.bus.pause_all();
            true
        } else {
            false
        }
    }

    pub fn recover(&mut self) -> Result<(), String> {
        self.select_device(&self.name.clone())
    }

    pub fn select_device(&mut self, name: &str) -> Result<(), String> {
        // No implicit fallback to speakers, even when the requested device
        // is missing or the previous default changed since the failure.
        self.bus.pause_all();
        let next = Self::for_device(name)?;
        next.master(f32::from_bits(self.bus.gain.load(Ordering::Relaxed)));
        next.set_sleep(f32::from_bits(self.bus.sleep.load(Ordering::Relaxed)));
        for (i, voice) in self.bus.voices.iter().enumerate() {
            let s = voice.state.lock().unwrap();
            next.set(i, s.params);
            if let Some(path) = &s.path {
                next.load(i, path.clone());
                if let Some(seconds) = s.measured {
                    next.set_duration(i, seconds);
                }
                next.seek(i, s.status.position);
            }
        }
        *self = next;
        Ok(())
    }

    pub fn load(&self, i: usize, path: PathBuf) {
        self.bus.voices[i].change(|s| s.replace(Some(path)));
    }
    pub fn load_with(&self, i: usize, path: PathBuf, params: Params) {
        self.bus.voices[i].change(|s| {
            s.params = params;
            s.replace(Some(path));
        });
    }
    pub fn clear(&self, i: usize) {
        self.bus.voices[i].change(|s| s.replace(None));
    }
    pub fn play(&self, i: usize, yes: bool) {
        self.bus.voices[i].change(|s| {
            if self.bus.failed.load(Ordering::Acquire)
                || s.path.is_none()
                || s.status.error.is_some()
            {
                s.status.playing = false;
                return;
            }
            if yes {
                if let Ok(region) = Region::new(s.params, s.status.seconds) {
                    if s.status.ended || region.fit(s.status.position) != s.status.position {
                        s.seek(region.start);
                    }
                }
            }
            s.status.playing = yes;
        });
    }
    pub fn seek(&self, i: usize, seconds: f64) {
        self.bus.voices[i].change(|s| {
            if s.path.is_none() || !seconds.is_finite() {
                return;
            }
            if let Ok(region) = Region::new(s.params, s.status.seconds) {
                s.seek(seconds.clamp(region.start, region.stop));
            }
        });
    }
    pub fn set_duration(&self, i: usize, seconds: f64) {
        self.bus.voices[i].change(|s| s.duration(seconds));
    }
    pub fn set(&self, i: usize, params: Params) {
        self.bus.voices[i].change(|s| s.set(params));
    }
    pub fn master(&self, gain: f32) {
        self.bus
            .gain
            .store(gain.clamp(0., 1.).to_bits(), Ordering::Relaxed);
    }
    pub fn set_sleep(&self, gain: f32) {
        self.bus
            .sleep
            .store(gain.clamp(0., 1.).to_bits(), Ordering::Relaxed);
    }
    pub fn status(&self, i: usize) -> Status {
        let mut status = self.bus.voices[i].state.lock().unwrap().status.clone();
        if self.output_failed() {
            // A disconnected output is reported once by Player. It is not a file error.
            status.playing = false;
            status.ended = false;
        }
        status
    }
}

impl Drop for Mixer {
    fn drop(&mut self) {
        self.bus.failed.store(true, Ordering::Release);
        for voice in &self.bus.voices {
            voice.change(|s| s.quit = true);
        }
    }
}

// WASAPI can keep delivering audio after Windows changes the default device.
// The COM listener only flips a gate, never takes a lock or calls back into COM.
#[cfg(windows)]
mod endpoint {
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    };
    use windows::{
        core::{implement, Result, PCWSTR},
        Win32::{
            Devices::FunctionDiscovery::PKEY_Device_FriendlyName,
            Media::Audio::{
                eConsole, eRender, EDataFlow, ERole, IMMDeviceEnumerator, IMMNotificationClient,
                IMMNotificationClient_Impl, MMDeviceEnumerator, DEVICE_STATE, DEVICE_STATE_ACTIVE,
            },
            System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL, STGM_READ},
            UI::Shell::PropertiesSystem::PROPERTYKEY,
        },
    };

    #[implement(IMMNotificationClient)]
    struct Listener {
        failed: Arc<AtomicBool>,
        available: Arc<AtomicBool>,
        id: Vec<u16>,
        follow_default: bool,
    }
    impl Listener {
        fn matches(&self, id: &PCWSTR) -> bool {
            // SAFETY: Windows keeps this NUL-terminated ID valid for this callback.
            !id.is_null() && unsafe { id.as_wide() } == self.id
        }
    }

    #[allow(non_snake_case)]
    impl IMMNotificationClient_Impl for Listener {
        fn OnDeviceStateChanged(&self, id: &PCWSTR, state: DEVICE_STATE) -> Result<()> {
            if state == DEVICE_STATE_ACTIVE && self.matches(id) {
                self.available.store(true, Ordering::Release);
            } else if state != DEVICE_STATE_ACTIVE && self.matches(id) {
                self.failed.store(true, Ordering::Release);
            }
            Ok(())
        }
        fn OnDeviceAdded(&self, id: &PCWSTR) -> Result<()> {
            if self.matches(id) {
                self.available.store(true, Ordering::Release);
            }
            Ok(())
        }
        fn OnDeviceRemoved(&self, id: &PCWSTR) -> Result<()> {
            if self.matches(id) {
                self.failed.store(true, Ordering::Release);
            }
            Ok(())
        }
        fn OnDefaultDeviceChanged(&self, flow: EDataFlow, role: ERole, id: &PCWSTR) -> Result<()> {
            // Match CPAL's WASAPI choice. A communications headset, microphone
            // or second notification for the same endpoint isn't a route change.
            if self.follow_default && flow == eRender && role == eConsole {
                if !self.matches(id) {
                    self.failed.store(true, Ordering::Release);
                }
                if !id.is_null() {
                    self.available.store(true, Ordering::Release);
                }
            }
            Ok(())
        }
        fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> {
            Ok(())
        }
    }

    pub struct Registration(IMMDeviceEnumerator, IMMNotificationClient, Arc<AtomicBool>);
    impl Registration {
        pub(super) fn available(&self) -> bool {
            self.2.swap(false, Ordering::AcqRel)
        }
        pub fn new(failed: Arc<AtomicBool>, name: &str) -> Result<Self> {
            // SAFETY: CPAL has initialized COM on this UI thread during device
            // discovery. The listener is retained until unregister on drop.
            unsafe {
                let enumerator: IMMDeviceEnumerator =
                    CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
                let follow_default = name.is_empty();
                let device = if follow_default {
                    enumerator.GetDefaultAudioEndpoint(eRender, eConsole)?
                } else {
                    // Use the same friendly-name property as the device picker.
                    // for_device already rejects ambiguous names.
                    let list = enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
                    let mut found = None;
                    for k in 0..list.GetCount()? {
                        let device = list.Item(k)?;
                        let label = device
                            .OpenPropertyStore(STGM_READ)
                            .and_then(|props| props.GetValue(&PKEY_Device_FriendlyName));
                        if label.is_ok_and(|v| v.to_string() == name) {
                            found = Some(device);
                            break;
                        }
                    }
                    found.ok_or_else(|| {
                        windows::core::Error::from(windows::Win32::Foundation::E_FAIL)
                    })?
                };
                let raw = device.GetId()?;
                let id = raw.as_wide().to_vec();
                CoTaskMemFree(Some(raw.0.cast()));
                let available = Arc::new(AtomicBool::new(false));
                let listener: IMMNotificationClient = Listener {
                    available: available.clone(),
                    failed,
                    id,
                    follow_default,
                }
                .into();
                enumerator.RegisterEndpointNotificationCallback(&listener)?;
                Ok(Self(enumerator, listener, available))
            }
        }
    }
    #[test]
    fn endpoint_filter_ignores_other_devices_and_roles() {
        use windows::{
            core::w,
            Win32::Media::Audio::{eCapture, eCommunications, DEVICE_STATE_DISABLED},
        };
        let gate = Arc::new(AtomicBool::new(false));
        let mut listener = Listener {
            failed: gate.clone(),
            available: Arc::default(),
            id: "headphones".encode_utf16().collect(),
            follow_default: true,
        };
        let current = w!("headphones");
        let other = w!("other");
        listener.OnDeviceAdded(&other).unwrap();
        assert!(!listener.available.load(Ordering::Acquire));
        listener.OnDeviceAdded(&current).unwrap();
        assert!(listener.available.swap(false, Ordering::AcqRel));
        listener.OnDeviceRemoved(&other).unwrap();
        listener
            .OnDeviceStateChanged(&other, DEVICE_STATE_DISABLED)
            .unwrap();
        listener
            .OnDeviceStateChanged(&current, DEVICE_STATE_ACTIVE)
            .unwrap();
        listener
            .OnDefaultDeviceChanged(eCapture, eConsole, &other)
            .unwrap();
        listener
            .OnDefaultDeviceChanged(eRender, eCommunications, &other)
            .unwrap();
        listener
            .OnDefaultDeviceChanged(eRender, eConsole, &current)
            .unwrap();
        assert!(!gate.load(Ordering::Acquire));
        listener
            .OnDefaultDeviceChanged(eRender, eConsole, &other)
            .unwrap();
        assert!(gate.swap(false, Ordering::AcqRel));
        listener.follow_default = false;
        listener
            .OnDefaultDeviceChanged(eRender, eConsole, &other)
            .unwrap();
        assert!(!gate.load(Ordering::Acquire));
        listener.OnDeviceRemoved(&current).unwrap();
        assert!(gate.load(Ordering::Acquire));
    }

    impl Drop for Registration {
        fn drop(&mut self) {
            // SAFETY: the listener and enumerator remain alive on this thread.
            unsafe {
                let _ = self.0.UnregisterEndpointNotificationCallback(&self.1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_stop_and_resampling_never_include_following_audio() {
        // 8 kHz input with a high sample immediately after the cut. Output
        // must contain exactly 100 ms of silence, including the last frame.
        let mut samples = [0i16; 8000];
        samples[1600] = i16::MAX;
        let mut src = Source::new(crate::decode::tests::wav(1, &samples));
        let clip = Region::new(
            Params {
                start: 0.1,
                end: -0.8,
                ..Params::default()
            },
            src.track.seconds,
        )
        .unwrap();
        for rate in [8_000., 44_100., 48_000.] {
            src.prime(clip.start, true).unwrap();
            assert_eq!(src.track.channels(), 1);
            let mut frames = 0;
            loop {
                let block = src.read(rate, clip.stop).unwrap();
                assert!(block.frames[..block.len]
                    .iter()
                    .all(|frame| *frame == [0., 0.]));
                frames += block.len;
                if block.last {
                    break;
                }
            }
            assert_eq!(frames, rate as usize / 10);
        }
    }

    #[test]
    fn live_range_edit_invalidates_old_samples_but_retains_an_in_range_position() {
        let mut s = State::new(48_000);
        s.replace(Some("file.wav".into()));
        s.duration(9.);
        s.seek(3.);
        s.status.playing = true;
        let revision = s.revision;
        s.set(Params {
            start: 2.,
            end: -3.,
            ..Params::default()
        });
        assert!(s.revision > revision && s.status.playing);
        assert_eq!(s.status.position, 3.);
        s.set(Params {
            start: 4.,
            end: 8.,
            ..s.params
        });
        assert_eq!(s.status.position, 4.);
        let revision = s.revision;
        s.set(Params {
            fade_in: 0.4,
            eq: [1.; 10],
            ..s.params
        });
        assert_eq!(s.revision, revision);
        s.status.ended = true;
        s.status.playing = false;
        s.duration(7.);
        assert!(s.status.ended);
        s.replace(None);
        assert_eq!(s.status.position, 0.);
    }

    #[test]
    fn clip_fade_restarts_per_loop_and_pauses_with_the_media_clock() {
        let bus = Bus::new(48_000);
        let voice = &bus.voices[0];
        voice.change(|s| {
            s.params = Params {
                start: 4.,
                end: 5.,
                fade_in: 1.,
                fade_out: 1.,
                repeat: true,
                ..Params::default()
            };
            s.status.seconds = 10.;
            s.status.position = 4.;
            s.status.playing = true;
            for _ in 0..2 {
                s.queue.push_back(Block {
                    frames: [[1.; 2]; FRAMES],
                    len: 4,
                    start: 4.,
                    last: true,
                });
            }
        });
        let mut strip = Strip::new(48_000.);
        let mut buf = [[0.; 2]; 8];
        voice.mix(&mut buf[..2], &mut strip, 4.);
        voice.change(|s| s.status.playing = false);
        voice.mix(&mut buf[2..], &mut strip, 4.);
        assert_eq!(voice.state.lock().unwrap().status.position, 4.5);
        assert_eq!(buf[2], [0.; 2]);
        voice.change(|s| s.status.playing = true);
        voice.mix(&mut buf[2..], &mut strip, 4.);
        assert_eq!(buf.map(|p| p[0]), [0., 0.5, 1., 0.5, 0., 0.5, 1., 0.5]);
    }

    #[test]
    fn output_failure_writes_silence_and_never_consumes_pending_audio() {
        let bus = Bus::new(48_000);
        let cfg = cpal::StreamConfig {
            channels: 2,
            sample_rate: cpal::SampleRate(48_000),
            buffer_size: cpal::BufferSize::Default,
        };
        let mut output = Renderer::new(&cfg);
        for v in &bus.voices {
            v.change(|s| {
                s.status.playing = true;
                s.queue.push_back(Block {
                    frames: [[0.25; 2]; FRAMES],
                    len: FRAMES,
                    start: 0.,
                    last: false,
                });
            });
        }
        let mut data = [0f32; 16];
        output.render(&bus, &mut data);
        assert!(data.iter().any(|x| *x != 0.));
        bus.failed.store(true, Ordering::Release);
        output.render(&bus, &mut data);
        assert_eq!(data, [0.; 16]);
        let mut unsigned = [0u16; 16];
        output.render(&bus, &mut unsigned);
        assert_eq!(unsigned, [32768; 16]);
        bus.pause_all();
        for v in &bus.voices {
            let s = v.state.lock().unwrap();
            assert_eq!(s.offset, 8);
            assert!(!s.status.playing);
        }
    }

    #[test]
    fn concurrent_voices_advance_on_consumption_and_invalidate_end_on_load() {
        let mut buf = [[0.; 2]; 4];
        for _ in 0..3 {
            let mut state = State::new(44100);
            state.status.playing = true;
            state.queue.push_back(Block {
                frames: [[0.25, -0.25]; FRAMES],
                start: 2.,
                len: 3,
                last: true,
            });
            let voice = Voice {
                state: Mutex::new(state),
                wake: Condvar::new(),
            };
            voice.mix(&mut buf, &mut Strip::new(48000.), 10.);
            let mut state = voice.state.lock().unwrap();
            assert!(state.status.ended && !state.status.playing);
            assert_eq!(state.status.position, 0.);
            state.replace(Some("next.wav".into()));
            assert!(!state.status.ended);
            assert_eq!(state.status.position, 0.);
        }
        assert_eq!(buf[2], [0.75, -0.75]);
        assert_eq!(buf[3], [0.; 2]);
    }
}
