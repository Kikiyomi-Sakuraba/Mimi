//! The catalog is metadata only. Playback changes on an explicit load.
use super::*;
use crate::i18n::t as tr;
use crate::view::Icon;
use std::collections::HashMap;
use store::{catalog::Edit as Change, Data};

fn folder(data: &Data, set: bool, j: usize) -> Option<&str> {
    match j {
        0 => None,
        1 => Some(""),
        _ => data.folder_names(set).get(j - 2).map(String::as_str),
    }
}

fn label(name: &str) -> &str {
    if name.is_empty() {
        tr("未分類")
    } else {
        name
    }
}

pub(super) fn fields(
    app: &App<'_>,
    pane: Option<usize>,
    index: Option<usize>,
) -> Result<Vec<String>, &'static str> {
    if !app.store.available() || app.store.legacy {
        return Err(tr("この起動では保存できません"));
    }
    if let Some(k) = index {
        let item = app.store.data.items.get(k).ok_or(tr("項目がありません"))?;
        return Ok(vec![item.name.clone(), item.folder.clone()]);
    }
    let pane = pane
        .and_then(|i| app.player.panes.get(i))
        .ok_or(tr("ペインがありません"))?;
    let first = pane.queue.first().ok_or(tr("キューが空です"))?;
    if let Some(source) = &pane.collection {
        return Ok(vec![source.name.clone(), source.folder.clone()]);
    }
    let mut count = 0;
    let name = view::name(first, crate::i18n::current())
        .chars()
        .take_while(|c| {
            count += c.len_utf16();
            count <= 150
        })
        .collect();
    let folder = folder(&app.store.data, false, app.panel.folder)
        .unwrap_or_default()
        .to_owned();
    Ok(vec![name, folder])
}

fn target(f: &mut Form<'_, '_, '_>, cmd: Cmd, rect: [f32; 4]) -> bool {
    let [x, y, w, h] = rect;
    let x = f.origin.0 + x;
    let y = f.origin.1 + y;
    f.target(cmd, [x, y, w, h])
}

fn tool(f: &mut Form<'_, '_, '_>, x: f32, y: f32, cmd: Cmd, icon: Icon) {
    let hot = target(f, cmd, [x, y, 34., 34.]);
    let x = f.origin.0 + x;
    let y = f.origin.1 + y;
    if hot {
        f.pen.round(x, y, 34., 34., 6., blend(f.bg, f.accent, 0.17));
    }
    icon.draw(f.pen, x + 17., y + 17., 17., if hot { f.fg } else { f.sub });
}

fn bar(f: &mut Form<'_, '_, '_>, x: f32, y: f32, h: f32, first: usize, total: usize, rows: usize) {
    if total <= rows {
        return;
    }
    let thumb = (h * rows as f32 / total as f32).max(16.);
    let offset = (h - thumb) * first as f32 / (total - rows) as f32;
    f.pen.round(
        f.origin.0 + x,
        f.origin.1 + y + offset,
        3.,
        thumb,
        1.5,
        blend(f.bg, f.sub, 0.6),
    );
}

