//! Companion setup and site permissions. Only the active pairing step ever
//! renders a code. Status text, hints and the player can safely reuse labels.
use super::*;
use crate::i18n::t as tr;
use crate::{
    companion::{Companion, Connection},
    resources::Document,
    store::Preferences,
};

impl Panel {
    pub(crate) fn pair_countdown_changed(&self, companion: &Companion) -> bool {
        self.page == Some(Settings) && self.tab == 3 && self.countdown != companion.remaining()
    }
}

impl Form<'_, '_, '_> {
    fn step(&mut self, y: f32, n: &str, title: &str, width: f32) {
        let (x, cy) = (self.origin.0 + 34., self.origin.1 + y);
        self.pen.dot(x, cy, 11., blend(self.bg, self.accent, 0.16));
        self.pen.center(n, x, cy, 13., self.accent, true);
        self.pen.text(title, x + 20., cy, 14., self.fg, true, width);
    }
    fn connection(&mut self, state: &Connection) {
        let (color, hollow) = view::connection_color(state, self.bg == 0xffffff);
        let mut text = view::connection_label(state);
        if let Some(seconds) = self.panel.countdown {
            text.push_str(&format!("   {}:{:02}", seconds / 60, seconds % 60));
        }
        let w = self.pen.width(&text, 13., true) + 34.;
        let (x, y) = (self.origin.0 + 163., self.origin.1 + 135.);
        let bg = blend(self.bg, color, 0.12);
        self.pen.round(x, y - 13., w, 26., 13., bg);
        self.pen.dot(x + 13., y, 4.5, color);
        if hollow {
            self.pen.dot(x + 13., y, 2.5, bg);
        }
        self.pen.text(&text, x + 24., y, 13., color, true, w - 30.);
    }
}

pub(super) fn draw(f: &mut Form<'_, '_, '_>, app: &Player, prefs: &Preferences) {
    let state = app.companion.connection();
    f.panel.countdown = app.companion.remaining();
    f.text(23., 135., 16., tr("ブラウザー連携"), false, 136.);
    f.connection(state);
    f.button(
        455.,
        118.,
        152.,
        tr("連携ガイドを開く"),
        Read(Document::Browser),
        false,
    );

    let ready = matches!(state, Connection::Ready { .. });
    if ready {
        f.group(178., tr("動画を追加する"));
        f.text(
            23.,
            205.,
            13.,
            tr("視聴ページの URL をペインにドロップし、追加した行をダブルクリックします。"),
            false,
            584.,
        );
    } else {
        f.step(177., "1", tr("Mimi Companion を追加"), 213.);
        f.external(282., 160., 158., tr("Firefox 版を入手"), Pick(45));
        f.external(449., 160., 158., tr("Chrome 版を入手"), Pick(46));
        f.text(
            23.,
            211.,
            12.,
            tr("既定のブラウザーで開きます。Chrome 版がない場合は"),
            true,
            370.,
        );
        let (x, y) = (f.origin.0 + 400., f.origin.1 + 211.);
        let hot = f.target(Pick(68), [x, y - 13., 207., 26.]);
        if hot {
            f.pen
                .round(x, y - 13., 207., 26., 6., blend(f.bg, f.accent, 0.1));
        }
        f.pen.text(
            tr("手動導入用 ZIP の配布先"),
            x + 6.,
            y,
            12.,
            f.accent,
            true,
            179.,
        );
        view::Icon::External.draw(f.pen, x + 196., y, 14., f.accent);
    }
    f.rule(227.);
    let (title, lines) = match state {
        Connection::Ready { temporary, .. } => (
            tr("ペアリング完了"),
            [
                tr("動画の音量は全体音量とペイン音量で決まります。初めは小音量でお試しください。"),
                if *temporary {
                    tr("今回は接続情報を保存できません。次の起動時にもう一度ペアリングしてください。")
                } else {
                    tr("次回から自動で再接続します。ブラウザーを替えるときだけ解除してください。")
                },
            ],
        ),
        Connection::Reconnecting => (
            tr("ペアリング済み"),
            [
                tr("接続したブラウザーを起動し、拡張機能メニューで Mimi Companion を開きます。"),
                tr("つながらない場合は両方でペアリングを解除し、新しいコードで接続してください。"),
            ],
        ),
        Connection::Conflict => (
            tr("接続できません"),
            [
                tr("別の Mimi が起動中なら終了し、Mimi を再起動してください。"),
                tr("解決しなければ、両方でペアリングを解除し、新しいコードで接続してください。"),
            ],
        ),
        Connection::Waiting { .. } => (
            tr("接続コードでペアリング"),
            [
                tr("ブラウザーの拡張機能メニューから Mimi Companion を開きます。"),
                tr("下のコードをコピーして「接続コードを貼り付け」欄に貼り付け、「接続」を押します。"),
            ],
        ),
        Connection::Offline => (
            tr("接続コードでペアリング"),
            [
                tr("コードを発行してコピーし、拡張機能メニューから Mimi Companion を開きます。"),
                tr("3 分以内に貼り付けて「接続」。Classic と接続中なら先にペアリングを解除します。"),
            ],
        ),
    };
    if ready {
        f.group(248., title);
    } else {
        f.step(248., "2", title, 540.);
    }
    for (j, line) in lines.iter().enumerate() {
        f.text(23., 272. + j as f32 * 20., 13., line, false, 584.);
    }
    match state {
        Connection::Offline => {
            let expired = app.companion.expired();
            f.button(
                23.,
                307.,
                185.,
                if expired {
                    tr("コードを再発行")
                } else {
                    tr("接続コードを発行")
                },
                Pick(40),
                true,
            );
            f.text(
                222.,
                324.,
                12.,
                if expired {
                    tr("有効期限が切れました。新しいコードで接続してください。")
                } else {
                    tr("追加済みなら手順 2 から。接続先は同時に 1 つです。")
                },
                true,
                385.,
            );
        }
        Connection::Waiting { code } => {
            f.pen
                .round(f.origin.0 + 23., f.origin.1 + 307., 382., 34., 7., f.key);
            let mut size = 14.;
            while size > 9. && f.pen.width(code, size, false) > 366. {
                size -= 0.5;
            }
            f.text(31., 324., size, code, false, 366.);
            #[cfg(windows)]
            f.button(413., 307., 90., tr("コピー"), Pick(41), true);
            f.button(511., 307., 96., tr("取り消す"), Pick(42), false);
        }
        _ => {
            f.button(23., 307., 185., tr("ペアリングを解除"), Pick(49), false);
            f.text(
                222.,
                324.,
                12.,
                tr("Classic に戻すときは、解除してから Classic で接続します。"),
                true,
                385.,
            );
        }
    }
    let (x, y) = (f.origin.0 + 23., f.origin.1 + 351.);
    let hot = f.target(Pick(47), [x, y, 584., 40.]);
    f.pen.round(
        x,
        y,
        584.,
        40.,
        8.,
        blend(f.bg, f.accent, if hot { 0.21 } else { 0.10 }),
    );
    f.pen.text(
        tr("動画が自動で再生されないとき"),
        x + 13.,
        y + 20.,
        14.,
        f.accent,
        true,
        220.,
    );
    f.text(
        265.,
        371.,
        12.,
        tr("Firefox の自動再生許可・Chrome の操作"),
        true,
        305.,
    );
    f.pen.center("›", x + 564., y + 19., 21., f.accent, true);
    f.pref(
        400.,
        tr("ペインごとに専用ウィンドウを使う"),
        tr("次の動画から適用します。オフにすると通常のタブで開きます。"),
        43,
        prefs.web_window,
    );
    f.pref(
        454.,
        tr("URL の再生開始位置を使う"),
        tr("新しく追加する動画の開始時刻を反映します。"),
        44,
        prefs.url_start,
    );
}

