//! Preset changes are saved separately from the running deadlines. A new
//! source, volume or fade is only applied to an alarm by Set or Change.
use super::*;
use crate::i18n::t as tr;
use timers::choices::{Choices, TIME};
use view::Icon;

#[derive(Clone, Copy, Default)]
pub(super) struct ClockDraft {
    choices: Choices,
    edited: bool,
    fade: bool,
    confirm_preview: bool,
}

impl ClockDraft {
    fn due(self, tm: &Timers, alarm: bool, t: f64) -> Option<f64> {
        let kind = self.choices.kind(alarm);
        let n = self.choices.value(kind);
        if alarm && !self.edited && tm.alarm_setting == Some((kind, n)) && tm.alarm.is_some() {
            return tm.alarm;
        }
        timers::target(&Choices::label(kind, n), alarm, t)
    }
}

impl Panel {
    fn alarm_volume(&self) -> Option<u8> {
        self.fields
            .get(1)?
            .trim()
            .parse::<u8>()
            .ok()
            .filter(|&v| v <= timers::MAX_VOLUME)
    }

    pub(super) fn setup_clock(&mut self, tm: &Timers, prefs: &store::Preferences) {
        let alarm = self.page == Some(Alarm);
        if self.page == Some(Sleep) && tm.sleep.is_some() {
            self.fields.clear();
            return;
        }
        let mut choices = prefs.clock;
        let fade = if alarm {
            prefs.alarm_fade
        } else {
            prefs.sleep_fade
        };
        if fade > 0 {
            choices.fade_seconds[alarm as usize] =
                fade.min(u32::from(timers::fade::MAX_SECONDS)) as u16
        }
        self.clock = ClockDraft {
            choices,
            fade: fade != 0,
            ..ClockDraft::default()
        };
        if alarm {
            self.wall_path = prefs.alarm_file.clone();
        }
        self.set(
            0,
            choices.fade_seconds[alarm as usize]
                .min(choices.max_fade(alarm))
                .to_string(),
        );
    }

    fn clamp_sleep_fade(&mut self) {
        let max = self.clock.choices.max_fade(false);
        if self.fields[0]
            .trim()
            .parse::<u32>()
            .is_ok_and(|n| n > u32::from(max))
        {
            self.set(0, max.to_string())
        }
    }

    fn toggle_fade(&mut self, alarm: bool) {
        let i = alarm as usize;
        let max = self.clock.choices.max_fade(alarm);
        if self.clock.fade {
            if let Ok(n) = self.fields[0].trim().parse::<u16>() {
                self.clock.choices.fade_seconds[i] = n.clamp(1, max)
            }
        } else {
            self.set(0, self.clock.choices.fade_seconds[i].min(max).to_string());
        }
        self.clock.fade = !self.clock.fade;
    }
}

