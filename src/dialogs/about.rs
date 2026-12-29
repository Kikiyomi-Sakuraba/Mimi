//! Settings footer → version, update preferences, offline notices and links.
use super::*;
use crate::i18n::t as tr;
use crate::{
    resources::Document,
    updates::{self, Status},
};

pub(super) const PROJECT: &str = "https://github.com/Kikiyomi-Sakuraba/Mimi";
pub(super) const SUPPORT: &str = "https://github.com/Kikiyomi-Sakuraba/Mimi/issues";
pub(super) const SITE: &str = "https://kikiyomi-sakuraba.github.io/Mimi/";

fn summary(update: Status<'_>) -> (String, &str) {
    let more =
        tr("配布ページの「Mimi-…-Portable-Windows-x64.zip」を新しいフォルダーに展開してください。");
    match update {
        Status::Idle => (
            tr("GitHub で Mimi の更新を確認できます。").into(),
            tr("Windows x64 用のポータブル版が対象です。ダウンロードと更新は手動です。"),
        ),
        Status::Checking => (
            tr("GitHub に問い合わせています…").into(),
            tr("確認中も再生を続けられます。"),
        ),
        Status::Error => (
            tr("更新を確認できませんでした。").into(),
            tr("インターネット接続を確認し、時間をおいて再試行するか、配布ページをご覧ください。"),
        ),
        Status::Unavailable => (
            tr("Windows x64 用のポータブル版が見つかりませんでした。").into(),
            tr("Mimi Classic と Mimi Companion は更新の対象外です。"),
        ),
        Status::Current => (
            tr("Mimi は最新です。").into(),
            tr("これより新しい Windows x64 版はありません。"),
        ),
        Status::Available {
            version,
            notes,
            preview,
        } => (
            trf!(
                "Mimi {version}{} を入手できます",
                if preview { tr("（試用版）") } else { "" },
                version = version
            ),
            notes
                .lines()
                .map(str::trim)
                .find(|l| !l.is_empty())
                .unwrap_or(more),
        ),
    }
}

pub(super) fn draw(f: &mut Form<'_, '_, '_>, store: &Store, update: Status) {
    let prefs = &store.data.prefs.updates;
    f.text(
        23.,
        70.,
        16.,
        concat!("Mimi  ", env!("CARGO_PKG_VERSION")),
        false,
        245.,
    );
    f.text(
        23.,
        94.,
        12.,
        tr("ポータブル版    ·    © 2026 Kikiyomi-Sakuraba"),
        true,
        270.,
    );
    f.button(
        293.,
        61.,
        143.,
        if update == Status::Checking {
            tr("確認中…")
        } else {
            tr("更新を確認")
        },
        Pick(2),
        true,
    );
    f.external(445., 61., 162., tr("配布ページ"), Pick(5));
    let (title, detail) = summary(update);
    f.pen
        .round(f.origin.0 + 23., f.origin.1 + 116., 584., 61., 8., f.key);
    f.text(35., 135., 14., &title, false, 560.);
    f.text(35., 158., 12., detail, true, 560.);
    f.pref(
        187.,
        tr("起動時に更新を確認"),
        tr("前回の確認から 24 時間以上たっていれば GitHub に接続します。"),
        3,
        prefs.auto,
    );
    f.switch(
        23.,
        238.,
        584.,
        tr("試用版も更新候補に含める"),
        Pick(4),
        prefs.preview,
    );
    f.rule(284.);
    f.group(306., tr("ライセンス・資料"));
    f.text(
        168.,
        306.,
        12.,
        tr("同梱の文書をメモ帳で開きます。"),
        true,
        430.,
    );
    for (idx, (label, doc)) in [
        (tr("本体  ·  MPL 2.0"), Document::License),
        (tr("第三者ライセンス"), Document::ThirdParty),
        (tr("Rust 標準ライブラリ"), Document::Rust),
        ("MinGW-w64", Document::MinGW),
        (tr("使い方"), Document::Guide),
        (tr("ブラウザー連携"), Document::Browser),
        (tr("更新履歴"), Document::History),
        (tr("プライバシー"), Document::Privacy),
    ]
    .into_iter()
    .enumerate()
    {
        f.button(
            23. + 148. * (idx % 4) as f32,
            326. + 42. * (idx / 4) as f32,
            140.,
            label,
            Read(doc),
            false,
        );
    }
    f.group(428., tr("Mimi プロジェクト"));
    for (j, label) in [tr("公式サイト"), "GitHub", tr("不具合報告・要望")]
        .into_iter()
        .enumerate()
    {
        f.external(23. + 198. * j as f32, 448., 188., label, Pick(6 + j));
    }
    if !f.panel.error.is_empty() {
        let msg = f.panel.error.clone();
        f.text(23., 499., 12., &msg, false, 584.);
    }
    f.rule(515.);
    f.button(23., 528., 161., tr("操作ガイド    F1"), Pick(1), false);
    #[cfg(windows)]
    f.button(193., 528., 176., tr("環境情報をコピー"), Pick(0), false);
    f.button(457., 528., 150., tr("設定に戻る"), Close, false);
}

impl App<'_> {
    pub(super) fn about_action(&mut self, c: Cmd) {
        let prefs = &mut self.store.data.prefs.updates;
        match c {
            #[cfg(windows)]
            Pick(0) => {
                let info = format!(
                    "Mimi {} / {} {} / Rust Portable / {}%",
                    env!("CARGO_PKG_VERSION"),
                    std::env::consts::OS,
                    std::env::consts::ARCH,
                    (self.scale * 100.).round()
                );
                if crate::clipboard::copy(self.window(), &info).is_some() {
                    self.notify(tr("環境情報をコピーしました"))
                } else {
                    self.panel.error = tr("コピーできませんでした").into()
                }
            }
            Pick(1) => self.show(Help),
            Pick(2) => {
                self.updates.check(prefs, false);
            }
            Pick(3) => prefs.auto ^= true,
            Pick(4) => prefs.preview ^= true,
            Pick(n @ 5..=8) => {
                if !settings::open([updates::RELEASES, SITE, PROJECT, SUPPORT][n - 5]) {
                    self.panel.error = tr("ブラウザーを開けませんでした").into()
                }
            }
            _ => self.end_panel(),
        }
    }
}