const FIREFOX: [(&str, &str); 4] = [
    (
        "Firefox で視聴ページを開き、Ctrl + I を押す",
        "YouTube の場合は www.youtube.com の動画タブで「ページ情報」を開きます。",
    ),
    (
        "「サイト別設定」→「自動再生」を選ぶ",
        "選択できない場合は、自動再生の「標準設定を使う」のチェックを外します。",
    ),
    (
        "「音声と動画を許可」を選ぶ",
        "アドレスバー左に自動再生アイコンがある場合は、そこからも許可できます。",
    ),
    (
        "ページ情報を閉じて Ctrl + R で再読み込み",
        "動画が読み込まれたら、Mimi で再生をもう一度押します。",
    ),
];
const CHROME: [(&str, &str); 4] = [
    (
        "Chrome で視聴ページを開き、動画の再生を押す",
        "サイトによっては、音声付きで再生する前にページ上の操作が必要です。",
    ),
    (
        "音が出ない場合はミュートを確認",
        "動画の音量とタブを確認し、必要ならタブを右クリックしてミュートを解除します。",
    ),
    (
        "アドレスバー左のアイコン →「サイトの設定」",
        "「音声」がブロックされていたら「許可」に変更してください。",
    ),
    (
        "視聴ページに戻り、Ctrl + R で再読み込み",
        "音声を許可しても止まる場合は、動画ページで再生を押してください。",
    ),
];

fn can_focus(app: &Player, i: usize) -> bool {
    app.companion.ready() && app.panes[i].remote.id.is_some()
}