impl Form<'_, '_, '_> {
    fn clock_slider(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        field: usize,
        kind: Option<usize>,
        limits: std::ops::RangeInclusive<u16>,
    ) {
        let (min, max) = limits.into_inner();
        let (x, y) = (self.origin.0 + x, self.origin.1 + y);
        let s = &self.panel.fields[field];
        let value = match kind {
            Some(k) => Choices::parse(k, s),
            None => s.trim().parse().ok(),
        }
        .unwrap_or(min)
        .clamp(min, max);
        let fraction = if field == 0 && kind.is_none() {
            timers::fade::fraction(value.into(), min.into(), max.into())
        } else {
            f32::from(value - min) / f32::from(max - min)
        };
        let offset = w * fraction;
        self.pen
            .round(x, y - 2., w, 4., 2., blend(self.line, self.sub, 0.2));
        self.pen.rect(x, y - 2., offset, 4., self.accent);
        if field == 1 {
            let unity = x + w * 100. / f32::from(max);
            self.pen.rect(unity - 1., y - 6., 2., 12., self.sub);
            for (label, at) in [("0", x), ("100", unity), ("150", x + w)] {
                self.pen.center(label, at, y + 17., 11., self.sub, false);
            }
        } else if kind.is_none() {
            let mut last = x - 30.;
            for seconds in [1, 10, 30, 60, max] {
                if seconds > max {
                    continue;
                }
                let at = x + w * timers::fade::fraction(seconds.into(), min.into(), max.into());
                if at - last < 21. || (seconds != max && x + w - at < 24.) {
                    continue;
                }
                self.pen
                    .center(&seconds.to_string(), at, y + 17., 11., self.sub, false);
                last = at;
            }
        }
        let cmd = Slide(field, min, max);
        let (px, py) = self.panel.point;
        if self.panel.slider == Some(cmd)
            || ((x - 7. ..x + w + 7.).contains(&px) && (py - y).abs() < 16.)
        {
            self.pen
                .dot(x + offset, y, 11., blend(self.bg, self.accent, 0.25));
        }
        self.pen.dot(x + offset, y, 6., self.accent);
        self.panel.hits.push((cmd, [x - 7., y - 16., w + 14., 32.]));
    }

    fn clock_rule(&mut self, y: f32, w: f32) {
        self.pen.rect(
            self.origin.0 + 23.,
            self.origin.1 + y,
            w - 46.,
            1.,
            self.line,
        );
    }

    fn clock_icon(&mut self, icon: Icon, x: f32, y: f32, size: f32, color: u32) {
        icon.draw(self.pen, self.origin.0 + x, self.origin.1 + y, size, color)
    }

    fn clock_value(&mut self, x: f32, y: f32, s: &str, w: f32) {
        self.pen.text(
            s,
            self.origin.0 + x,
            self.origin.1 + y,
            17.,
            self.accent,
            true,
            w,
        );
    }

    fn fade_control(&mut self, w: f32, y: f32, alarm: bool) {
        let label = if alarm {
            tr("フェードイン")
        } else {
            tr("フェードアウト")
        };
        self.switch(23., y - 17., 36., "", Pick(13), self.panel.clock.fade);
        self.text(69., y, 13., label, false, 96.);
        self.panel.hits.push((
            Pick(13),
            [self.origin.0 + 59., self.origin.1 + y - 17., 106., 34.],
        ));
        if self.panel.clock.fade {
            let max = self.panel.clock.choices.max_fade(alarm);
            self.clock_slider(175., y, w - 302., 0, None, 1..=max);
            self.field(w - 111., y - 18., 58., 0, tr("秒数"));
        } else {
            self.pen.round(
                self.origin.0 + w - 111.,
                self.origin.1 + y - 18.,
                58.,
                36.,
                7.,
                self.key,
            );
            let n = self.panel.clock.choices.fade_seconds[alarm as usize]
                .min(self.panel.clock.choices.max_fade(alarm));
            self.pen.center(
                &n.to_string(),
                self.origin.0 + w - 82.,
                self.origin.1 + y,
                14.,
                self.sub,
                false,
            );
        }
        self.text(w - 47., y, 13., tr("秒"), !self.panel.clock.fade, 24.);
    }

    fn presets(&mut self, w: f32, kind: usize, editing: bool, top: f32) -> f32 {
        let choices = self.panel.clock.choices;
        let first = self.panel.hits.len();
        let row = if kind != 0 {
            self.segments(
                23.,
                top,
                w - 46.,
                &[(tr("時刻を指定"), Pick(10)), (tr("今からの時間"), Pick(11))],
                usize::from(kind != TIME),
            );
            top + 52.
        } else {
            top
        };
        let labels = choices.values[kind].map(|v| {
            if kind == TIME {
                Choices::label(kind, v)
            } else {
                trf!("{v} 分", v = v)
            }
        });
        let items: [(&str, Cmd); 5] = std::array::from_fn(|i| (labels[i].as_str(), Pick(i)));
        self.segments(23., row, w - 46., &items, choices.indices[kind]);
        if editing {
            self.panel.hits.truncate(first);
        }
        row + 60.
    }

    fn clock_editor(&mut self, w: f32, h: f32, kind: usize, y: f32) {
        let time = kind == TIME;
        self.text(
            23.,
            y,
            12.,
            if time {
                tr("24時間表記で入力してください（00:00 ～ 23:59）。")
            } else {
                tr("1 ～ 720 分の範囲で設定できます。")
            },
            true,
            w - 46.,
        );
        self.clock_slider(30., y + 42., w - 178., 0, Some(kind), Choices::limits(kind));
        self.field(
            w - 138.,
            y + 24.,
            if time { 115. } else { 81. },
            0,
            if time { "07:00" } else { tr("分数") },
        );
        if !time {
            self.text(w - 47., y + 42., 13., tr("分"), false, 24.)
        }
        if self.panel.error.is_empty() {
            self.clock_rule(h - 74., w)
        }
        self.button(23., h - 58., 96., tr("キャンセル"), Close, false);
        self.button(w - 121., h - 58., 98., tr("保存"), Apply, true)
    }

    fn alarm_source(&mut self, w: f32, y: f32, tm: &Timers) {
        let selected = self.panel.wall_path.is_some();
        let file = self
            .panel
            .wall_path
            .as_ref()
            .and_then(|v| v.file_name())
            .map(|v| v.to_string_lossy().into_owned())
            .unwrap_or_else(|| tr("内蔵アラーム音").into());
        let width = if selected { w - 188. } else { w - 147. };
        self.button(23., y, width, "", Pick(5), false);
        self.clock_icon(Icon::Folder, 42., y + 17., 16., self.fg);
        self.text(56., y + 17., 13., &file, false, width - 42.);
        if selected {
            self.button(w - 158., y, 34., "", Pick(6), false);
            self.clock_icon(Icon::Close, w - 141., y + 17., 15., self.fg);
        }
        let preview = tm.previewing();
        self.button(w - 117., y, 94., "", Pick(8), false);
        self.clock_icon(
            if preview { Icon::Pause } else { Icon::Play },
            w - 97.,
            y + 17.,
            16.,
            self.fg,
        );
        self.text(
            w - 84.,
            y + 17.,
            13.,
            if preview { tr("停止") } else { tr("試聴") },
            false,
            57.,
        );
        let sy = y + 66.;
        self.clock_icon(Icon::Speaker, 33., sy, 20., self.fg);
        let loud = self.panel.fields[1]
            .trim()
            .parse::<u16>()
            .is_ok_and(|v| v > 100);
        let ink = if loud && self.bg == 0xffffff {
            0xb12d46
        } else if loud {
            0xff98a2
        } else {
            self.fg
        };
        let original = self.fg;
        let accent = self.accent;
        if loud {
            self.accent = ink;
        }
        self.clock_slider(53., sy, w - 180., 1, None, 0..=timers::MAX_VOLUME.into());
        self.fg = ink;
        self.field(w - 111., sy - 18., 58., 1, "20");
        self.fg = original;
        self.accent = accent;
        self.pen.text(
            "%",
            self.origin.0 + w - 47.,
            self.origin.1 + sy,
            13.,
            ink,
            loud,
            19.,
        );
    }
}

