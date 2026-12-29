//! Queue actions keep the selection intact while navigating a destination.
use super::*;
use crate::i18n::t as tr;
use std::time::{Duration, Instant};
use view::Icon;
const HOVER: Duration = Duration::from_millis(280);
pub(super) const FILES: usize = 20;
const FOLDER: usize = 21;
pub(super) const VIDEOS: usize = 22;

const MOVE: usize = 14;
const COPY: usize = 15;
const BACK: usize = 16;
const MOVE_LABEL: &str = "別のペインへ移動";
const COPY_LABEL: &str = "別のペインへコピー";

struct Entry {
    action: usize,
    icon: Icon,
    label: &'static str,
    divider: bool,
}

fn rows(app: &Player, i: usize, k: usize, branch: usize) -> Vec<Entry> {
    let mut items = Vec::with_capacity(8);
    let Some(p) = app.panes.get(i).filter(|_| i < app.count) else {
        return items;
    };
    let Some(t) = p.queue.get(k) else {
        return items;
    };
    let mut add = |action, icon, label, divider| {
        items.push(Entry {
            action,
            icon,
            label,
            divider,
        })
    };
    if matches!(branch, MOVE | COPY) {
        let copy = branch == COPY;

        for (dest, label) in [tr("ペイン 1"), tr("ペイン 2"), tr("ペイン 3")]
            .into_iter()
            .take(app.count)
            .enumerate()
        {
            if dest != i {
                add(
                    if copy { 8 + dest } else { 5 + dest },
                    Icon::List,
                    label,
                    false,
                );
            }
        }
        return items;
    }
    let single = p.selected.len() <= 1;
    if single {
        if p.row_error(k).is_some() {
            add(2, Icon::Folder, tr("ファイルを再指定"), false)
        } else if k == p.index && p.running() {
            add(0, Icon::Pause, tr("一時停止"), false)
        } else {
            add(0, Icon::Play, tr("再生"), false)
        }
        add(1, Icon::Edit, tr("表示名・再生範囲を編集"), false)
    }
    add(3, Icon::Layers, tr("複製して追加"), false);
    if app.count > 1 {
        add(MOVE, Icon::Swap, tr(MOVE_LABEL), true);
        add(COPY, Icon::Layers, tr(COPY_LABEL), false)
    }
    if single && t.is_web() {
        add(13, Icon::Browser, tr("ブラウザーで開く"), true);
        #[cfg(windows)]
        add(12, Icon::Layers, tr("URLをコピー"), false);
    }
    #[cfg(windows)]
    if single && !t.is_web() && crate::art::demo_index(&t.path).is_none() {
        let missing = p.row_error(k) == Some("見つかりません");
        if !missing {
            add(11, Icon::Folder, tr("エクスプローラーで表示"), true)
        }
        add(12, Icon::Layers, tr("ファイルパスをコピー"), missing)
    }
    add(4, Icon::Close, tr("キューから外す"), true);
    items
}

pub(super) fn draw(
    panel: &mut Panel,
    pen: &mut Pen<'_, '_>,
    app: &Player,
    size: (f32, f32),
    light: bool,
    accent: u32,
) {
    let w = 222.;
    let (ax, ay) = panel.anchor;
    let fit = |x: f32| x.clamp(5., (size.0 - w - 5.).max(5.));
    if let Some(AddMenu(_)) = panel.page {
        let items = [
            (FILES, Icon::Add, tr("ファイルを追加")),
            (FOLDER, Icon::Folder, tr("フォルダーを追加")),
            (VIDEOS, Icon::Browser, tr(batch::TITLE)),
        ]
        .into_iter()
        .map(|(action, icon, label)| Entry {
            action,
            icon,
            label,
            divider: action == VIDEOS,
        })
        .collect();
        popup(
            panel,
            pen,
            items,
            0,
            [fit(ax - w), ay, w, size.1],
            light,
            accent,
        );
        return;
    }
    let Some(Menu(i, k)) = panel.page else { return };
    let x = fit(ax);
    let n = app.panes[i].selected.len();
    popup(
        panel,
        pen,
        rows(app, i, k, 0),
        n,
        [x, ay, w, size.1],
        light,
        accent,
    );
    if matches!(panel.tab, MOVE | COPY) {
        if let Some((_, rect)) = panel.hits.iter().find(|h| h.0 == Pick(panel.tab)) {
            let left = if x + w + 149. <= size.0 - 5. {
                x + w
            } else {
                x - 149.
            };
            popup(
                panel,
                pen,
                rows(app, i, k, panel.tab),
                0,
                [left, rect[1] - 6., 149., size.1],
                light,
                accent,
            );
        }
    }
}

