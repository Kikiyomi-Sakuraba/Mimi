//! A preview is immutable. Going back, changing a directory or closing this
//! dialog discards it. Only an explicit click on the preview can apply changes.
use super::*;
use crate::i18n::t as tr;
use std::{
    path::PathBuf,
    sync::mpsc::{Receiver, TryRecvError},
};
use store::repair::{self, Plan};

#[derive(Default)]
pub(super) struct RepairState {
    roots: Option<Receiver<Vec<PathBuf>>>,
    paths: Vec<PathBuf>,
    selected: usize,
    dest: Option<PathBuf>,
    saved: bool,
    allow_unknown: bool,
    omitted: usize,
    pending: Option<Receiver<Result<Plan, String>>>,
    preview: Option<Plan>,
    verifying: bool,
}

pub(super) fn draw(f: &mut Form<'_, '_, '_>, w: f32, h: f32) {
    let state = &f.panel.repair;
    if let Some(plan) = &state.preview {
        let unknown = if state.omitted > 0 {
            trf!(
                "{} ファイルを除外しました。戻ると対象に含められます。",
                state.omitted
            )
        } else if plan.unknown > 0 {
            trf!(
                "{} ファイルは相対パスだけで一致。移転先をご確認ください。",
                plan.unknown
            )
        } else {
            tr("なし").into()
        };
        let lines = [
            (tr("移転前"), plan.old.display().to_string()),
            (tr("移転先"), plan.new.display().to_string()),
            (
                tr("修正対象"),
                trf!(
                    "{} ファイル　・　キュー {} 行　・　保存項目 {} 行",
                    plan.count,
                    plan.queue,
                    plan.saved
                ),
            ),
            (
                tr("除外"),
                trf!(
                    "{} ファイル（見つからない、記録と一致しない等）",
                    plan.skipped
                ),
            ),
            (tr("照合情報なし"), unknown),
        ];
        let count = plan.count;
        for (j, (name, val)) in lines.iter().enumerate() {
            let y = 86. + 56. * j as f32;
            f.text(23., y, 13., name, true, 112.);
            f.text(143., y, 13., val, false, w - 162.);
        }
        f.text(
            23.,
            374.,
            13.,
            tr("変更前のデータを NativeData 内の Backups に保存します。音源自体は変更しません。"),
            true,
            w - 46.,
        );
        f.button(23., h - 54., 113., tr("戻る"), Alt, false);
        if count > 0 {
            f.button(
                w - 181.,
                h - 54.,
                158.,
                tr("参照先を修正"),
                Section(3),
                true,
            )
        }
        return;
    }
    if state.roots.is_some() || state.pending.is_some() {
        f.text(
            23.,
            105.,
            15.,
            if state.verifying {
                tr("変更前に再確認しています…")
            } else {
                tr("ファイルの参照先を確認しています…")
            },
            true,
            w - 46.,
        );
        return;
    }
    let n = state.paths.len();
    if n == 0 {
        f.text(
            23.,
            105.,
            14.,
            tr("参照切れのローカル音源は見つかりませんでした。"),
            false,
            w - 46.,
        );
        f.button(w - 135., h - 54., 112., tr("閉じる"), Close, true);
        return;
    }
    let current = state.selected;
    f.panel.offset = f.panel.offset.min(n.saturating_sub(6));
    let items = state
        .paths
        .iter()
        .enumerate()
        .skip(f.panel.offset)
        .take(6)
        .map(|(k, s)| (k, s.display().to_string()))
        .collect::<Vec<_>>();
    let target = state
        .dest
        .as_ref()
        .map(|v| v.display().to_string())
        .unwrap_or_else(|| tr("移転先のフォルダーを選択…").into());
    let saved = state.saved;
    let unknown = state.allow_unknown;
    f.text(
        23.,
        74.,
        13.,
        tr("見つからない音源の移転前フォルダーを選択します。ホイールで一覧を移動できます。"),
        true,
        w - 45.,
    );
    for (j, (k, name)) in items.iter().enumerate() {
        f.button(
            23.,
            94. + 38. * j as f32,
            w - 46.,
            name,
            Pick(*k),
            *k == current,
        )
    }
    f.button(23., 336., w - 46., &target, Section(0), false);
    f.switch(
        23.,
        382.,
        w - 46.,
        tr("保存済みのプレイリストとセットも修正する"),
        Section(1),
        saved,
    );
    f.switch(
        23.,
        424.,
        w - 46.,
        tr("サイズ・更新日時を記録していない音源も相対パスで照合する"),
        Section(2),
        unknown,
    );
    f.footer(w, h, tr("確認する"))
}
impl App<'_> {
    pub(super) fn start_repair(&mut self) {
        self.show(Repair);
        self.panel.repair.roots = Some(repair::roots(&self.player, &self.store))
    }
    pub(super) fn repair_action(&mut self, c: Cmd) {
        let st = &mut self.panel.repair;
        if st.pending.is_some() || st.roots.is_some() {
            return;
        }
        if st.preview.is_some() {
            match c {
                Section(3) => {
                    if let Some(plan) = st.preview.take() {
                        st.verifying = true;
                        st.pending = Some(repair::verify(plan))
                    }
                }
                Alt => st.preview = None,
                _ => (),
            }
            return;
        }
        match c {
            Pick(k) if k < st.paths.len() => st.selected = k,
            Section(0) => {
                #[cfg(windows)]
                let dest = rfd::FileDialog::new()
                    .set_parent(self.window())
                    .set_title(tr("移転先のフォルダーを選択"))
                    .pick_folder();
                #[cfg(not(windows))]
                let dest = crate::pick(self.window())
                    .first()
                    .and_then(|p| p.parent().map(|p| p.to_owned()));
                if dest.is_some() {
                    self.panel.repair.dest = dest
                }
            }
            Section(1) => st.saved ^= true,
            Section(2) => st.allow_unknown ^= true,
            Apply => {
                if let Some(old) = st.paths.get(st.selected) {
                    if let Some(dest) = &st.dest {
                        st.verifying = false;
                        st.pending = Some(repair::preview(
                            &self.player,
                            &self.store,
                            old.clone(),
                            dest.clone(),
                            st.saved,
                        ))
                    } else {
                        self.panel.error = tr("移転先を選択してください").into()
                    }
                }
            }
            _ => (),
        }
    }
    pub(crate) fn repair_tick(&mut self) -> bool {
        let st = &mut self.panel.repair;
        if let Some(rx) = &st.roots {
            match rx.try_recv() {
                Err(TryRecvError::Empty) => return false,
                Ok(paths) => st.paths = paths,
                Err(_) => self.panel.error = tr("確認できませんでした").into(),
            }
            st.roots = None;
            return true;
        }
        let Some(rx) = &st.pending else { return false };
        let result = match rx.try_recv() {
            Err(TryRecvError::Empty) => return false,
            Err(_) => Err(tr("再確認できませんでした").into()),
            Ok(res) => res,
        };
        st.pending = None;
        match result {
            Err(e) => self.panel.error = e,
            Ok(mut plan) if !st.verifying => {
                st.omitted = if st.allow_unknown {
                    0
                } else {
                    plan.exclude_unknown()
                };
                st.preview = Some(plan)
            }
            Ok(plan) => match repair::apply(plan, &mut self.player, &mut self.store) {
                Err(e) => self.panel.error = e,
                Ok(n) => {
                    self.end_panel();
                    self.notify(trf!("{n} 件の参照先を修正しました", n = n));
                    self.hits.clear()
                }
            },
        }
        true
    }
}
