//! One worker and at most one pending job per pane. Never retain PCM in the
//! cache or in undo records. A stereo entry uses 4096 × 2 × 4 bytes for peaks.
use super::{FileKey, Stamp, Waveform};
use crate::decode;
use std::{
    collections::VecDeque,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{channel, sync_channel, Receiver, SyncSender},
        Arc, Mutex,
    },
};
const BINS: usize = 4096;
const LIMIT: usize = 128;
struct Job {
    pane: usize,
    path: PathBuf,
    id: Arc<AtomicBool>,
}
type ResultRow = (
    usize,
    Arc<AtomicBool>,
    Result<Waveform, String>,
    Option<Stamp>,
);
pub(super) struct Analyzer {
    jobs: Arc<Mutex<VecDeque<Job>>>,
    wake: SyncSender<()>,
    ready: Receiver<ResultRow>,
}
impl Analyzer {
    pub fn new() -> Self {
        let jobs = Arc::new(Mutex::new(VecDeque::<Job>::new()));
        let work = jobs.clone();
        let (wake, trigger) = sync_channel(1);
        let (done, ready) = channel();
        std::thread::spawn(move || {
            let mut cache = VecDeque::<(FileKey, Waveform)>::new();
            while trigger.recv().is_ok() {
                loop {
                    let next = work.lock().unwrap().pop_front();
                    let Some(Job { pane, path, id }) = next else {
                        break;
                    };
                    if id.load(Ordering::Relaxed) {
                        continue;
                    }
                    let key = FileKey::read(&path);
                    let stamp = key.as_ref().and_then(|k| Stamp::new(k.size, k.modified));
                    let cached = key
                        .as_ref()
                        .and_then(|k| cache.iter().position(|(old, _)| old == k))
                        .and_then(|n| cache.remove(n))
                        .map(|(_, data)| data);
                    let data = match cached {
                        Some(data) => Ok(data),
                        None => decode::peaks(&path, BINS, &id).map(|mut data| {
                            let peak = data
                                .samples
                                .iter()
                                .flatten()
                                .copied()
                                .fold(1e-6_f32, f32::max);
                            for x in data.samples.iter_mut().flatten() {
                                *x = (*x / peak).powf(0.78);
                            }
                            data
                        }),
                    };
                    if let (Some(key), Ok(data)) = (key, &data) {
                        if !data.samples.is_empty() && FileKey::read(&path).as_ref() == Some(&key) {
                            if cache.len() == LIMIT {
                                cache.pop_front();
                            }
                            cache.push_back((key, data.clone()));
                        }
                    }
                    if !id.load(Ordering::Relaxed) && done.send((pane, id, data, stamp)).is_err() {
                        return;
                    }
                }
            }
        });
        Self { jobs, wake, ready }
    }
    pub fn request(&self, pane: usize, path: PathBuf, id: Arc<AtomicBool>) {
        let mut jobs = self.jobs.lock().unwrap();
        jobs.retain(|job| job.pane != pane);
        jobs.push_back(Job { pane, path, id });
        drop(jobs);
        let _ = self.wake.try_send(());
    }
    pub fn next(&self) -> Option<ResultRow> {
        self.ready.try_recv().ok()
    }
}