pub(super) fn draw(f: &mut Form<'_, '_, '_>, data: &Data, app: &Player, i: Option<usize>, w: f32) {
    let set = i.is_none();
    let source = i
        .and_then(|n| app.panes[n].collection.as_ref())
        .map(|s| s.id);
    let n = data.folder_names(set).len() + 2;
    f.panel.folder_count = n;
    f.panel.folder_offset = f.panel.folder_offset.min(n.saturating_sub(7));
    f.panel.folder = f.panel.folder.min(n - 1);
    let current = folder(data, set, f.panel.folder);
    let shift = if set { 48. } else { 0. };
    if set {
        let hint = trf!(
            "「{}」に保存するセット名",
            label(current.unwrap_or_default())
        );
        f.field(22., 62., 479., 1, &hint);
        f.button(513., 63., 133., tr("セットを保存"), Alt, true);
    }
    f.field(
        22.,
        62. + shift,
        if set { 479. } else { 339. },
        0,
        tr("名前で検索"),
    );
    if !set {
        f.button(513., 63., 133., tr("この列を保存"), Alt, true);
    }
    f.button(
        if set { 513. } else { 371. },
        63. + shift,
        if set { 133. } else { 130. },
        tr("＋ フォルダー"),
        Section(0),
        false,
    );

    let search = f.panel.fields[0].trim().to_lowercase();
    let mut counts = HashMap::<&str, usize>::new();
    let mut all = 0;
    let mut hits = Vec::new();
    for (k, v) in data.items.iter().enumerate().filter(|(_, v)| v.set == set) {
        all += 1;
        *counts.entry(&v.folder).or_default() += 1;
        if current.is_none_or(|s| s == v.folder)
            && (search.is_empty() || v.name.to_lowercase().contains(&search))
        {
            hits.push((k, v));
        }
    }
    let (x, y) = f.origin;
    let top = 114. + shift;
    f.pen
        .round(x + 20., y + top, 179., 328., 10., blend(f.bg, f.key, 0.8));
    for (r, j) in (f.panel.folder_offset..n).take(7).enumerate() {
        let name = folder(data, set, j);
        let count = name.map_or(all, |s| counts.get(s).copied().unwrap_or_default());
        let title = name.map_or(tr("すべて"), label);
        let yy = top + 6. + r as f32 * 38.;
        let active = f.panel.folder == j;
        let hot = target(f, FolderRow(j), [25., yy, 168., 36.]);
        let over = hot && f.panel.library_drag.is_some() && j > 0;
        if active || hot {
            let amount = if over {
                0.35
            } else if active {
                0.22
            } else {
                0.1
            };
            f.pen.round(
                x + 25.,
                y + yy,
                168.,
                36.,
                6.,
                blend(f.key, f.accent, amount),
            );
        }
        if over {
            f.pen.rect(x + 25., y + yy + 4., 3., 28., f.accent);
        }
        let icon = if j == 0 { Icon::Layers } else { Icon::Folder };
        icon.draw(
            f.pen,
            x + 42.,
            y + yy + 18.,
            16.,
            if active { f.fg } else { f.sub },
        );
        let text = count.to_string();
        let cw = f.pen.width(&text, 11., false).min(48.);
        f.text(58., yy + 18., 13., title, false, 118. - cw);
        f.text(185. - cw, yy + 18., 11., &text, true, cw + 2.);
    }
    bar(f, 195., top + 7., 262., f.panel.folder_offset, n, 7);
    if f.panel.folder >= 2 {
        f.button(27., top + 285., 88., tr("名前変更"), Section(1), false);
        if current.is_some_and(|name| !counts.contains_key(name)) {
            f.button(122., top + 285., 69., tr("削除"), Section(2), false);
        } else {
            f.text(133., top + 302., 12., tr("使用中"), true, 57.);
        }
    }

    f.panel.offset = f.panel.offset.min(hits.len().saturating_sub(6));
    if hits.is_empty() {
        let empty = if !search.is_empty() {
            tr("該当する名前はありません")
        } else if set {
            tr("セットがありません")
        } else {
            tr("プレイリストがありません")
        };
        let icon = if set { Icon::Layers } else { Icon::List };
        icon.draw(f.pen, x + 431., y + top + 126., 28., f.sub);
        f.pen
            .center(empty, x + 431., y + top + 166., 14., f.sub, false);
    }
    for (r, &(k, v)) in hits.iter().skip(f.panel.offset).take(6).enumerate() {
        let yy = top + r as f32 * 55.;
        let hot = target(f, Pick(k), [211., yy, 357., 52.]);
        let drag = f.panel.library_drag.is_some_and(|(j, _)| j == k);
        let linked = source == Some(v.id);
        if hot || drag || linked {
            let bg = blend(
                f.bg,
                f.accent,
                if drag {
                    0.25
                } else if hot {
                    0.15
                } else {
                    0.09
                },
            );
            f.pen.round(x + 212., y + yy, 356., 52., 7., bg);
        }
        if linked {
            f.pen.rect(x + 212., y + yy + 6., 3., 40., f.accent);
        }
        for a in 0..2 {
            for b in 0..3 {
                f.pen.round(
                    x + 223. + 5. * a as f32,
                    y + yy + 20. + 5. * b as f32,
                    2.,
                    2.,
                    1.,
                    f.sub,
                );
            }
        }
        let count: usize = v.data.lanes.iter().map(|l| l.tracks.len()).sum();
        f.pen
            .text(&v.name, x + 241., y + yy + 17., 14., f.fg, true, 239.);
        let mut detail = label(&v.folder).to_owned();
        if set {
            detail.push_str(&trf!("　・　{} ペイン", v.data.count));
        }
        f.text(241., yy + 37., 11.5, &detail, true, 238.);
        f.pen.center(
            &trf!("{count} 件", count = count),
            x + 524.,
            y + yy + 26.,
            12.,
            f.sub,
            false,
        );
        tool(f, 573., yy + 9., Rename(k), Icon::Edit);
        tool(f, 611., yy + 9., Delete(k), Icon::Trash);
        if r < 5 {
            f.pen.rect(x + 217., y + yy + 53., 428., 1., f.line);
        }
    }
    bar(f, 652., top, 326., f.panel.offset, hits.len(), 6);
    let note = if !f.panel.error.is_empty() {
        f.panel.error.clone()
    } else if set {
        trf!(
            "{} 件　　選ぶと停止状態で復元します。「すべて」で保存すると未分類に入ります。",
            hits.len()
        )
    } else {
        trf!(
            "{} 件　　選ぶとこのペインに開きます。左のフォルダーへドラッグして移動できます。",
            hits.len()
        )
    };
    f.text(
        22.,
        471. + shift,
        12.,
        &note,
        f.panel.error.is_empty(),
        w - 44.,
    );
}

