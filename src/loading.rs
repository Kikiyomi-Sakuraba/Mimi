//! Run directory walks and playlist reads off the window thread. Keep a single
//! outstanding read so two drops to the same pane arrive in the original order.
use crate::i18n::t as tr;
use crate::{
    import,
    player::{self, Track},
};
use std::{
    collections::VecDeque,
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};

type Rows = Result<Vec<Track>, &'static str>;

struct Job {
    pane: usize,
    started: Instant,
    reader: thread::JoinHandle<Rows>,
}

#[derive(Default)]
pub(crate) struct Imports {
    pending: VecDeque<(usize, Vec<PathBuf>)>,
    job: Option<Job>,
}
impl Imports {
    pub(crate) fn submit(&mut self, pane: usize, paths: Vec<PathBuf>) {
        if !paths.is_empty() {
            self.pending.push_back((pane, paths));
        }
    }
    pub(crate) fn scanning(&self) -> bool {
        self.job
            .as_ref()
            .is_some_and(|job| job.started.elapsed() >= Duration::from_millis(450))
    }
    pub(crate) fn poll(&mut self) -> Option<(usize, Rows)> {
        if self
            .job
            .as_ref()
            .is_some_and(|job| !job.reader.is_finished())
        {
            return None;
        }
        if let Some(job) = self.job.take() {
            return Some((
                job.pane,
                job.reader
                    .join()
                    .unwrap_or(Err(tr("ファイルを読み込めませんでした"))),
            ));
        }
        let (pane, paths) = self.pending.pop_front()?;
        let result = thread::Builder::new()
            .name("mimi-import".into())
            .spawn(move || import::expand(paths).and_then(player::pages::local_rows));
        match result {
            Ok(reader) => {
                self.job = Some(Job {
                    pane,
                    started: Instant::now(),
                    reader,
                });
                None
            }
            Err(_) => Some((pane, Err(tr("ファイルの読み込みを開始できませんでした")))),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn independent_drops_keep_destination_and_order() {
        let mut imports = Imports::default();
        imports.submit(2, vec![]);
        for i in [2, 1, 0] {
            imports.submit(i, vec![PathBuf::from("missing.wav")]);
        }
        let mut order = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(4);
        while order.len() < 3 {
            if let Some((pane, rows)) = imports.poll() {
                assert!(rows.unwrap().is_empty());
                order.push(pane);
            }
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(order, [2, 1, 0]);
        assert!(imports.poll().is_none());
    }
}
