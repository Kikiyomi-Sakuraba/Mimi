//! Independent one-level folders for playlists and sets. Empty string denotes the inbox.
use super::{Data, Item, Lane, Snapshot, Store};
use crate::i18n::t as tr;
use crate::player::{Collection, Pane, Player};
use std::collections::HashSet;

impl Item {
    pub fn source(&self) -> Option<Collection> {
        (!self.set && self.id != 0).then(|| Collection {
            id: self.id,
            name: self.name.clone(),
            folder: self.folder.clone(),
        })
    }
}

impl Data {
    fn source(&self, id: u64) -> Option<Collection> {
        self.items.iter().find(|item| item.id == id)?.source()
    }
    pub fn sync_collections(&self, player: &mut Player) {
        player.sync_sources(|id| self.source(id));
    }

    pub fn sync_folders(&mut self) {
        // Old Native profiles and imported entries do not carry a native ID.
        // Assign in catalog order, preserving every existing unique ID.
        let mut reserved = self.items.iter().map(|v| v.id).collect::<HashSet<_>>();
        let mut seen = HashSet::new();
        let mut next = 1u64;
        for item in &mut self.items {
            if item.id == 0 || !seen.insert(item.id) {
                while reserved.contains(&next) {
                    next += 1;
                }
                item.id = next;
                reserved.insert(next);
            }
        }
        for set in [false, true] {
            let list = &mut self.folders[usize::from(set)];
            let mut seen = HashSet::new();
            list.retain(|s| !s.is_empty() && s != "未分類" && seen.insert(s.clone()));
            for item in self.items.iter_mut().filter(|v| v.set == set) {
                if item.folder == "未分類" {
                    item.folder.clear()
                }
                if !item.folder.is_empty() && seen.insert(item.folder.clone()) {
                    list.push(item.folder.clone())
                }
            }
        }
    }
    pub fn folder_names(&self, set: bool) -> &[String] {
        &self.folders[usize::from(set)]
    }
    pub fn folder_edit(
        &mut self,
        set: bool,
        old: Option<&str>,
        new: &str,
    ) -> Result<(), &'static str> {
        let new = new.trim();
        let names = &mut self.folders[usize::from(set)];
        if new.is_empty()
            || new == "未分類"
            || new.encode_utf16().count() > 80
            || new.chars().any(char::is_control)
        {
            return Err(tr(
                "フォルダー名を 1 ～ 80 文字で指定してください。未分類は予約名です",
            ));
        }
        if names.iter().any(|s| s == new) {
            return Err(tr("同じ名前のフォルダーがあります"));
        }
        if let Some(old) = old {
            let slot = names
                .iter_mut()
                .find(|s| *s == old)
                .ok_or(tr("フォルダーがありません"))?;
            *slot = new.into();
            for v in self
                .items
                .iter_mut()
                .filter(|v| v.set == set && v.folder == old)
            {
                v.folder = new.into()
            }
        } else {
            names.push(new.into())
        }
        Ok(())
    }
    pub fn folder_delete(&mut self, set: bool, name: &str) -> Result<(), &'static str> {
        if name.is_empty()
            || !self.folder_names(set).iter().any(|n| n == name)
            || self.items.iter().any(|i| i.set == set && i.folder == name)
        {
            return Err(tr("空のフォルダーだけ削除できます"));
        }
        self.folders[usize::from(set)].retain(|s| s != name);
        Ok(())
    }
    pub fn move_item(&mut self, k: usize, folder: &str) -> Result<(), &'static str> {
        let v = self.items.get(k).ok_or(tr("項目がありません"))?;
        if self
            .items
            .iter()
            .enumerate()
            .any(|(j, i)| j != k && i.set == v.set && i.folder == folder && i.name == v.name)
        {
            return Err(tr("移動先に同じ名前の項目があります"));
        }
        self.items[k].folder = folder.into();
        Ok(())
    }
}
pub enum Edit {
    Save {
        pane: Option<usize>,
        overwrite: Option<usize>,
        name: String,
        folder: String,
        eq: bool,
    },
    Label {
        index: usize,
        name: String,
        folder: String,
    },
    Move {
        index: usize,
        folder: String,
    },
    Remove(usize),
    Folder {
        set: bool,
        old: Option<String>,
        name: String,
    },
    RemoveFolder {
        set: bool,
        name: String,
    },
}