pub(super) fn name(f: &mut Form<'_, '_, '_>, data: &Data, i: Option<usize>, w: f32, h: f32) {
    let saving = matches!(f.panel.page, Some(Name(Some(_), None)));
    f.text(22., 83., 14., tr("名前"), false, 92.);
    f.field(126., 65., w - 148., 0, tr("名前を入力"));
    f.text(22., 134., 14., tr("フォルダー"), false, 92.);
    f.field(126., 116., w - 148., 1, tr("未分類"));
    let names = data.folder_names(i.is_none());
    f.panel.folder_count = names.len() + 1;
    f.panel.folder_offset = f
        .panel
        .folder_offset
        .min((names.len() + 1).saturating_sub(6));
    for (row, j) in (f.panel.folder_offset..=names.len()).take(6).enumerate() {
        let name = if j == 0 { "" } else { &names[j - 1] };
        f.button(
            22. + (row % 2) as f32 * 224.,
            166. + (row / 2) as f32 * 40.,
            216.,
            label(name),
            FolderRow(j),
            f.panel.fields[1].trim() == name,
        );
    }
    bar(
        f,
        w - 15.,
        166.,
        114.,
        f.panel.folder_offset,
        names.len() + 1,
        6,
    );
    f.text(
        22.,
        301.,
        12.,
        tr("フォルダー名を入力して新規作成できます。"),
        true,
        w - 44.,
    );
    if saving {
        f.switch(
            22.,
            321.,
            w - 44.,
            tr("現在の EQ をリスト全体の設定として保存"),
            Section(3),
            !f.panel.omit_eq,
        );
        f.text(
            22.,
            372.,
            12.,
            tr("音源は元の場所を参照します。"),
            true,
            w - 44.,
        );
    }
    f.footer(w, h, tr("保存"));
}