fn popup(
    panel: &mut Panel,
    pen: &mut Pen<'_, '_>,
    entries: Vec<Entry>,
    n: usize,
    [x, anchor, w, height]: [f32; 4],
    light: bool,
    accent: u32,
) {
    if entries.is_empty() {
        return;
    }
    let header = if n > 1 { 29. } else { 0. };
    let row_height = 33.;
    let h = 12.
        + header
        + row_height * entries.len() as f32
        + 9. * entries.iter().filter(|e| e.divider).count() as f32;
    // The Add menu opens directly above its arrow. Derive its position
    // from the same rows and dividers used for the hit targets.
    let anchor = if matches!(panel.page, Some(AddMenu(_))) {
        anchor - h
    } else {
        anchor
    };
    let y = anchor.clamp(5., (height - h - 5.).max(5.));
    let (line, bg, fg, dim) = if light {
        (0xd9dcec, 0xffffff, 0x242339, 0x5b6077)
    } else {
        (0x414252, 0x1d1e27, 0xf3f3fa, 0xb0b2c5)
    };
    pen.round(x - 1., y - 1., w + 2., h + 2., 11., line);
    pen.round(x, y, w, h, 10., bg);
    if header > 0. {
        pen.text(
            &trf!("{n}件", n = n),
            x + 16.,
            y + 20.,
            12.,
            dim,
            false,
            w - 32.,
        );
    }
    let mut top = y + 6. + header;
    for e in entries {
        if e.divider {
            pen.rect(x + 12., top + 4., w - 24., 1., line);
            top += 9.;
        }
        let cy = top + row_height / 2.;
        let hot = (matches!(e.action, MOVE | COPY) && panel.tab == e.action)
            || panel.cursor == Some(panel.hits.len())
            || (panel.cursor.is_none()
                && (x + 5.0..x + w - 5.).contains(&panel.point.0)
                && (top..top + row_height).contains(&panel.point.1));
        if hot {
            pen.round(
                x + 5.,
                top,
                w - 10.,
                row_height,
                6.,
                blend(bg, accent, 0.15),
            )
        }
        panel
            .hits
            .push((Pick(e.action), [x + 5., top, w - 10., row_height]));
        e.icon.draw(pen, x + 24., cy, 16., accent);
        let key = match e.action {
            0 => "Enter",
            FILES => "Ctrl+O",
            4 => "Del",
            _ => "",
        };
        pen.text(
            e.label,
            x + 41.,
            cy,
            13.,
            if hot { accent } else { fg },
            false,
            w - if key.is_empty() { 52. } else { 96. },
        );
        if matches!(e.action, MOVE | COPY) {
            pen.line(
                &[
                    (x + w - 25., cy - 4.),
                    (x + w - 21., cy),
                    (x + w - 25., cy + 4.),
                ],
                1.7,
                dim,
            );
        } else if !key.is_empty() {
            let width = pen.width(key, 12., false);
            pen.text(key, x + w - 16. - width, cy, 12., dim, false, width + 2.);
        }
        top += row_height;
    }
}