pub(super) fn guide(f: &mut Form<'_, '_, '_>, app: &Player, pane: Option<usize>) {
    f.segments(
        23.,
        60.,
        564.,
        &[("Firefox", Section(0)), ("Chrome", Section(1))],
        f.panel.tab,
    );
    f.text(
        23.,
        118.,
        13.,
        tr("今すぐ聴くには、ブラウザーで動画の再生を押します。ログインが必要な場合もあります。"),
        false,
        564.,
    );
    let steps = if f.panel.tab == 0 { FIREFOX } else { CHROME };
    for (k, (heading, line)) in steps.into_iter().enumerate() {
        let y = 156. + k as f32 * 56.;
        f.step(y, &(k + 1).to_string(), tr(heading), 530.);
        f.text(54., y + 22., 13., tr(line), true, 533.);
    }
    f.text(
        23.,
        383.,
        12.,
        tr("拡張機能から自動再生を許可することはできません。YouTube の「自動再生」とは別の設定です。"),
        true,
        564.,
    );
    f.button(
        23.,
        426.,
        158.,
        tr("連携ガイドを開く"),
        Read(Document::Browser),
        false,
    );
    if let Some(i) = pane.filter(|&i| can_focus(app, i)) {
        f.button(
            191.,
            426.,
            238.,
            &trf!("ペイン {} のブラウザーを表示", i + 1),
            Apply,
            true,
        );
    }
    f.button(
        467.,
        426.,
        120.,
        if f.panel.resume.is_some() {
            tr("戻る")
        } else {
            tr("閉じる")
        },
        Close,
        false,
    );
}

impl App<'_> {
    pub(crate) fn autoplay(&mut self, pane: Option<usize>) {
        let pane = pane.or_else(|| {
            (0..self.player.count).find(|&i| self.player.panes[i].remote.mode == "blocked")
        });
        self.show(Autoplay(pane));
        self.panel.tab = usize::from(matches!(
            self.player.companion.connection(),
            Connection::Ready {
                browser: "Chrome",
                ..
            }
        ));
    }
    pub(super) fn autoplay_action(&mut self, pane: Option<usize>, c: Cmd) {
        match c {
            Section(k) => {
                self.panel.tab = k;
                self.panel.cursor = Some(k + 1);
            }
            Apply => {
                if let Some(i) = pane.filter(|&i| can_focus(&self.player, i)) {
                    self.player.web_focus(i);
                }
            }
            _ => self.end_panel(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::updates::Status;

    #[test]
    fn keyboard_can_change_guide_page_and_return() {
        let mut panel = Panel::new(Autoplay(Some(2)), vec![]);
        assert!(panel.key(KeyCode::ArrowRight, None, false, false) == Some(Section(1)));
        panel.tab = 1;
        assert!(panel.key(KeyCode::Tab, None, true, false) == Some(Section(0)));
        assert!(panel.key(KeyCode::Escape, None, false, false) == Some(Close));
    }

    #[test]
    fn browser_help_and_notices_are_reachable_at_minimum_size() {
        let data = crate::paint::system_fonts();
        if data.is_empty() {
            return;
        }
        let mut fonts = crate::paint::Fonts::new(&data);
        let store = Store::open(true);
        let mut app = Player::with_mixer(Err("test".into()));
        app.companion = Companion::mock();
        app.panes[2].remote.id = Some("test".into());
        for scale in [1., 1.25, 1.5, 2.] {
            let mut pixels =
                tiny_skia::Pixmap::new((680. * scale) as u32, (600. * scale) as u32).unwrap();
            for (page, tab) in [
                (Settings, 3),
                (Autoplay(Some(2)), 0),
                (Autoplay(None), 1),
                (About, 0),
            ] {
                let mut panel = Panel::new(page, vec![]);
                panel.tab = tab;
                let mut pen = Pen {
                    pix: pixels.as_mut(),
                    fonts: &mut fonts,
                    s: scale,
                };
                super::super::draw(
                    &mut panel,
                    &mut pen,
                    &app,
                    &store,
                    &Timers::default(),
                    Status::Available {
                        version: "2.12.0",
                        notes: "お知らせ",
                        preview: true,
                    },
                    (0., 0.),
                    (680., 600.),
                    scale > 1.,
                );
                let has = |cmd| panel.hits.iter().any(|v| v.0 == cmd);
                match page {
                    Settings => {
                        assert!(has(Pick(49)) && !has(Pick(42)) && !has(Pick(40)));
                        assert!(has(Pick(47)) && has(Pick(53)));
                    }
                    Autoplay(i) => {
                        assert_eq!(has(Apply), i.is_some());
                        assert!(has(Section(0)) && has(Section(1)));
                    }
                    About => {
                        assert_eq!(
                            panel.hits.iter().filter(|v| matches!(v.0, Read(_))).count(),
                            8
                        );
                        assert!(has(Read(Document::License)) && has(Read(Document::ThirdParty)));
                        assert!(has(Pick(2)) && has(Pick(3)) && has(Pick(4)));
                    }
                    _ => unreachable!(),
                }
                for &(cmd, [x, y, w, h]) in &panel.hits {
                    assert!(x >= 0. && y >= 0. && x + w <= 680. && y + h <= 600.);
                    assert!(panel.hit((x + w * 0.5, y + h * 0.5)) == Some(cmd));
                }
            }
        }
    }
}