impl App<'_> {
    fn catalog_change(&mut self, edit: Change) -> bool {
        if let Err(message) = self.store.change_catalog(&mut self.player, edit) {
            self.panel.error = message;
            return false;
        }
        self.panel.hits.clear();
        self.panel.error.clear();
        true
    }

    // Show the edited item in its new folder. Keep "all" selected when
    // the change was made from that view.
    fn after_edit(&mut self, set: bool, name: Option<&str>) {
        if let Some(name) = name {
            let j = self
                .store
                .data
                .folder_names(set)
                .iter()
                .position(|n| n == name)
                .map_or(1, |j| j + 2);
            self.panel.folder = j;
            self.panel.folder_offset = j.saturating_sub(6);
        }
        self.panel.offset = 0;
        self.panel.hits.clear();
        self.panel.set(0, String::new());
    }

    pub(crate) fn library_release(&mut self) {
        let Some((k, start)) = self.panel.library_drag.take() else {
            return;
        };
        let Some(Library(i)) = self.panel.page else {
            return;
        };
        let set = i.is_none();
        let dest = self.panel.hit(self.pointer);
        if dest == Some(Pick(k))
            && (start.0 - self.pointer.0).abs() + (start.1 - self.pointer.1).abs() < 8.
        {
            self.panel_action(Pick(k));
            return;
        }
        if let Some(FolderRow(j)) = dest {
            let Some(to) = folder(&self.store.data, set, j).map(str::to_owned) else {
                return;
            };
            if self
                .store
                .data
                .items
                .get(k)
                .is_none_or(|old| old.folder == to)
            {
                return;
            }
            if self.catalog_change(Change::Move {
                index: k,
                folder: to.clone(),
            }) {
                self.after_edit(set, (self.panel.folder != 0).then_some(to.as_str()));
            }
        }
    }

    pub(super) fn folder_action(&mut self, set: bool, edit: bool) {
        let old = if edit {
            self.panel
                .resume
                .as_ref()
                .and_then(|p| folder(&self.store.data, set, p.folder))
                .map(str::to_owned)
        } else {
            None
        };
        let name = self.panel.fields[0].trim().to_owned();
        if self.catalog_change(Change::Folder {
            set,
            old,
            name: name.clone(),
        }) {
            self.end_panel();
            self.after_edit(set, Some(&name));
        }
    }

    pub(super) fn library_action(&mut self, i: Option<usize>, c: Cmd) {
        let set = i.is_none();
        match c {
            FolderRow(k) => {
                self.panel.folder = k;
                self.panel.offset = 0;
                self.panel.hits.clear();
            }
            Section(0) => self.show(Folder(set, false)),
            Section(1) if self.panel.folder >= 2 => self.show(Folder(set, true)),
            Section(2) => {
                let Some(name) =
                    folder(&self.store.data, set, self.panel.folder).map(str::to_owned)
                else {
                    return;
                };
                if self.catalog_change(Change::RemoveFolder { set, name }) {
                    self.panel.folder = 0;
                    self.panel.folder_offset = 0;
                    self.after_edit(set, None);
                }
            }
            Alt if set => {
                let name = self.panel.fields[1].trim().to_owned();
                let folder = folder(&self.store.data, true, self.panel.folder)
                    .unwrap_or_default()
                    .to_owned();
                self.submit_item(i, None, name, folder);
            }
            Alt => self.show(Name(i, None)),
            Rename(k) => self.show(Name(i, Some(k))),
            Delete(k) => self.show(Check(Confirm::Delete(k))),
            Pick(k) => {
                let real = |p: &crate::player::Pane| !p.demo && !p.queue.is_empty();
                let Some(v) = self.store.data.items.get(k) else {
                    return;
                };
                let confirm = if let Some(i) = i {
                    real(&self.player.panes[i])
                } else {
                    self.player.panes[..v.data.count].iter().any(real)
                };
                if confirm {
                    self.show(Check(Confirm::Load(i, k)))
                } else {
                    self.open_item(i, k)
                }
            }
            _ => (),
        }
    }

    pub(super) fn name_action(&mut self, i: Option<usize>, index: Option<usize>, c: Cmd) {
        match c {
            FolderRow(j) => {
                let name = if j == 0 {
                    String::new()
                } else {
                    let Some(name) = self.store.data.folder_names(i.is_none()).get(j - 1) else {
                        return;
                    };
                    name.clone()
                };
                self.panel.set(1, name);
            }
            Section(3) => self.panel.omit_eq ^= true,
            Apply => {
                let name = self.panel.fields[0].trim().to_owned();
                let mut folder = self.panel.fields[1].trim().to_owned();
                if folder == "未分類" {
                    folder.clear();
                }
                self.submit_item(i, index, name, folder);
            }
            _ => (),
        }
    }

    fn submit_item(
        &mut self,
        i: Option<usize>,
        index: Option<usize>,
        name: String,
        folder: String,
    ) {
        if let Some(index) = index {
            if self.catalog_change(Change::Label {
                index,
                name,
                folder: folder.clone(),
            }) {
                self.end_panel();
                self.after_edit(
                    i.is_none(),
                    (self.panel.folder != 0).then_some(folder.as_str()),
                );
            }
            return;
        }
        if let Some(other) = self
            .store
            .data
            .items
            .iter()
            .position(|v| v.name == name && v.folder == folder && v.set == i.is_none())
        {
            self.show(Check(Confirm::Replace(i, other)));
        } else {
            self.save_item(i, None, name, folder)
        }
    }

    pub(super) fn save_item(
        &mut self,
        i: Option<usize>,
        overwrite: Option<usize>,
        name: String,
        folder: String,
    ) {
        let eq = !self.panel.omit_eq;
        if self.catalog_change(Change::Save {
            pane: i,
            overwrite,
            name: name.clone(),
            folder,
            eq,
        }) {
            self.end_panel();
            if matches!(self.panel.page, Some(Library(_))) {
                self.end_panel();
            }
            self.notify(trf!("「{name}」を保存しました", name = name));
        }
    }

    pub(super) fn delete_item(&mut self, index: usize) {
        if self.catalog_change(Change::Remove(index)) {
            self.panel.library_drag = None;
        }
    }

    pub(super) fn open_item(&mut self, i: Option<usize>, k: usize) {
        let Some(item) = self.store.data.items.get(k) else {
            return;
        };
        if let Some(i) = i {
            item.data.lanes[0].load(&mut self.player, i, true);
            self.player.panes[i].collection = item.source();
        } else {
            let count = item.data.count;
            self.change_count(count);
            self.store.data.items[k].data.load(&mut self.player, false);
            self.notify(tr("停止状態でセットを復元しました"));
        }
        self.end_panel();
        self.hits.clear();
        self.schedule();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn manager_uses_names_only_and_keeps_rows_and_tools_reachable() {
        let mut store = Store::open(true);
        let mut p = Player::with_mixer(Err("test".into()));
        p.add(0, vec!["Rain.flac".into()], false);
        for (j, (set, name, folder)) in [
            (false, "Rain beats", "A"),
            (false, "Quiet", "B"),
            (true, "Rain", "A"),
            (false, "Evening rain", "B"),
        ]
        .into_iter()
        .enumerate()
        {
            store.data.items.push(store::Item {
                id: j as u64 + 1,
                name: name.into(),
                folder: folder.into(),
                set,
                data: store::Snapshot::from(&p, false),
            });
        }
        store.data.sync_folders();
        let mapped = crate::paint::system_fonts();
        if mapped.is_empty() {
            return;
        }
        let mut fonts = crate::paint::Fonts::new(&mapped);
        let mut pixels = tiny_skia::Pixmap::new(680, 600).unwrap();
        let mut render = |panel: &mut Panel| {
            let mut pen = Pen {
                pix: pixels.as_mut(),
                fonts: &mut fonts,
                s: 1.,
            };
            super::super::draw(
                panel,
                &mut pen,
                &p,
                &store,
                &Timers::default(),
                crate::updates::Status::Idle,
                (0., 0.),
                (680., 600.),
                false,
            );
            let mut picks = vec![];
            for &(cmd, [x, y, w, h]) in &panel.hits {
                assert!(x >= 0. && y >= 0. && x + w <= 680. && y + h <= 600.);
                assert!(panel.hit((x + w * 0.5, y + h * 0.5)) == Some(cmd));
                if let Pick(k) = cmd {
                    picks.push(k);
                }
            }
            picks
        };
        let mut panel = Panel::new(Library(Some(0)), vec!["rAIn".into()]);
        assert_eq!(render(&mut panel), [0, 3]);
        let anchor = panel.anchor;
        panel.folder = 3;
        assert_eq!(render(&mut panel), [3]);
        assert_eq!(anchor, panel.anchor);
        assert!(panel.key(KeyCode::Enter, None, false, false) == Some(Pick(3)));
        let mut panel = Panel::new(Library(None), vec!["".into(), "Rain".into()]);
        assert_eq!(render(&mut panel), [2]);
        panel.focus(1);
        assert!(panel.key(KeyCode::Enter, None, false, false) == Some(Alt));
        let mut panel = Panel::new(Name(Some(0), None), vec!["Rain".into(), "B".into()]);
        assert!(render(&mut panel).is_empty());
        assert!(panel.hits.iter().any(|h| h.0 == Section(3)));
        assert!(!panel.omit_eq);
    }
}