impl Panel {
    pub(crate) fn menu_motion(&mut self, point: (f32, f32), now: Instant) {
        self.cursor = None;
        self.point = point;
        // Keep the child alive across the gap and while crossing the parent
        // diagonally. Changing the highlighted row starts a fresh dwell.
        let next = match self.hit(point) {
            Some(Pick(branch @ (MOVE | COPY))) => branch,
            Some(Pick(5..=10)) | None => self.tab,
            _ => 0,
        };
        if next == self.tab {
            self.pending_menu = None;
        } else if self.pending_menu.is_none_or(|v| v.0 != next) {
            self.pending_menu = Some((next, now + HOVER));
        }
    }
    pub(crate) fn menu_deadline(&self) -> Option<Instant> {
        self.pending_menu.map(|v| v.1)
    }
    pub(crate) fn menu_tick(&mut self, now: Instant) -> bool {
        let Some((next, at)) = self.pending_menu else {
            return false;
        };
        if now < at {
            return false;
        }
        self.pending_menu = None;
        self.tab = next;
        self.cursor = None;
        self.hits.retain(|(cmd, _)| !matches!(cmd, Pick(5..=10)));
        true
    }
    pub(super) fn menu_key(&mut self, key: KeyCode) -> Option<Cmd> {
        use KeyCode::*;
        let branch = matches!(self.tab, MOVE | COPY);
        match key {
            Escape | ArrowLeft if branch => return Some(Pick(BACK)),
            Escape | Tab => return Some(Close),
            Delete if matches!(self.page, Some(Menu(..))) && !branch => return Some(Pick(4)),
            _ => {}
        }
        let first = if branch {
            self.hits.iter().position(|h| matches!(h.0, Pick(5..=10)))?
        } else {
            0
        };
        let n = self.hits.len().checked_sub(first)?;
        if n == 0 {
            return None;
        }
        // The pointer can still be over the parent after a hover opens
        // Move / Copy. Never choose a destination until it is highlighted.
        let hovered = self.hit(self.point);
        let at = self
            .cursor
            .or_else(|| hovered.and_then(|item| self.hits.iter().position(|h| h.0 == item)))
            .filter(|&i| (first..self.hits.len()).contains(&i))
            .map(|i| i - first);
        let current = at.map(|i| self.hits[first + i].0);
        self.cursor = Some(
            first
                + match key {
                    Home => 0,
                    End => n - 1,
                    ArrowUp => (at.unwrap_or(0) + n - 1) % n,
                    ArrowDown => at.map_or(0, |i| (i + 1) % n),
                    ArrowRight if branch && at.is_none() => {
                        if matches!(hovered, Some(Pick(MOVE | COPY)))
                            && hovered != Some(Pick(self.tab))
                        {
                            return hovered;
                        }
                        0
                    }
                    ArrowRight if matches!(current, Some(Pick(MOVE | COPY))) => return current,
                    Space | Enter | NumpadEnter => return current,
                    _ => return None,
                },
        );
        self.pending_menu = None;
        None
    }
}

