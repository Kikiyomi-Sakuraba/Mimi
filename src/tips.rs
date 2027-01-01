//! Delayed hover text is drawn last and has no hit targets of its own.
//! At mini-player height a single line stays clear of the hovered control.
use crate::i18n::t as tr;
use crate::{
    paint::{blend, Pen},
    player::Player,
    view::{self, Action::*, Hit},
};

pub fn draw(pen: &mut Pen, app: &Player, hit: Hit, pointer: (f32, f32), light: bool) {
    if !hit.contains(pointer) {
        return;
    }
    let mini = pen.pix.height() as f32 / pen.s < 120.;
    let label = match hit.action {
        All => if app.any_playing() {
            tr("再生中のペインを一時停止")
        } else if app.resume[..app.count].contains(&true) {
            tr("一括停止したペインを再開")
        } else {
            tr("表示中のペインをすべて再生")
        }
        .to_owned(),
        Master => format!(
            "{}  {:.0}%   ·   {}",
            tr("全体音量"),
            app.master * 100.,
            tr("ホイールで調整")
        ),
        Count(n) => {
            trf!("{n} ペイン表示", n = n)
        }
        Mini => if mini {
            tr("通常表示に戻す  ·  Esc")
        } else {
            tr("ミニプレーヤーを表示  ·  Ctrl+M")
        }
        .into(),
        Sleep => tr("スリープタイマー  ·  再生を止める時間を設定")
        .into(),
        Alarm => tr("目覚ましの時刻と音量を設定")
        .into(),
        Help => tr("操作ガイド  ·  F1").into(),
        Settings => tr("設定").into(),
        Output => tr("音声出力の設定を開く").into(),
        Sets => tr("ペインの組み合わせをセットとして保存・復元")
        .into(),
        Playlist(_) => tr("プレイリストを開く").into(),
        Save(i) => {
            let save = tr("このキューをプレイリストに保存");
            if let Some(list) = &app.panes[i].collection {
                let folder = if list.folder.is_empty() {
                    tr("未分類")
                } else {
                    &list.folder
                };
                format!("{save}\n{folder}  /  {}", list.name)
            } else {
                save.into()
            }
        }
        Add(_) => tr("ファイルやフォルダーを選ぶ  ·  Ctrl+O\nサブフォルダーは8階層まで検索します。\nファイル・フォルダー・動画リンクをドロップできます。")
        .into(),
        AddMenu(_) => tr("ファイル・フォルダーを追加\n動画 URL・リストを追加").into(),
        Autoplay(_) => tr("ブラウザーで自動再生を許可する手順を表示")
        .into(),
        WebFocus(i) => if app.panes[i].remote.id.is_some() {
            tr("専用タブを表示。再生が止まったときはブラウザーで確認してください。")
        } else {
            tr("Mimi Companion の接続設定")
        }
        .into(),
        WebConfirm(_) => tr("広告や予告が終わり、本編が始まったことを確認します。")
        .into(),
        Clear(_) => tr("このペインのキューを空にする").into(),
        Time(i) => {
            let change = if app.panes[i].remaining {
                tr("経過時間に切り替え")
            } else {
                tr("残り時間に切り替え")
            };
            if mini {
                change.to_owned()
            } else {
                format!(
                    "{change}\n{}",
                    tr("Shift＋クリックで全ペイン")
                )
            }
        }
        Play(i) => {
            let label = if app.panes[i].is_web() && app.panes[i].remote.mode == "blocked" {
                tr("ブラウザーを表示して再生を許可")
            } else if app.panes[i].running() {
                tr("一時停止")
            } else {
                tr("再生")
            };
            format!("{label}  ·  {}", i + 1)
        }
        Seek(i) => {
            if !app.panes[i].is_web() && !mini {
                tr("クリック・ドラッグで再生位置を変更\nShift＋クリックで開始点、Alt＋クリックで終了点を設定").into()
            } else if app.panes[i].duration() > 0. {
                view::time(app.panes[i].duration() * hit.fraction(pointer.0) as f64)
            } else {
                return;
            }
        }
        Skip(_, seconds) => {
            trf!("{} 秒{}", seconds.abs(), if seconds < 0 { tr("戻る") } else { tr("進む") })
        }
        Step(_, dir) => if dir < 0 {
            tr("前へ")
        } else {
            tr("次へ")
        }
        .into(),
        Repeat(i) => match app.panes[i].repeat {
            1 => tr("単一ループ  ·  クリックでリストループ"),
            2 => tr("リストループ  ·  クリックで解除"),
            _ => tr("ループなし  ·  クリックで単一ループ"),
        }
        .into(),
        Shuffle(_) => tr("現在の曲より後のキューをシャッフル")
        .into(),
        Mono(_) => tr("左右の音声をモノラルにまとめる")
        .into(),
        Cut(i, side) => {
            let p = &app.panes[i];
            if p.is_web() {
                tr("片チャンネルの消音はローカル音源で使えます")
            } else if p.params.cut == Some(side) {
                tr("消音を解除して左右の音を戻す")
            } else if side == crate::mixer::Channel::Left {
                tr("元の L を消音して R だけ聴く  ·  モノラルで両耳に")
            } else {
                tr("元の R を消音して L だけ聴く  ·  モノラルで両耳に")
            }.into()
        }
        Swap(_) => tr("左右の音声を入れ替える").into(),
        Mute(i) => if app.panes[i].muted {
            tr("ミュートを解除")
        } else {
            tr("ミュート")
        }
        .into(),
        Volume(i) | MiniVolume(i) => {
            let p = &app.panes[i];
            let level = p.params.gain * 100.;
            if mini {
                format!(
                    "{} {:.0}%  ·  {}",
                    tr("音量"),
                    level,
                    tr("ホイールで調整")
                )
            } else if let Some(pct) = p.track().and_then(|t| t.volume_pct) {
                let base = if p.muted { 0. } else { app.master * level * f32::from(pct) / 100. };
                format!("{} {:.0}% × {} {:.0}% × {} {}% → {:.1}%", tr("全体"), app.master * 100., tr("ペイン"), level, tr("音量補正"), pct, if p.is_web() { base.min(100.) } else { base })
            } else if p.is_web() {
                format!(
                    "{} {:.0}% × {} {:.0}% → {} {:.1}%",
                    tr("全体"),
                    app.master * 100.,
                    tr("ペイン"),
                    level,
                    tr("基本音量"),
                    if p.muted { 0. } else { app.master * level }
                )
            } else {
                format!(
                    "{} {:.0}%  ·  {}",
                    tr("音量"),
                    level,
                    tr("ホイールで調整、Shift で 5% ずつ")
                )
            }
        }
        Pan(i) => {
            let pan = app.panes[i].params.pan;
            let label = if pan == 0. {
                tr("中央").to_string()
            } else {
                format!(
                    "{} {:.0}%",
                    if pan < 0. {
                        tr("左")
                    } else {
                        tr("右")
                    },
                    pan.abs() * 100.
                )
            };
            format!(
                "{}  ·  {label}\n{}",
                tr("パン"),
                tr("ホイールで 20% ずつ調整、ダブルクリックで中央に戻す")
            )
        }
        Scroll(..) => return,
        Choose(i, k) => {
            if pointer.0 < hit.x + 32. {
                tr("番号を上下にドラッグして範囲を選択")
                .into()
            } else if let Some(track) = app.panes[i].queue.get(k) {
                let mut name = view::name(track, crate::i18n::current()).replace(['\n', '\r'], " ");
                if let Some(url) = track.url().filter(|v| *v != name) {
                    name.push('\n');
                    name.push_str(url);
                } else if !track.alias.is_empty() {
                    if let Some(file) = track.path.file_name() {
                        name.push('\n');
                        name.push_str(&file.to_string_lossy().replace(['\n', '\r'], " "));
                    }
                }
                if let Some(error) = app.panes[i].row_error(k) {
                    format!(
                        "{name}\n{}  ·  {}",
                        tr(error),
                        tr("ダブルクリックでファイルを再指定")
                    )
                } else {
                    format!(
                        "{name}\n{}",
                        tr("ダブルクリックで再生・一時停止、右クリックでメニュー")
                    )
                }
            } else {
                return;
            }
        }
        Remove(..) => tr("キューから外す  ·  元のファイルは残ります")
        .into(),
        Edit(i,k) => {
            let label = tr("表示名・再生範囲・フェード・音量補正を編集");
            match app.panes[i].queue.get(k).and_then(|t| t.volume_pct) {
                Some(n) => format!("{label}  ·  {} {n}%",tr("音量補正")),
                None => label.into()
            }
        }
        EqOpen(i) => if app.panes[i].eq_open {
            tr("イコライザーを閉じる")
        } else {
            tr("イコライザーを開く")
        }
        .into(),
        EqToggle(i) => if app.panes[i].eq_on {
            tr("イコライザーをオフにして原音と比較")
        } else {
            tr("イコライザーを適用")
        }
        .into(),
        EqPreset(_) => tr("EQ プリセットを選択").into(),
        EqReset(_) => tr("すべての帯域を 0 dB に戻す").into(),
        EqRemember(_) => tr("この音声を開くときに今の EQ を適用")
        .into(),
        EqBand(i, k) => {
            let hz = [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000][k];
            format!(
                "{hz} Hz   {:+.1} dB   ·   {}",
                app.panes[i].eq[k],
                tr("ホイールで 0.5 dB ずつ。ダブルクリックで 0 dB")
            )
        }
        Drag if mini && pointer.0 >= 149. => {
            let row = (pointer.1 * app.count as f32 * pen.s / pen.pix.height() as f32) as usize;
            let Some(track) = app.panes.get(row).and_then(|p| p.track()) else {
                return;
            };
            view::name(track, crate::i18n::current())
        }
        Drag => return,
        Close => tr("Mimi を終了").into(),
    };
    balloon(pen, &label, pointer, light);
}