const DUPLICATE: &str = "同じフォルダーに同名の項目があります";
const MISSING: &str = "項目が見つかりません";
fn check_name(name: &str, folder: &str, limit: usize) -> Result<(), &'static str> {
    if name.trim().is_empty()
        || name.trim() != name
        || name.encode_utf16().count() > limit
        || name.chars().any(char::is_control)
    {
        return Err(tr("名前の入力と文字数を確認してください"));
    }
    if folder.trim() != folder
        || folder == "未分類"
        || folder.encode_utf16().count() > 80
        || folder.chars().any(char::is_control)
    {
        return Err(tr("フォルダー名は 80 文字以内で指定してください"));
    }
    Ok(())
}

impl Lane {
    // A playlist carries a queue and, optionally, one EQ. The pane's other
    // controls and playhead never become part of its saved settings.
    fn playlist(p: &Pane, eq: bool) -> Self {
        let mut lane = Lane::from(&Pane::default(), false);
        lane.tracks = p.queue.clone();
        lane.demo = p.demo;
        lane.no_eq = !eq;
        if eq {
            lane.eq.gains = p.eq;
            lane.eq.on = p.eq_on;
            lane.base = lane.eq;
        }
        lane
    }
}

impl Store {
    /// Commit names, associations and the new snapshot together. If writing
    /// fails, roll back just the affected entry and leave the editor open.
    pub fn change_catalog(&mut self, p: &mut Player, edit: Edit) -> Result<(), String> {
        if !self.available() || self.legacy {
            return Err(tr("保存先を確認してください").into());
        }
        enum Rollback {
            Inserted,
            Replace(usize, Item),
            Deleted(usize, Item),
            Label(usize, String, String),
            Folder(bool, String, String),
            None,
        }
        let data = &mut self.data;
        let previous_folders = data.folders.clone();
        let previous_sources = p.panes.each_ref().map(|pane| pane.collection.clone());
        let mut link = None;
        let undo = match edit {
            Edit::Save {
                pane,
                overwrite,
                name,
                folder,
                eq,
            } => {
                let set = pane.is_none();
                check_name(&name, &folder, if set { 80 } else { 150 })?;
                let matching = data
                    .items
                    .iter()
                    .position(|v| v.set == set && v.name == name && v.folder == folder);
                if matching != overwrite {
                    return Err(tr(DUPLICATE).into());
                }
                let snapshot = if let Some(i) = pane {
                    let source = p.panes.get(i).ok_or(tr(MISSING))?;
                    if source.queue.is_empty() {
                        return Err(tr("キューが空です").into());
                    }
                    Snapshot {
                        lanes: vec![Lane::playlist(source, eq)],
                        count: 1,
                        master: None,
                    }
                } else {
                    if p.panes[..p.count].iter().all(|pane| pane.queue.is_empty()) {
                        return Err(tr("音源を追加してから保存してください").into());
                    }
                    Snapshot::from(p, false)
                };
                let mut item = Item {
                    id: 0,
                    name,
                    folder,
                    set,
                    data: snapshot,
                };
                let index = overwrite.unwrap_or(data.items.len());
                link = pane.map(|i| (i, index));
                if let Some(index) = overwrite {
                    let slot = &mut data.items[index];
                    item.id = slot.id;
                    Rollback::Replace(index, std::mem::replace(slot, item))
                } else {
                    data.items.push(item);
                    Rollback::Inserted
                }
            }
            Edit::Label {
                index,
                name,
                folder,
            } => {
                check_name(&name, &folder, 150)?;
                let old = data.items.get(index).ok_or(tr(MISSING))?;
                if data.items.iter().enumerate().any(|(j, item)| {
                    j != index && item.set == old.set && item.folder == folder && item.name == name
                }) {
                    return Err(tr(DUPLICATE).into());
                }
                let item = &mut data.items[index];
                Rollback::Label(
                    index,
                    std::mem::replace(&mut item.name, name),
                    std::mem::replace(&mut item.folder, folder),
                )
            }
            Edit::Move { index, folder } => {
                let old = data.items.get(index).ok_or(tr(MISSING))?;
                if !folder.is_empty() && !data.folder_names(old.set).contains(&folder) {
                    return Err(tr(MISSING).into());
                }
                let undo = Rollback::Label(index, old.name.clone(), old.folder.clone());
                data.move_item(index, &folder)?;
                undo
            }
            Edit::Remove(index) => {
                if index >= data.items.len() {
                    return Err(tr(MISSING).into());
                }
                Rollback::Deleted(index, data.items.remove(index))
            }
            Edit::Folder { set, old, name } => {
                if old.as_ref() == Some(&name) {
                    return Ok(());
                }
                let name = name.trim().to_owned();
                data.folder_edit(set, old.as_deref(), &name)?;
                old.map_or(Rollback::None, |source| Rollback::Folder(set, source, name))
            }
            Edit::RemoveFolder { set, name } => {
                data.folder_delete(set, &name)?;
                Rollback::None
            }
        };
        data.sync_folders();
        if let Some((i, k)) = link {
            p.panes[i].collection = data.items[k].source();
        }
        for pane in &mut p.panes {
            if let Some(c) = &pane.collection {
                pane.collection = data.source(c.id);
            }
        }
        if let Err(e) = self.save(p) {
            let data = &mut self.data;
            match undo {
                Rollback::Inserted => {
                    data.items.pop();
                }
                Rollback::Replace(i, original) => data.items[i] = original,
                Rollback::Deleted(i, original) => data.items.insert(i, original),
                Rollback::Label(i, name, folder) => {
                    data.items[i].name = name;
                    data.items[i].folder = folder;
                }
                Rollback::Folder(set, old, new) => {
                    for item in data
                        .items
                        .iter_mut()
                        .filter(|v| v.set == set && v.folder == new)
                    {
                        item.folder.clone_from(&old);
                    }
                }
                Rollback::None => {}
            }
            data.folders = previous_folders;
            for (pane, old) in p.panes.iter_mut().zip(previous_sources) {
                pane.collection = old;
            }
            return Err(trf!("保存できませんでした　{e}", e = e));
        }
        self.data.sync_collections(p);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{super::*, Edit};

    fn model() -> Player {
        Player::with_mixer(Err("test".into()))
    }
    fn with_store(test: impl FnOnce(&mut Store, &mut Player)) {
        let mut store = Store::open(true);
        let dir = env::temp_dir().join(format!(
            "mimi-catalog-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        store.dir = dir.clone();
        store.lock = Some(File::create(dir.join("session.lock")).unwrap());
        test(&mut store, &mut model());
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }
    fn save(pane: Option<usize>, overwrite: Option<usize>) -> Edit {
        Edit::Save {
            pane,
            overwrite,
            name: "夜".into(),
            folder: "空".into(),
            eq: true,
        }
    }
    #[test]
    fn save_rename_and_delete_sync_hidden_panes_history_and_session() {
        with_store(|s, p| {
            assert!(s.change_catalog(p, save(Some(0), None)).is_err());
            assert!(s.change_catalog(p, save(None, None)).is_err());
            p.add(0, vec!["a.flac".into()], false);
            s.change_catalog(p, save(Some(0), None)).unwrap();
            let id = s.data.items[0].id;
            assert_ne!(id, 0);
            assert_eq!(s.data.items[0].source(), p.panes[0].collection);
            p.panes[0].queue[0].alias = "new".into();
            assert!(s.change_catalog(p, save(Some(0), None)).is_err());
            assert_eq!(s.data.items[0].data.lanes[0].tracks[0].alias, "");
            s.change_catalog(p, save(Some(0), Some(0))).unwrap();
            assert_eq!(s.data.items[0].id, id);
            assert_eq!(s.data.items[0].data.lanes[0].tracks[0].alias, "new");
            s.data.items[0].data.lanes[0].load(p, 2, true);
            p.panes[2].collection = s.data.items[0].source();
            p.clear(0);
            assert!(p.panes[0].collection.is_none());
            s.change_catalog(
                p,
                Edit::Label {
                    index: 0,
                    name: "雨".into(),
                    folder: "風".into(),
                },
            )
            .unwrap();
            s.change_catalog(
                p,
                Edit::Move {
                    index: 0,
                    folder: "空".into(),
                },
            )
            .unwrap();
            s.change_catalog(
                p,
                Edit::Folder {
                    set: false,
                    old: Some("空".into()),
                    name: "音".into(),
                },
            )
            .unwrap();
            p.undo();
            for i in [0, 2] {
                let source = p.panes[i].collection.as_ref().unwrap();
                assert_eq!(source.id, id);
                assert_eq!(source.name, "雨");
                assert_eq!(source.folder, "音");
            }
            s.save(p).unwrap();
            s.data = read(&s.dir.join("native.v1.json")).unwrap();
            *p = model();
            s.restore(p);
            assert_eq!(p.panes[0].collection, s.data.items[0].source());
            assert_eq!(p.panes[2].collection, s.data.items[0].source());
            p.clear(0);
            s.change_catalog(p, Edit::Remove(0)).unwrap();
            p.undo();
            assert_eq!(p.panes[0].queue[0].alias, "new");
            assert!(p.panes[0].collection.is_none());
            assert!(p.panes[2].collection.is_none());
        });
    }
    #[test]
    fn failed_write_rolls_back_catalog_and_pane_source() {
        with_store(|s, p| {
            p.add(0, vec!["a.flac".into()], false);
            s.change_catalog(p, save(Some(0), None)).unwrap();
            let before = serde_json::to_vec(&s.data).unwrap();
            let source = p.panes[0].collection.clone();
            s.dir.push("not-created");
            p.panes[0].queue[0].alias = "changed".into();
            for edit in [
                save(None, None),
                save(Some(0), Some(0)),
                Edit::Move {
                    index: 0,
                    folder: String::new(),
                },
                Edit::Folder {
                    set: false,
                    old: Some("空".into()),
                    name: "山".into(),
                },
                Edit::Remove(0),
            ] {
                assert!(s.change_catalog(p, edit).is_err());
                assert_eq!(before, serde_json::to_vec(&s.data).unwrap());
                assert_eq!(p.panes[0].collection, source);
            }
        });
    }
    #[test]
    fn playlists_keep_transport_and_respect_optional_and_file_eq() {
        let mut p = model();
        p.add(2, vec![env::current_exe().unwrap()], false);
        p.panes[2].params.gain = 0.6;
        p.panes[2].eq[2] = 5.;
        p.apply(2);
        let no_eq = Lane::playlist(&p.panes[2], false);
        let eq = Lane::playlist(&p.panes[2], true);
        assert_eq!(no_eq.eq, Equalizer::default());
        p.panes[2].params.gain = 0.4;
        p.panes[2].eq[2] = 2.;
        p.apply(2);
        no_eq.load(&mut p, 2, true);
        assert_eq!(p.panes[2].eq[2], 2.);
        assert_eq!(p.panes[2].params.gain, 0.4);
        p.toggle_remember(2);
        eq.load(&mut p, 2, true);
        assert_eq!(p.panes[2].eq[2], 2.);
        assert_eq!(p.panes[2].base.gains[2], 5.);
        p.toggle_remember(2);
        assert_eq!(p.panes[2].eq[2], 5.);
    }
    #[test]
    fn sets_capture_visible_snapshots_only_and_playback_stays_paused() {
        with_store(|s, p| {
            p.add(0, vec!["a.flac".into()], false);
            p.add(2, vec!["c.flac".into()], false);
            s.change_catalog(p, save(Some(0), None)).unwrap();
            p.panes[0].state.playing = true;
            p.resume[1] = true;
            p.panes[0].remember = true;
            s.change_catalog(p, save(None, None)).unwrap();
            let set = &s.data.items[1].data;
            assert_eq!(set.lanes.len(), 2);
            assert!(!set.lanes[0].remember);
            assert!(set.lanes[0].collection.is_none());
            assert!(set.master.is_none());
            assert!(!set.lanes[1].playing);
            p.set_master(0.2);
            set.load(p, false);
            assert!(p.panes[0].collection.is_none());
            assert_eq!(p.panes[2].queue.len(), 1);
            assert_eq!(p.master, 0.2);
            assert_eq!(p.resume, [true, false, false]);
            assert!(!p.panes[0].state.playing);
        });
    }
    #[test]
    fn old_entries_and_imports_get_distinct_ids() {
        with_store(|s, p| {
            p.add(0, vec!["a.flac".into()], false);
            s.change_catalog(p, save(Some(0), None)).unwrap();
            let mut old = serde_json::to_value(&s.data.items[0]).unwrap();
            old.as_object_mut().unwrap().remove("id");
            s.data.items.insert(0, serde_json::from_value(old).unwrap());
            s.data.items.push(s.data.items[1].clone());
            s.data.sync_folders();
            assert_eq!(
                s.data.items.iter().map(|v| v.id).collect::<Vec<_>>(),
                [2, 1, 3]
            );
        });
    }

    #[test]
    fn categories_and_empty_folders_survive_moves() {
        let mut d = Data::default();
        for (folder, set) in [("雨", true), ("雨", false), ("", true)] {
            d.items.push(Item {
                id: 0,
                name: "夜".into(),
                folder: folder.into(),
                set,
                data: Snapshot {
                    count: 1,
                    lanes: vec![],
                    master: None,
                },
            });
        }
        d.sync_folders();
        d.folder_edit(true, Some("雨"), "森").unwrap();
        assert_eq!(d.items[0].folder, "森");
        assert_eq!(d.items[1].folder, "雨");
        assert!(d.move_item(2, "森").is_err());
        assert!(d.folder_delete(true, "森").is_err());
        d.folder_edit(true, None, "空").unwrap();
        d.move_item(0, "空").unwrap();
        d.folder_delete(true, "森").unwrap();
        assert!(d.folder_edit(true, None, "空").is_err());
        assert_eq!(d.folder_names(true), ["空"]);
        assert_eq!(d.folder_names(false), ["雨"]);
    }
}