impl App<'_> {
    pub(super) fn add_action(&mut self, i: usize, c: Cmd) {
        self.end_panel();
        match c {
            Pick(FILES) => self.action(view::Action::Add(i), 0.),
            Pick(FOLDER) => self.add_folder(i),
            Pick(VIDEOS) => {
                self.show(Batch);
                self.panel.tab = i;
            }
            _ => (),
        }
    }
    pub(super) fn menu_action(&mut self, i: usize, k: usize, c: Cmd) {
        match c {
            Pick(branch @ (MOVE | COPY)) => {
                self.panel.pending_menu = None;
                self.panel.tab = branch;
                self.panel.hits.retain(|h| !matches!(h.0, Pick(5..=10)));
                self.panel.cursor = Some(self.panel.hits.len());
                return;
            }
            Pick(BACK) => {
                self.panel.pending_menu = None;
                let branch = self.panel.tab;
                self.panel.tab = 0;
                self.panel.cursor = rows(&self.player, i, k, 0)
                    .iter()
                    .position(|r| r.action == branch);
                self.panel.hits.clear();
                return;
            }
            _ => {}
        }
        self.end_panel();
        if i >= self.player.count || !self.player.panes[i].selected.contains(&k) {
            return;
        }
        let Some(t) = self.player.panes[i].queue.get(k) else {
            return;
        };
        match c {
            Pick(0) => self.activate_row(i, k),
            Pick(1) => self.show(Edit(i, k)),
            Pick(2) => self.replace_file(i, k),
            Pick(3) => self.player.duplicate(i),
            Pick(4) => self.player.delete_selected(i),
            Pick(n @ 5..=10) => {
                let dest = (n - 5) % 3;
                if dest >= self.player.count || dest == i {
                    return;
                }
                let at = self.player.panes[dest].queue.len();
                self.player.transfer(i, dest, at, n >= 8)
            }
            #[cfg(windows)]
            Pick(11) => {
                if !crate::clipboard::reveal(&t.path) {
                    self.notify(tr("ファイルの場所を開けません"))
                }
            }
            #[cfg(windows)]
            Pick(12) => {
                if crate::clipboard::copy(self.window(), &t.source()).is_some() {
                    self.notify(if t.is_web() {
                        tr("URL をコピーしました")
                    } else {
                        tr("パスをコピーしました")
                    })
                } else {
                    self.notify(tr("コピーできませんでした"))
                }
            }
            Pick(13) => {
                if let Some(url) = t.url().filter(|u| crate::player::canonical(u)) {
                    if !settings::open(url) {
                        self.notify(tr("ブラウザーを開けません"))
                    }
                }
            }
            _ => (),
        }
        self.hits.clear();
    }
    fn replace_file(&mut self, i: usize, k: usize) {
        if let Some(path) = crate::pick(self.window())
            .into_iter()
            .find(|v| crate::supported(v))
        {
            let mut t = self.player.panes[i].queue[k].clone();
            t.path = path;
            self.player.edit(i, k, t)
        }
    }
    pub(crate) fn activate_row(&mut self, i: usize, k: usize) {
        let p = &self.player.panes[i];
        if p.row_error(k).is_some() {
            self.replace_file(i, k)
        } else {
            self.player.activate(i, k)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn menu(branch: usize, actions: &[usize]) -> Panel {
        let mut panel = Panel::new(Menu(0, 0), Vec::new());
        panel.tab = branch;
        panel.hits = actions.iter().map(|&a| (Pick(a), [0.; 4])).collect();
        panel.first();
        panel
    }

    #[test]
    fn add_menu_arrows_begin_at_the_edges_without_implicit_activation() {
        use KeyCode::*;
        let mut p = menu(0, &[FILES, FOLDER, VIDEOS]);
        p.page = Some(AddMenu(0));
        p.clear_cursor();
        assert!(p.key(KeyO, None, true, false) == Some(Pick(FILES)));
        for key in [Space, Enter, NumpadEnter] {
            assert!(p.menu_key(key).is_none());
        }
        p.menu_key(ArrowDown);
        assert!(p.menu_key(Enter) == Some(Pick(FILES)));
        p.clear_cursor();
        p.menu_key(ArrowUp);
        assert!(p.menu_key(Enter) == Some(Pick(VIDEOS)));
    }

    #[test]
    fn add_menu_anchors_three_rows_above_the_arrow_and_opens_one_preview() {
        let data = crate::paint::system_fonts();
        if data.is_empty() {
            return;
        }
        let mut fonts = crate::paint::Fonts::new(&data);
        let store = Store::open(true);
        let player = Player::with_mixer(Err("test".into()));
        let mut pix = tiny_skia::Pixmap::new(680, 600).unwrap();
        let mut render = |panel: &mut Panel| {
            let mut pen = Pen {
                pix: pix.as_mut(),
                fonts: &mut fonts,
                s: 1.,
            };
            super::super::draw(
                panel,
                &mut pen,
                &player,
                &store,
                &Timers::default(),
                crate::updates::Status::Idle,
                (0., 0.),
                (680., 600.),
                false,
            );
            for &(cmd, [x, y, w, h]) in &panel.hits {
                assert!(x >= 0. && y >= 0. && x + w <= 680. && y + h <= 600.);
                assert!(panel.hit((x + w / 2., y + h / 2.)) == Some(cmd));
            }
        };
        let mut menu = Panel::new(AddMenu(0), vec![]);
        menu.anchor = (650., 521.);
        render(&mut menu);
        assert_eq!(menu.hits.len(), 3);
        let (cmd, [_, y, _, h]) = menu.hits[2];
        assert!(cmd == Pick(VIDEOS));
        assert_eq!(y + h + 6., menu.anchor.1);
        let mut panel = Panel::new(Batch, vec![String::new()]);
        panel.enter("https://nico.ms/sm1");
        render(&mut panel);
        assert_eq!(
            panel
                .hits
                .iter()
                .filter(|(c, _)| matches!(c, Field(_)))
                .count(),
            1
        );
        assert!(panel.hits.iter().any(|v| v.0 == Pick(1)));
        assert!(panel.hits.iter().any(|v| v.0 == Pick(2)));
        assert!(panel.hits.iter().any(|v| v.0 == Apply));
        assert!(panel.hits.iter().any(|v| v.0 == Alt));
    }

    #[test]
    fn hovering_a_branch_never_activates_an_unselected_destination() {
        use KeyCode::*;
        let now = Instant::now();
        let mut p = menu(0, &[MOVE, COPY, 4]);
        p.hits[0].1 = [5., 5., 200., 33.];
        p.hits[1].1 = [5., 38., 200., 33.];
        p.menu_motion((50., 10.), now);
        assert!(p.menu_key(ShiftLeft).is_none());
        assert!(p.menu_tick(now + HOVER));
        p.hits.push((Pick(6), [215., 5., 130., 33.]));
        p.hits.push((Pick(7), [215., 38., 130., 33.]));
        assert!(p.menu_key(Enter).is_none());
        p.menu_key(ArrowRight);
        assert!(p.menu_key(Enter) == Some(Pick(6)));
        p.menu_motion((210., 45.), now);
        assert!(p.menu_key(Space).is_none());
        p.menu_motion((245., 45.), now);
        assert!(p.menu_key(Enter) == Some(Pick(7)));
        p.menu_motion((50., 45.), now);
        assert!(p.menu_key(ArrowRight) == Some(Pick(COPY)));
    }

    #[test]
    fn menu_keyboard_branches_and_wraps() {
        use KeyCode::*;
        let mut root = menu(0, &[0, MOVE, COPY, 4]);
        root.menu_key(ArrowUp);
        assert!(root.menu_key(Enter) == Some(Pick(4)));
        root.menu_key(ArrowDown);
        assert!(root.menu_key(Enter) == Some(Pick(0)));
        root.menu_key(ArrowDown);
        assert!(root.menu_key(ArrowRight) == Some(Pick(MOVE)));
        root.menu_key(End);
        root.menu_key(ArrowUp);
        assert!(root.menu_key(ArrowRight) == Some(Pick(COPY)));
        root.menu_key(Home);
        assert!(root.menu_key(ArrowRight).is_none());
        assert!(root.menu_key(Delete) == Some(Pick(4)));
        assert!(root.menu_key(Tab) == Some(Close));
        assert!(root.menu_key(Escape) == Some(Close));
        let mut sub = menu(MOVE, &[0, MOVE, COPY, 4, 6, 7]);
        sub.menu_key(End);
        assert!(sub.menu_key(Enter) == Some(Pick(7)));
        sub.menu_key(ArrowDown);
        assert!(sub.menu_key(Enter) == Some(Pick(6)));
        assert!(sub.menu_key(Delete).is_none());
        assert!(sub.menu_key(ArrowLeft) == Some(Pick(BACK)));
        assert!(sub.menu_key(Escape) == Some(Pick(BACK)));
    }

    #[test]
    fn hover_opens_without_click_and_allows_travel_between_menus() {
        let now = Instant::now();
        let mut p = menu(0, &[MOVE, COPY, 4]);
        p.hits[0].1 = [5., 5., 200., 33.];
        p.hits[1].1 = [5., 38., 200., 33.];
        p.hits[2].1 = [5., 71., 200., 33.];
        p.menu_motion((50., 10.), now);
        assert!(!p.menu_tick(now));
        assert!(p.menu_tick(now + HOVER));
        assert_eq!(p.tab, MOVE);
        p.hits.push((Pick(6), [215., 5., 130., 33.]));
        p.menu_motion((90., 55.), now);
        p.menu_motion((211., 20.), now);
        p.menu_motion((222., 23.), now);
        assert!(!p.menu_tick(now + HOVER));
        assert_eq!(p.tab, MOVE);
        p.menu_motion((50., 55.), now);
        assert!(p.menu_tick(now + HOVER));
        assert_eq!(p.tab, COPY);
        assert_eq!(p.hits.len(), 3);
        p.menu_motion((50., 80.), now);
        assert!(p.menu_tick(now + HOVER));
        assert_eq!(p.tab, 0);
    }
}
