//! Queue labels use metadata only. A visible pane examines at most one file
//! at a time in a small batch. Never block playback waiting for its result.
use super::{queue::Row, Pane, Stamp};
use crate::decode::Track;
use crate::i18n::t as tr;
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::mpsc::{self, Receiver, TryRecvError},
};

struct ResultRow {
    index: usize,
    row: Row,
    path: PathBuf,
    result: Result<f64, &'static str>,
    stamp: Option<Stamp>,
}

#[derive(Default)]
pub(super) struct Durations {
    known: HashMap<Row, Result<f64, &'static str>>,
    pub(super) cursor: usize,
    pending: Option<Receiver<ResultRow>>,
}

impl Durations {
    pub fn reorder(&mut self, rows: &HashMap<Row, usize>) {
        self.cursor = 0;
        self.known.retain(|r, _| rows.contains_key(r));
    }
    pub fn reset(&mut self) {
        self.cursor = 0;
        self.known.clear();
    }
    pub fn invalidate(&mut self, row: Row) {
        self.known.remove(&row);
        self.cursor = 0;
    }
}

impl Pane {
    pub fn row_error(&self, k: usize) -> Option<&'static str> {
        if self.queue.get(k)?.is_web() {
            return None;
        }
        if k == self.index {
            if let Some(error) = &self.state.error {
                if !error.contains(tr("出力機器")) {
                    return Some(label(error));
                }
            }
            if self.duration() > 0. {
                return None;
            }
        }
        self.durations
            .known
            .get(self.rows.get(k)?)?
            .as_ref()
            .err()
            .copied()
    }

    pub fn row_duration(&self, k: usize) -> f64 {
        if k == self.index && self.duration() > 0. {
            return self.duration();
        }
        if let Some(web) = self.queue.get(k).and_then(|row| row.web.as_ref()) {
            return web.seconds;
        }
        if let Some(i) = self
            .queue
            .get(k)
            .and_then(|row| crate::art::demo_index(&row.path))
        {
            return (36 + i * 4) as f64;
        }
        self.rows
            .get(k)
            .and_then(|id| self.durations.known.get(id))
            .and_then(|value| value.as_ref().ok().copied())
            .unwrap_or_default()
    }

    pub(super) fn poll_durations(&mut self) -> bool {
        let mut changed = false;
        let current = self.duration();
        let d = &mut self.durations;
        if current > 0. {
            if let Some(&row) = self.rows.get(self.index) {
                d.known.insert(row, Ok(current));
            }
        }
        if let Some(rx) = &d.pending {
            loop {
                match rx.try_recv() {
                    Ok(result) => {
                        let k = result.index;
                        if self.rows.get(k) == Some(&result.row)
                            && self.queue[k].path == result.path
                            && (k != self.index || current <= 0.)
                        {
                            d.known.insert(result.row, result.result);
                            if self.queue[k].stamp.is_none() {
                                self.queue[k].stamp = result.stamp;
                            }
                            changed = true;
                        }
                    }
                    Err(TryRecvError::Empty) => return changed,
                    Err(TryRecvError::Disconnected) => break,
                }
            }
            d.pending = None;
        }
        let mut tasks = Vec::new();
        while d.cursor < self.rows.len() && tasks.len() < 32 {
            let index = d.cursor;
            d.cursor += 1;
            let row = self.rows[index];
            if index != self.index
                && !d.known.contains_key(&row)
                && !row.demo
                && !self.queue[index].is_web()
            {
                tasks.push(ResultRow {
                    index,
                    row,
                    path: self.queue[index].path.clone(),
                    result: Ok(0.),
                    stamp: None,
                });
            }
        }
        if !tasks.is_empty() {
            let (tx, rx) = mpsc::channel();
            d.pending = Some(rx);
            std::thread::spawn(move || {
                for mut item in tasks {
                    item.stamp = Stamp::read(&item.path);
                    item.result = Track::open(&item.path)
                        .map(|source| source.seconds)
                        .map_err(|error| label(&error));
                    if tx.send(item).is_err() {
                        break;
                    }
                }
            });
        }
        changed
    }
}

fn label(error: &str) -> &'static str {
    if error.ends_with("(os error 2)") || cfg!(windows) && error.ends_with("(os error 3)") {
        "見つかりません"
    } else if error.contains(tr("対応する音声トラックがありません")) {
        "音声なし"
    } else {
        "読み込めません"
    }
}