fn running(f: &mut Form<'_, '_, '_>, tm: &Timers, end: f64, w: f32, h: f32) {
    let t = timers::now();
    let fraction = tm.remaining_fraction(t);
    let (cx, cy) = (f.origin.0 + 55., f.origin.1 + 97.);
    f.pen.dot(cx, cy, 26.5, f.line);
    f.pen.dot(cx, cy, 23.5, f.bg);
    let mut arc = tiny_skia::PathBuilder::new();
    arc.move_to(cx, cy - 25.);
    let count = (fraction * 96.).ceil() as usize;
    for n in 1..=count {
        let angle = std::f32::consts::TAU * fraction * n as f32 / count as f32;
        arc.line_to(cx + 25. * angle.sin(), cy - 25. * angle.cos());
    }
    f.pen.stroke(arc, 3., f.accent);
    f.clock_icon(Icon::Moon, 55., 97., 26., f.accent);
    f.text(98., 77., 13., tr("残り時間"), true, 150.);
    let left = view::time((end - t).max(0.).ceil());
    f.text(98., 108., 28., &left, false, w - 218.);
    f.text(w - 105., 77., 13., tr("終了予定"), true, 86.);
    f.clock_value(w - 105., 108., &timers::display(end), 80.);
    f.clock_rule(h - 75., w);
    f.button(23., h - 58., 138., tr("タイマーを解除"), Alt, false);
    f.button(w - 131., h - 58., 108., tr("10分延長"), Pick(7), true);
}

