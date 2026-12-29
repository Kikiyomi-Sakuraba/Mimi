use super::*;
use crate::i18n::t as tr;
use crate::store::Preferences;
use view::Icon;

const TABS: [(&str, Icon, f32); 6] = [
    ("一般", Icon::Settings, 83.),
    ("外観", Icon::Palette, 83.),
    ("背景", Icon::Image, 83.),
    ("ブラウザー", Icon::Browser, 124.),
    ("ファイル", Icon::List, 111.),
    ("データ", Icon::Folder, 92.),
];
impl Form<'_, '_, '_> {
    pub(super) fn tabs(&mut self) {
        let (mut x, y) = (self.origin.0 + 27., self.origin.1 + 64.);
        self.pen.round(x - 4., y - 4., 584., 44., 10., self.key);
        for (j, (label, icon, w)) in TABS.into_iter().enumerate() {
            // The two long English tab names need more room. Keep hit targets
            // stable when the selection changes the text weight.
            let w = if crate::i18n::current() == 2 {
                [89., 109., 109., 98., 86., 85.][j]
            } else {
                w
            };
            let label = tr(label);
            let hot = self.target(Section(j), [x, y, w, 36.]);
            let selected = self.panel.tab == j;
            if hot || selected {
                self.pen.round(
                    x,
                    y,
                    w,
                    36.,
                    7.,
                    blend(self.key, self.accent, if selected { 0.17 } else { 0.08 }),
                );
            }
            let ink = if selected { self.accent } else { self.fg };
            let left = x + (w - 22. - self.pen.width(label, 13., selected)) * 0.5;
            icon.draw(self.pen, left + 8., y + 18., 16., ink);
            self.pen
                .text(label, left + 22., y + 18., 13., ink, selected, w - 24.);
            x += w;
        }
    }
    pub(in crate::dialogs) fn group(&mut self, y: f32, title: &str) {
        self.pen.text(
            title,
            self.origin.0 + 23.,
            self.origin.1 + y,
            14.,
            self.accent,
            true,
            575.,
        );
    }
    fn choices(&mut self, y: f32, title: &str, start: usize, labels: &[&str], selected: usize) {
        self.text(23., y + 17., 14., title, false, 145.);
        let items: Vec<_> = labels
            .iter()
            .enumerate()
            .map(|(k, &text)| (text, Pick(start + k)))
            .collect();
        self.segments(171., y, 436., &items, selected);
    }
    pub(in crate::dialogs) fn pref(
        &mut self,
        y: f32,
        title: &str,
        note: &str,
        id: usize,
        on: bool,
    ) {
        self.text(23., y + 12., 14., title, false, 520.);
        self.text(23., y + 34., 12., note, true, 520.);
        self.switch(23., y + 6., 584., "", Pick(id), on)
    }
    pub(in crate::dialogs) fn rule(&mut self, y: f32) {
        self.pen
            .rect(self.origin.0 + 23., self.origin.1 + y, 584., 1., self.line);
    }
    fn bar(&mut self, y: f32, label: &str, i: usize, value: u32) {
        let (min, max, _, unit) = RANGES[i];
        let u = (value - min) as f32 / (max - min) as f32;
        self.text(23., y, 14., label, false, 160.);
        let (x, cy, w) = (self.origin.0 + 189., self.origin.1 + y, 338.);
        let hot =
            self.target(Adjust(i), [x, cy - 16., w, 32.]) || self.panel.slider == Some(Adjust(i));
        self.pen.round(x, cy - 2., w, 4., 2., self.line);
        self.pen.rect(x, cy - 2., w * u, 4., self.accent);
        if hot {
            self.pen
                .dot(x + w * u, cy, 11., blend(self.bg, self.accent, 0.2));
        }
        self.pen.dot(x + w * u, cy, 7., self.accent);
        self.pen.center(
            &format!("{value} {unit}"),
            self.origin.0 + 577.,
            cy,
            13.,
            self.fg,
            false,
        );
    }

    pub(super) fn basic(&mut self, p: &Preferences, app: &Player) {
        self.text(23., 145., 13., tr("言語 / Language"), false, 111.);
        let items: Vec<_> = crate::i18n::NAMES
            .iter()
            .enumerate()
            .map(|(i, &name)| (if i == 0 { tr(name) } else { name }, Language(i)))
            .collect();
        self.segments(137., 128., 470., &items, p.language as usize);
        self.group(196., tr("起動と終了"));
        self.pref(
            214.,
            tr("前回の状態を復元"),
            tr("キューと再生位置、音量、EQ を停止状態で開きます。"),
            9,
            p.restore,
        );
        self.rule(267.);
        if cfg!(windows) {
            self.pref(
                279.,
                tr("最小化したときにトレイに格納"),
                tr("トレイのアイコンから再表示できます。ウィンドウの × で終了します。"),
                17,
                p.tray,
            )
        }
        self.group(352., tr("音声の出力先"));
        self.button(
            23.,
            367.,
            457.,
            if app.output.is_empty() {
                tr("システムの既定")
            } else {
                &app.output
            },
            Pick(11),
            false,
        );
        self.button(489., 367., 118., tr("変更…"), Pick(11), false);
        self.text(
            23.,
            420.,
            12.,
            tr("ローカル音源と目覚ましに適用します。動画の音声はブラウザーの出力先から流れます。"),
            true,
            584.,
        );
        self.choices(
            446.,
            tr("ペイン数の変更時"),
            6,
            &[tr("窓幅を維持"), tr("ペイン幅を維持"), tr("個別に記憶")],
            p.width_mode as usize,
        );
        self.text(
            23.,
            497.,
            12.,
            [
                tr("同じウィンドウ幅の中にペインを並べます。"),
                tr("今のペイン幅に合わせてウィンドウを伸縮します。画面の端が上限です。"),
                tr("1・2・3 ペインで最後に使ったウィンドウ幅にそれぞれ戻します。"),
            ][p.width_mode as usize],
            true,
            584.,
        );
    }

    pub(super) fn appearance(&mut self, p: &Preferences) {
        self.choices(
            122.,
            tr("テーマ"),
            0,
            &[tr("システム"), tr("ライト"), tr("ダーク")],
            p.theme as usize,
        );
        self.text(23., 194., 14., tr("アクセントカラー"), false, 153.);
        let (x, y) = self.origin;
        for (k, color) in p.raw_palette().iter().enumerate() {
            let cx = x + 188. + k as f32 * 41.;
            if self.target(Swatch(k), [cx - 18., y + 176., 36., 36.]) {
                self.pen.dot(cx, y + 194., 17., self.accent);
                self.pen.dot(cx, y + 194., 15., self.bg);
            }
            self.pen.dot(cx, y + 194., 13., self.line);
            self.pen.dot(cx, y + 194., 12., *color)
        }
        self.button(
            377.,
            177.,
            230.,
            tr("基本色とペインの色を変更…"),
            Pick(3),
            false,
        );
        self.rule(228.);
        self.pref(
            241.,
            tr("ローカル音源のジャケット"),
            tr("音源と同じフォルダーの cover.jpg や cover.png を表示します。"),
            10,
            p.covers,
        );
        self.pref(
            303.,
            tr("動画のサムネイル"),
            tr("再生時にブラウザーから画像を受け取ります。終了時に消去します。"),
            18,
            p.video_art,
        );
        self.pref(
            365.,
            tr("操作のヒント"),
            tr("ボタンやスライダーにカーソルを合わせると説明を表示します。"),
            19,
            p.tips,
        );
        self.rule(424.);
        self.bar(455., tr("ミニプレーヤーの幅"), 0, p.mini_width);
        self.text(
            23.,
            488.,
            12.,
            tr("380 〜 800 px の間で、10 px ずつ調整できます。ミニ表示への切り替えは Ctrl＋M。"),
            true,
            584.,
        );
    }

    pub(super) fn background(&mut self, p: &Preferences) {
        let opt = &p.wallpaper;
        let has_image = opt.path.is_some();
        let name = opt
            .path
            .as_deref()
            .and_then(|p| p.file_name())
            .map(|v| v.to_string_lossy())
            .unwrap_or(tr("背景画像なし").into());
        self.text(23., 140., 14., &name, false, 268.);
        self.button(311., 123., 132., tr("画像を選択…"), Pick(16), false);
        if has_image {
            self.button(451., 123., 67., tr("解除"), Pick(54), false);
            self.button(526., 123., 81., tr("全体表示"), Pick(55), false);
        }
        self.text(
            23.,
            179.,
            12.,
            tr("JPEG・PNG・WebP・BMP をここにドロップできます。元の画像を参照します。"),
            true,
            584.,
        );
        self.choices(
            203.,
            tr("表示方法"),
            60,
            &[tr("画面を覆う"), tr("全体を収める"), tr("並べる")],
            opt.fit as usize,
        );
        self.choices(
            246.,
            tr("表示位置"),
            63,
            &[tr("中央"), tr("上"), tr("下"), tr("左"), tr("右")],
            opt.anchor as usize,
        );
        self.bar(313., tr("画像の不透明度"), 1, opt.opacity as u32);
        self.bar(357., tr("ペインの透明度"), 2, opt.transparency as u32);
        self.bar(401., tr("すりガラスのぼかし"), 3, opt.blur as u32);
        self.rule(433.);
        self.switch(
            23.,
            455.,
            353.,
            tr("ミニプレーヤーにも表示"),
            Pick(56),
            opt.mini,
        );
        self.button(408., 455., 199., tr("表示設定をリセット"), Pick(57), false);
    }

    pub(super) fn files(&mut self, p: &Preferences) {
        self.group(135., tr("エクスプローラーから音源を開く"));
        let target = TARGETS
            .iter()
            .position(|s| *s == p.open_target)
            .unwrap_or(0);
        let mode = MODES.iter().position(|s| *s == p.open_mode).unwrap_or(0);
        self.choices(
            158.,
            tr("追加先"),
            30,
            &[tr("ペイン 1"), tr("最後に操作"), tr("空きを優先")],
            target,
        );
        self.text(
            23.,
            215.,
            12.,
            [
                tr("常にペイン 1 に追加します。"),
                tr("最後に操作したペインに追加します。"),
                tr("空のペインを優先します。すべて使用中ならペイン 1 に追加します。"),
            ][target],
            true,
            584.,
        );
        self.choices(
            240.,
            tr("キューの操作"),
            33,
            &[
                tr("追加して再生"),
                tr("末尾に追加"),
                tr("次に挿入"),
                tr("置換して再生"),
            ],
            mode,
        );
        self.text(
            23.,
            298.,
            13.,
            [
                tr("末尾に追加し、今の曲から追加した先頭の曲に切り替えて再生します。"),
                tr("末尾に追加します。再生中の曲はそのまま続きます。"),
                tr("今の曲のすぐ後ろに挿入します。再生中の曲はそのまま続きます。"),
                tr("選んだペインのキューを空にして、開いた音源を再生します。"),
            ][mode],
            mode != 3,
            584.,
        );
        self.rule(328.);
        self.group(357., tr("Windows の関連付け"));
        if cfg!(windows) {
            self.text(
                23.,
                391.,
                13.,
                tr("「プログラムから開く」に Mimi を登録します。既定のプレーヤーは変わりません。"),
                false,
                584.,
            );
            self.button(23., 416., 188., tr("候補に追加"), Pick(37), false);
            self.button(221., 416., 188., tr("登録を解除"), Pick(38), false);
            self.button(419., 416., 188., tr("既定のアプリを開く"), Pick(39), false);
            self.text(
                23.,
                482.,
                12.,
                tr("アプリのフォルダーを移動・削除する前に、この場所で登録を解除してください。"),
                true,
                584.,
            );
        } else {
            self.text(23., 392., 13., tr("Windows 版で利用できます。"), true, 584.);
        }
    }
    pub(super) fn data_page(&mut self, store: &Store) {
        self.group(
            135.,
            if store.available() {
                tr("保存先   ·   ポータブル版")
            } else {
                tr("保存先を開けません   ·   この起動では保存されません")
            },
        );
        self.text(23., 169., 13., &store.dir.to_string_lossy(), false, 584.);
        self.button(23., 190., 209., tr("保存フォルダーを開く"), Pick(13), false);
        self.text(23.,247.,12.,tr("アプリを終了して NativeData を丸ごとコピーすると、設定・キュー・セットを引き継げます。"),true,584.);
        self.text(23.,268.,12.,tr("音源と背景画像は元の場所を参照します。ペアリングはこの PC のユーザーごとに保存します。"),true,584.);
        self.rule(293.);
        self.group(321., tr("音源の管理"));
        self.button(
            23.,
            342.,
            285.,
            tr("参照切れを確認・修正…"),
            Pick(48),
            false,
        );
        self.button(
            319.,
            342.,
            288.,
            tr("空のペインにデモを追加"),
            Pick(12),
            false,
        );
        self.group(414., tr("Classic からの引き継ぎ"));
        self.button(
            23.,
            431.,
            285.,
            tr("プレイリストとセットを取り込む…"),
            Pick(15),
            false,
        );
        self.text(
            23.,
            489.,
            12.,
            tr("Classic の playlists.v1.json を選びます。元データと取り込み先の同名項目は残ります。"),
            true,
            584.,
        );
    }
}
