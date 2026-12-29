use super::*;
use crate::i18n::t as tr;
pub(super) fn draw(
    f: &mut Form<'_, '_, '_>,
    store: &Store,
    p: &crate::player::Pane,
    w: f32,
    h: f32,
) {
    let saved = &store.data.eq_presets;
    f.text(23., 71., 12., tr("標準"), true, 192.);
    f.text(
        247.,
        71.,
        12.,
        tr("マイプリセット　・　全ペイン共通"),
        true,
        250.,
    );
    for (n, (title, gains)) in PRESETS.iter().enumerate() {
        f.button(
            23.,
            91. + 43. * n as f32,
            206.,
            tr(title),
            Pick(n),
            p.eq == *gains,
        )
    }
    f.panel.offset = f.panel.offset.min(saved.len().saturating_sub(6));
    if saved.is_empty() {
        f.text(
            247.,
            126.,
            13.,
            tr("現在の10帯域の値を保存できます。"),
            true,
            w - 262.,
        );
    }
    for (j, (k, (title, gains))) in saved
        .iter()
        .enumerate()
        .skip(f.panel.offset)
        .take(6)
        .enumerate()
    {
        let y = 91. + 43. * j as f32;
        f.button(
            247.,
            y,
            191.,
            title,
            Pick(PRESETS.len() + k),
            p.eq == *gains,
        );
        f.button(446., y, 57., tr("削除"), Delete(k), false)
    }
    f.field(23., h - 56., 307., 0, tr("プリセット名（40文字以内）"));
    f.button(340., h - 55., 163., tr("現在の設定を保存"), Apply, true);
}
fn validate(name: &str) -> Result<(), &'static str> {
    if name.trim().is_empty() || name.chars().count() > 40 {
        return Err(tr("名前を 1 ～ 40 文字で入力してください"));
    }
    if PRESETS
        .iter()
        .any(|(key, _)| *key == name || tr(key) == name)
    {
        return Err(tr("標準プリセットと同じ名前は使えません"));
    }
    Ok(())
}
impl App<'_> {
    pub(super) fn preset_action(&mut self, i: usize, c: Cmd) {
        match c {
            Pick(k) => {
                let gains = if k < PRESETS.len() {
                    PRESETS[k].1
                } else {
                    self.store.data.eq_presets[k - PRESETS.len()].1
                };
                self.player.panes[i].eq = gains;
                self.player.panes[i].eq_on = true;
                self.player.apply(i);
                self.end_panel()
            }
            Delete(k) => self.show(Check(Confirm::DeletePreset(k))),
            Apply => {
                if !self.store.available() {
                    self.panel.error = tr("この起動では保存できません").into();
                    return;
                }
                let name = self.panel.fields[0].trim();
                if let Err(e) = validate(name) {
                    self.panel.error = e.into();
                    return;
                }
                if let Some(k) = self
                    .store
                    .data
                    .eq_presets
                    .iter()
                    .position(|(key, _)| key == name)
                {
                    self.show(Check(Confirm::OverwritePreset(i, k)))
                } else {
                    self.store
                        .data
                        .eq_presets
                        .push((name.into(), self.player.panes[i].eq));
                    self.end_panel();
                    self.flush_library();
                }
            }
            _ => (),
        }
    }
}
#[test]
fn builtins_cannot_be_overwritten() {
    assert!(validate(" ").is_err());
    assert!(validate(PRESETS[2].0).is_err());
    assert!(validate(&tr("雨").repeat(40)).is_ok());
    assert!(validate(&tr("雨").repeat(41)).is_err());
}