pub(super) fn ringing(f: &mut Form<'_, '_, '_>, tm: &Timers, w: f32, h: f32) {
    let x = f.origin.0;
    let y = f.origin.1;
    f.pen
        .dot(x + 58., y + 90., 29., blend(f.bg, f.accent, 0.17));
    f.clock_icon(Icon::Alarm, 58., 90., 30., f.accent);
    f.pen.text(
        &tm.ring_time,
        x + 107.,
        y + 88.,
        34.,
        f.accent,
        true,
        w - 140.,
    );
    f.text(
        23.,
        128.,
        13.,
        tm.sound_status().unwrap_or(tr("設定した時刻になりました")),
        true,
        w - 46.,
    );
    if let Some(elapsed) = tm.alarm_elapsed(timers::now()) {
        f.text(
            23.,
            152.,
            14.,
            &trf!("セットから {elapsed}", elapsed = elapsed),
            false,
            w - 46.,
        );
    }
    f.button(
        23.,
        h - 58.,
        (w - 57.) / 2.,
        tr("5分後にもう一度"),
        Alt,
        false,
    );
    f.button(
        (w + 11.) / 2.,
        h - 58.,
        (w - 57.) / 2.,
        tr("目覚ましを止める"),
        Apply,
        true,
    );
}

pub(super) fn draw(
    f: &mut Form<'_, '_, '_>,
    prefs: &store::Preferences,
    tm: &Timers,
    page: Page,
    w: f32,
    h: f32,
) {
    if let (Sleep, Some(end)) = (page, tm.sleep) {
        return running(f, tm, end, w, h);
    }
    let draft = f.panel.clock;
    let kind = if let ClockEdit(k) = page {
        k
    } else {
        draft.choices.kind(page == Alarm)
    };
    let alarm = kind != 0;
    let editing = matches!(page, ClockEdit(_));
    let t = timers::now();
    let active = tm.alarm.filter(|_| alarm && !editing);
    let shift = if let Some(elapsed) = tm.alarm_elapsed(t).filter(|_| alarm && !editing) {
        let label = if let Some(at) = active {
            let state = if tm.snoozing {
                tr("スヌーズ中")
            } else {
                tr("設定中")
            };
            trf!(
                "{state}  ·  {}  ·  {}%  ·  セットから {elapsed}",
                timers::scheduled(t, at),
                prefs.alarm_volume,
                state = state,
                elapsed = elapsed
            )
        } else {
            trf!(
                "前回の目覚まし  ·  セットから停止まで {elapsed}",
                elapsed = elapsed
            )
        };
        f.text(23., 73., 13., &label, false, w - 46.);
        34.
    } else {
        0.
    };
    let y = f.presets(w, kind, editing, 65. + shift);
    if editing {
        return f.clock_editor(w, h, kind, y);
    }
    f.text(
        23.,
        y,
        12.,
        tr("ダブルクリックまたは F2 で時間を編集できます。"),
        true,
        w - 88.,
    );
    let p = f.panel.point;
    let r = [f.origin.0 + w - 55., f.origin.1 + y - 16., 32., 32.];
    if (r[0]..r[0] + 32.).contains(&p.0) && (r[1]..r[1] + 32.).contains(&p.1) {
        f.pen.round(r[0], r[1], 32., 32., 7., f.key)
    }
    f.panel.hits.push((Pick(9), r));
    f.clock_icon(Icon::Edit, w - 39., y, 16., f.fg);
    f.clock_rule(y + 26., w);
    if alarm {
        f.alarm_source(w, y + 41., tm);
        f.fade_control(w, y + 157., true);
        if let Some(status) = tm.sound_status() {
            f.pen.text(
                status,
                f.origin.0 + 23.,
                f.origin.1 + y + 193.,
                12.,
                f.accent,
                false,
                w - 46.,
            );
        } else {
            f.text(
                23.,
                y + 193.,
                12.,
                tr("全体音量とは独立しています。再生できない場合は内蔵音を鳴らします。"),
                true,
                w - 46.,
            );
        }
        f.text(
            23.,
            y + 218.,
            12.,
            tr("Mimi 起動中に 1 回。PC のスリープ中は復帰時に鳴ります。"),
            true,
            w - 46.,
        );
        let volume = f.panel.alarm_volume();
        let stop = if draft.fade && volume != Some(0) {
            tr("自動停止は 10 分後かフェード終了 1 分後の遅い方です。")
        } else {
            tr("10 分後に自動停止します。")
        };
        f.text(23., y + 237., 12., stop, true, w - 46.);
        let guidance = match volume {
            Some(0) => tr("音量 0% では音は鳴りません。画面だけでお知らせします。"),
            Some(101..) => tr("100% を超えると増幅します。ヘッドホンの音量にご注意ください。"),
            _ => tr("音量は 0～150%。100% を超える場合は初回に確認します。"),
        };
        f.text(23., y + 261., 12., guidance, false, w - 46.);
    } else {
        f.fade_control(w, y + 58., false);
        f.text(
            23.,
            y + 104.,
            12.,
            tr("指定した時間が経つと、すべてのペインを一時停止します。"),
            true,
            w - 46.,
        );
    }
    if f.panel.error.is_empty() {
        f.clock_rule(h - 82., w)
    }
    let due = draft.due(tm, alarm, t);
    if alarm {
        f.text(23., h - 58., 12., tr("鳴る時刻"), true, 111.);
        let text = due
            .map(|v| timers::scheduled(t, v))
            .unwrap_or_else(|| "—".into());
        f.clock_value(23., h - 36., &text, 162.);
        if active.is_some() {
            f.button(w - 230., h - 62., 90., tr("解除"), Alt, false)
        }
    } else {
        f.text(23., h - 42., 13., tr("終了予定"), true, 65.);
        f.clock_value(
            93.,
            h - 42.,
            &due.map(timers::display).unwrap_or_default(),
            106.,
        );
    }
    let label = if active.is_some() {
        tr("変更")
    } else if alarm {
        tr("セットする")
    } else {
        tr("開始")
    };
    f.button(w - 130., h - 62., 107., label, Apply, true)
}