fn placement((width, height): (f32, f32), (px, py): (f32, f32), tw: f32, th: f32) -> (f32, f32) {
    if height < 46. {
        let x = if px < width * 0.5 {
            width - tw - 4.
        } else {
            4.
        };
        return (x, (height - th) / 2.);
    }
    let x = (px - tw * 0.5).clamp(5., (width - tw - 5.).max(5.));
    let gap = if height < 120. { 6. } else { 19. };
    let y = if py + gap + th + 4. <= height {
        py + gap
    } else {
        (py - th - gap).max(3.)
    };
    (x, y)
}

pub fn balloon(pen: &mut Pen, label: &str, pointer: (f32, f32), light: bool) {
    let width = pen.pix.width() as f32 / pen.s;
    let height = pen.pix.height() as f32 / pen.s;
    let mini = height < 120.;
    let size = if mini { 11. } else { 12. };
    let mut lines = label
        .lines()
        .filter(|s| !s.trim().is_empty())
        .take(if mini { 1 } else { 4 });
    let count = lines.clone().count();
    if count == 0 || height < 20. || width < 100. {
        return;
    }
    let max = if height < 46. {
        width * 0.48
    } else {
        (width - 14.).min(505.)
    };
    let padding = if mini { 8. } else { 11. };
    let w = (lines
        .clone()
        .map(|s| pen.width(s, size, false))
        .fold(0., f32::max)
        + padding * 2.
        + 1.)
        .min(max);
    let h = if mini { 22. } else { 11. + count as f32 * 18. };
    let (x, y) = placement((width, height), pointer, w, h);
    let (bg, edge, text, detail) = if light {
        (0xffffff, 0xb1b5cc, 0x1f2334, 0x535b72)
    } else {
        (0x282936, 0x515367, 0xf6f6ff, 0xc9cada)
    };
    if !mini {
        pen.round(
            x + 1.,
            y + 2.,
            w,
            h,
            7.,
            if light { 0xc4c6d0 } else { 0x0c0d12 },
        );
    }
    pen.round(x, y, w, h, 7., edge);
    pen.round(x + 1., y + 1., w - 2., h - 2., 6., bg);
    for (i, s) in lines.by_ref().enumerate() {
        let row = y + h / 2. + 18. * (i as f32 - (count - 1) as f32 / 2.);
        pen.text(
            s,
            x + padding,
            row,
            size,
            if i == 0 {
                text
            } else {
                blend(text, detail, 0.9)
            },
            false,
            w - 2. * padding,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn balloons_do_not_cover_the_pointer_at_window_edges() {
        for (w, h) in [
            (680., 600.),
            (1350., 790.),
            (380., 30.),
            (460., 60.),
            (800., 90.),
        ] {
            let tw = if h < 120. { 165. } else { 460. };
            let th = if h < 120. { 22. } else { 47. };
            for p in [
                (0., 0.),
                (0., h - 1.),
                (w - 1., h - 1.),
                (w - 1., 0.),
                (w / 2., h / 2.),
            ] {
                let (x, y) = placement((w, h), p, tw, th);
                assert!(x >= 0. && x + tw <= w && y >= 0. && y + th <= h);
                assert!(p.0 < x || p.0 >= x + tw || p.1 < y || p.1 >= y + th);
            }
        }
    }
}