fn slider_value(x: f32, left: f32, width: f32, lo: u16, hi: u16) -> u16 {
    lo + (((x - left) / width).clamp(0., 1.) * f32::from(hi - lo)).round() as u16
}

impl App<'_> {
    pub(super) fn clock_slider_at(&mut self, x: f32) {
        let Some(cmd @ Slide(i, lo, hi)) = self.panel.slider else {
            return;
        };
        let Some((_, r)) = self.panel.hits.iter().find(|h| h.0 == cmd) else {
            return;
        };
        let (left, width) = (r[0] + 7., r[2] - 14.);
        let n = if i == 0 && matches!(self.panel.page, Some(Alarm | Sleep)) {
            timers::fade::seconds((x - left) / width, lo.into(), hi.into()) as u16
        } else {
            slider_value(x, left, width, lo, hi)
        };
        let text = if let Some(ClockEdit(k)) = self.panel.page {
            Choices::label(k, n)
        } else {
            n.to_string()
        };
        self.panel.set(i, text);
        self.panel.error.clear();
        self.update_preview()
    }

    fn edit_choice(&mut self, kind: usize) {
        self.timers.stop_preview();
        let draft = self.panel.clock;
        self.show(ClockEdit(kind));
        self.panel.clock = draft;
        self.panel
            .set(0, Choices::label(kind, draft.choices.value(kind)));
    }

    fn save_choice(&mut self, kind: usize) {
        let Some(value) = Choices::parse(kind, &self.panel.fields[0]) else {
            self.panel.error = if kind == TIME {
                tr("時刻を 00:00 ～ 23:59 で入力してください")
            } else {
                tr("1 ～ 720 分の整数で入力してください")
            }
            .into();
            return;
        };
        let mut choices = self.panel.clock.choices;
        choices.values[kind][choices.indices[kind]] = value;
        let stored = &mut self.store.data.prefs.clock;
        stored.values[kind] = choices.values[kind];
        stored.indices[kind] = choices.indices[kind];
        if kind != 0 {
            stored.relative = choices.relative
        }
        self.end_panel();
        self.panel.clock.choices = choices;
        self.panel.clock.edited = true;
        if kind == 0 {
            self.panel.clamp_sleep_fade()
        }
    }

    pub(super) fn clock_action(&mut self, page: Page, c: Cmd) {
        if let ClockEdit(kind) = page {
            if c == Apply {
                self.save_choice(kind)
            }
            return;
        }
        if page == Sleep && self.timers.sleep.is_some() {
            match c {
                Pick(7) => {
                    self.timers.extend_sleep(&mut self.player);
                    if self.timers.sleep.is_none() {
                        self.end_panel()
                    }
                }
                Alt => {
                    self.timers.cancel_sleep(&mut self.player);
                    self.end_panel()
                }
                _ => {}
            }
            return;
        }
        // A running timer may have expired just before a pointer release.
        if self.panel.fields.is_empty() {
            self.end_panel();
            return;
        }
        let alarm = page == Alarm;
        let kind = self.panel.clock.choices.kind(alarm);
        match c {
            Pick(n @ 0..=4) => {
                self.panel.clock.choices.indices[kind] = n;
                self.panel.clock.edited = true;
                if !alarm {
                    self.panel.clamp_sleep_fade()
                }
                let double = self
                    .panel
                    .click
                    .is_some_and(|(last, t)| last == c && t.elapsed().as_millis() < 460);
                self.panel.click = Some((c, std::time::Instant::now()));
                if double {
                    self.edit_choice(kind)
                }
            }
            Pick(9) => self.edit_choice(kind),
            Pick(10 | 11) => {
                self.panel.click = None;
                self.panel.clock.choices.relative = c == Pick(11);
                self.panel.clock.edited = true;
            }
            Pick(5 | 6) => {
                self.timers.stop_preview();
                if c == Pick(6) {
                    self.panel.wall_path = None;
                } else if let Some(path) = crate::pick(self.window())
                    .into_iter()
                    .find(|p| crate::supported(p))
                {
                    self.panel.wall_path = Some(path)
                }
            }
            Pick(13) => self.panel.toggle_fade(alarm),
            Alt if alarm => {
                self.timers.stop();
                self.end_panel()
            }
            Pick(8) if self.timers.previewing() => self.timers.stop_preview(),
            Pick(8) | Apply => self.apply_clock(alarm, c == Pick(8)),
            _ => (),
        }
    }

    fn request_alarm_boost(&mut self, preview: bool) {
        self.timers.stop_preview();
        // A pointer release in the confirmation must not keep dragging the
        // underlying slider when the draft is restored.
        self.panel.slider = None;
        self.panel.clock.confirm_preview = preview;
        self.show(Check(Confirm::Loud));
    }

    pub(super) fn confirm_alarm_boost(&mut self) {
        if self.panel.page == Some(Alarm) {
            self.store.data.prefs.alarm_boost_confirmed = true;
            self.schedule();
            self.apply_clock(true, self.panel.clock.confirm_preview);
        }
    }

    pub fn update_preview(&mut self) {
        if !self.timers.previewing() || self.panel.page != Some(Alarm) {
            return;
        }
        if let Some(volume) = self.panel.alarm_volume() {
            if timers::needs_confirmation(volume, &self.store.data.prefs) {
                self.request_alarm_boost(true);
            } else {
                self.timers.preview_volume(volume);
            }
        }
    }

    fn apply_clock(&mut self, alarm: bool, preview: bool) {
        let draft = self.panel.clock;
        let mut choices = draft.choices;
        let kind = choices.kind(alarm);
        let n = choices.value(kind);
        let mut prefs = self.store.data.prefs.clone();
        if alarm {
            let Some(vol) = self.panel.alarm_volume() else {
                self.panel.error = trf!("音量は 0 ～ {} で指定してください", timers::MAX_VOLUME);
                return;
            };
            if timers::needs_confirmation(vol, &prefs) {
                return self.request_alarm_boost(preview);
            }
            prefs.alarm_volume = vol;
            prefs.alarm_file = self.panel.wall_path.clone();
            if preview {
                self.timers.preview(&self.player, &prefs);
                return;
            }
        }
        let fade = if draft.fade {
            let max = choices.max_fade(alarm);
            let Some(seconds) = self.panel.fields[0]
                .trim()
                .parse::<u16>()
                .ok()
                .filter(|s| (1..=max).contains(s))
            else {
                self.panel.error = trf!("フェードは 1 ～ {max} 秒で指定してください", max = max);
                return;
            };
            choices.fade_seconds[alarm as usize] = seconds;
            u32::from(seconds)
        } else {
            0
        };
        let t = timers::now();
        let Some(end) = draft.due(&self.timers, alarm, t) else {
            self.panel.error = tr("時刻を確認してください").into();
            return;
        };
        if end <= t {
            return;
        }
        if alarm {
            prefs.alarm_fade = fade;
            self.timers.schedule_alarm(t, end, (kind, n));
        } else {
            prefs.sleep_fade = fade;
            self.timers.schedule_sleep(t, end);
        }
        prefs.clock = choices;
        self.store.data.prefs = prefs;
        self.end_panel();
        if alarm {
            self.notify(trf!("目覚まし  ·  {}", timers::scheduled(t, end)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_selection_is_temporary_and_short_sleep_caps_fade() {
        let mut prefs = store::Preferences {
            sleep_fade: 180,
            ..store::Preferences::default()
        };
        prefs.clock.values[0][0] = 1;
        let mut panel = Panel::new(Sleep, vec![String::new()]);
        panel.setup_clock(&Timers::default(), &prefs);
        panel.clock.choices.indices[0] = 0;
        panel.clamp_sleep_fade();
        assert_eq!(panel.fields[0], "60");
        panel.toggle_fade(false);
        assert!(!panel.clock.fade);
        panel.toggle_fade(false);
        assert_eq!(panel.fields[0], "60");
        assert_eq!(prefs.clock.indices[0], 1);
    }

    #[test]
    fn editing_volume_alone_does_not_restart_relative_or_snoozed_alarm() {
        let mut tm = Timers::default();
        tm.alarm = Some(10_300.);
        tm.alarm_setting = Some((timers::choices::DELAY, 30));
        let mut d = ClockDraft::default();
        d.choices.relative = true;
        assert_eq!(d.due(&tm, true, 10_000.), tm.alarm);
        d.edited = true;
        assert_eq!(d.due(&tm, true, 10_000.), Some(11_800.));
    }

    #[test]
    fn full_day_and_minute_sliders_reach_both_ends() {
        for (lo, hi) in [(0, 1439), (1, 720), (0, 150)] {
            assert_eq!(slider_value(-30., 20., 280., lo, hi), lo);
            assert_eq!(slider_value(320., 20., 280., lo, hi), hi);
        }
    }

    #[test]
    fn alarm_accepts_mute_and_confirmed_boost_and_restores_ten_minute_fade() {
        let prefs = store::Preferences {
            alarm_fade: 600,
            ..store::Preferences::default()
        };
        let mut panel = Panel::new(Alarm, vec!["".to_string(), "".to_string()]);
        panel.setup_clock(&Timers::default(), &prefs);
        panel.toggle_fade(true);
        panel.toggle_fade(true);
        assert_eq!(panel.fields[0], "600");
        for (text, expected) in [
            ("0", Some(0)),
            ("100", Some(100)),
            (" 150 ", Some(150)),
            ("151", None),
            ("-1", None),
            ("", None),
        ] {
            panel.set(1, text.into());
            assert_eq!(panel.alarm_volume(), expected);
        }
    }
}
