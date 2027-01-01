use super::*;
pub(super) fn fit(p: &mut Pen, text: &str, (x, y): Pt, sz: f32, width: f32, ink: u32, bold: bool) {
    let mut size = sz;
    while size > sz * 0.73 && p.width(text, size, bold) > width {
        size -= 0.5;
    }
    if p.width(text, size, bold) > width {
        p.text(text, x - width * 0.5, y, size, ink, bold, width)
    } else {
        p.center(text, x, y, size, ink, bold)
    }
}
pub(super) fn contrast(c: u32) -> u32 {
    if ((c >> 16) & 255) * 299 + ((c >> 8) & 255) * 587 + (c & 255) * 114 > 152000 {
        0x1c192c
    } else {
        0xffffff
    }
}
fn span(n: u16) -> String {
    match (n / 60, n % 60) {
        (0, m) => format!("{}{}", m, tr("分")),
        (h, 0) => format!("{}{}", h, tr("時間")),
        (h, m) if crate::i18n::current() == 2 => format!("{h}h {m}min"),
        (h, m) => format!("{}{}{}{}", h, tr("時間"), m, tr("分")),
    }
}
fn label(kind: usize, n: u16) -> String {
    match kind {
        TIME => Choices::label(TIME, n),
        0 => span(n),
        _ => format!("{}{}", span(n), tr("後")),
    }
}
// Decide the line breaks first. All five hands and both lines of a
// duration share one font size, even when a translated suffix is long.
pub(super) struct PresetLabels {
    lines: [[String; 2]; 5],
    size: f32,
    bold: bool,
}

impl PresetLabels {
    pub(super) fn new(
        p: &mut Pen,
        kind: usize,
        values: [u16; 5],
        width: f32,
        size: f32,
        dial: bool,
    ) -> Self {
        let compact = dial && kind != TIME && crate::i18n::current() == 2;
        let text = |n| if compact { span(n) } else { label(kind, n) };
        let lines = values.map(|n| {
            let whole = text(n);
            if kind != TIME
                && n > 60
                && !n.is_multiple_of(60)
                && (dial || p.width(&whole, size, false) > width)
            {
                [span(n - n % 60), text(n % 60)]
            } else {
                [whole, String::new()]
            }
        });
        let mut size = size;
        while size > 1.
            && lines
                .iter()
                .flatten()
                .any(|s| p.width(s, size, dial) > width)
        {
            size -= 0.5;
        }
        Self {
            lines,
            size,
            bold: dial,
        }
    }

    pub(super) fn draw(&self, pen: &mut Pen, i: usize, x: f32, y: f32, color: u32) {
        let [first, second] = &self.lines[i];
        let dy = if second.is_empty() {
            0.
        } else {
            self.size * 0.58
        };
        pen.center(first, x, y - dy, self.size, color, self.bold);
        if !second.is_empty() {
            pen.center(second, x, y + dy, self.size, color, self.bold);
        }
    }
}

impl Form<'_, '_, '_> {
    fn choices_row(&mut self, kind: usize, left: f32, top: f32, width: f32) {
        let o = self.panel.clock.choices;
        let w = (width - 24.) / 5.;
        let labels = PresetLabels::new(self.pen, kind, o.values[kind], w - 4., 13., false);
        for i in 0..5 {
            let x = self.origin.0 + left + (w + 6.) * i as f32;
            let y = self.origin.1 + top;
            let on = i == o.indices[kind];
            let hot = self.target(Pick(i), [x, y, w, 40.]);
            self.pen.round(
                x,
                y,
                w,
                40.,
                7.,
                if on || hot { self.accent } else { self.line },
            );
            self.pen.round(
                x + 1.,
                y + 1.,
                w - 2.,
                38.,
                6.,
                if on {
                    blend(self.bg, self.accent, 0.14)
                } else {
                    self.key
                },
            );
            labels.draw(
                self.pen,
                i,
                x + w * 0.5,
                y + 20.,
                if on { self.accent } else { self.fg },
            );
        }
    }
    fn clock_number(&mut self, kind: usize, x: f32, y: f32, w: f32, h: f32) {
        let o = self.panel.clock.choices;
        if self.panel.clock.typing {
            self.field(
                x,
                y - 18.,
                w - 46.,
                self.panel.fields.len() - 1,
                if kind == TIME {
                    "07:35"
                } else if kind == 0 {
                    "30"
                } else {
                    "1:30"
                },
            );
            self.button(x + w - 40., y - 17., 40., "", Pick(34), true);
            self.clock_icon(Icon::Check, x + w - 20., y, 18., contrast(self.accent));
            return;
        }
        let txt = label(kind, o.value(kind));
        let (x, y) = (x + self.origin.0, y + self.origin.1);
        let sleep = kind == 0;
        let hot = self.target(if sleep { Hand(6) } else { Pick(9) }, [x, y - h / 2., w, h]);
        let width = w - 23.;
        let center = x + width / 2.;
        let c = if sleep { 0xf7f1ff } else { self.accent };
        if kind == TIME {
            fit(self.pen, &txt, (center, y), h * 0.81, width, c, false);
        } else {
            let mut parts = Vec::<(bool, String)>::new();
            for ch in txt.chars() {
                if parts.last().is_none_or(|p| p.0 != ch.is_ascii_digit()) {
                    parts.push((ch.is_ascii_digit(), String::new()))
                }
                parts.last_mut().unwrap().1.push(ch);
            }
            let mut size = h * 0.81;
            let mut widths = Vec::new();
            loop {
                widths.clear();
                for (number, text) in &parts {
                    widths.push(
                        self.pen
                            .width(text, if *number { size } else { size * 0.44 }, false)
                            + 2.,
                    );
                }
                if widths.iter().sum::<f32>() <= width || size <= 18. {
                    break;
                }
                size -= 1.;
            }
            let mut left = center - widths.iter().sum::<f32>() * 0.5;
            for ((number, text), dx) in parts.iter().zip(widths) {
                let (sz, dy) = if *number {
                    (size, 0.)
                } else {
                    (size * 0.44, size * 0.14)
                };
                self.pen.text(text, left, y + dy, sz, c, false, dx);
                left += dx;
            }
        }
        Icon::Edit.draw(
            self.pen,
            x + w - 11.,
            y,
            15.,
            if hot || sleep { c } else { self.sub },
        );
    }
    fn clock_header(&mut self, w: f32, alarm: bool) {
        self.pen
            .rect(self.origin.0, self.origin.1 + 60., w, 1., self.line);
        self.clock_icon(
            if alarm { Icon::Alarm } else { Icon::Moon },
            32.,
            31.,
            22.,
            self.accent,
        );
        if alarm {
            self.segments(
                160.,
                14.,
                (w - 268.).min(260.),
                &[(tr("時刻を指定"), Pick(10)), (tr("今からの時間"), Pick(11))],
                self.panel.clock.choices.relative as usize,
            );
        }
        if !self.panel.fields.is_empty() {
            let hot = self.target(
                Pick(29),
                [self.origin.0 + w - 98., self.origin.1 + 13., 36., 36.],
            );
            self.clock_icon(
                Icon::Reset,
                w - 80.,
                31.,
                18.,
                if hot { self.accent } else { self.sub },
            );
        }
    }
    fn dial_area(&mut self, x: f32, top: f32, w: f32, h: f32, compact: bool) {
        let o = self.panel.clock.choices;
        if o.relative {
            self.clock_icon(Icon::Moon, x + 26., top + 17., 17., self.accent);
            self.text(x + 42., top + 17., 13., tr("今からの時間"), false, 124.);
        } else {
            self.segments(
                x + 13.,
                top,
                147.,
                &[(tr("24時間"), Pick(14)), (tr("12時間"), Pick(15))],
                o.half as usize,
            );
            let left = if compact { x + 178. } else { x + w - 147. };
            if o.half {
                self.segments(
                    left,
                    top,
                    133.,
                    &[(tr("午前"), Pick(18)), (tr("午後"), Pick(19))],
                    (o.value(TIME) >= 720) as usize,
                );
            } else {
                self.segments(
                    left,
                    top,
                    133.,
                    &[(tr("0時 ↓"), Pick(16)), (tr("0時 ↑"), Pick(17))],
                    o.midnight_top as usize,
                );
            }
        }
        let y = if compact { top } else { top + h - 34. };
        let sx = if compact {
            x + w - 228.
        } else {
            x + (w - 216.) / 2.
        };
        let (s1, s2) = if o.fine { (1, 5) } else { (5, 1) };
        self.button(
            sx,
            y,
            83.,
            &format!("{}{} ↔", s1, tr("分")),
            Pick(20),
            false,
        );
        self.text(
            sx + 94.,
            y + 17.,
            12.,
            &format!("Shift  ·  {}{}", s2, tr("分")),
            true,
            123.,
        );
        let height = h - if compact { 38. } else { 78. };
        let geom = Dial {
            x: self.origin.0 + x + w / 2.,
            y: self.origin.1 + top + 36. + height / 2.,
            s: (height / 450.).min((w - 6.) / 500.),
        };
        dial::draw(self, geom);
    }
    fn sound_controls(&mut self, x: f32, y: f32, w: f32, tm: &Timers) {
        self.origin.0 += x;
        self.text(23., y + 6., 13., tr("アラーム音"), true, w - 46.);
        self.alarm_source(w, y + 28., tm);
        self.fade_control(w, y + 151., true);
        self.origin.0 -= x;
    }
    #[cfg(windows)]
    fn awake_switch(&mut self, x: f32, y: f32, w: f32) {
        self.switch(
            x + 23.,
            y,
            w - 46.,
            tr("PC の自動スリープを防ぐ"),
            Pick(24),
            self.panel.clock.keep_awake,
        );
    }
    fn sound_note(&mut self, x: f32, y: f32, w: f32, tm: &Timers) {
        let status = tm.sound_status();
        let text = status.unwrap_or_else(|| match self.panel.alarm_volume() {
            Some(0) => tr("音量 0% では音は鳴りません。画面だけでお知らせします。"),
            Some(101..) => tr("100% を超えると増幅します。ヘッドホンの音量にご注意ください。"),
            #[cfg(windows)]
            _ if self.panel.clock.keep_awake => {
                tr("今回の目覚ましのみ。画面は通常どおり消灯します。")
            }
            _ => tr("Mimi 起動中に 1 回。PC のスリープ中は復帰時に鳴ります。"),
        });
        fit(
            self.pen,
            text,
            (self.origin.0 + x + w / 2., self.origin.1 + y),
            12.,
            w - 36.,
            self.sub,
            false,
        );
    }
    fn end_row(&mut self, w: f32, h: f32, tm: &Timers, alarm: bool) {
        let t = timers::now();
        let draft = self.panel.clock;
        let end = draft.due(tm, alarm, t);
        let active = alarm && tm.alarm.is_some();
        if self.panel.error.is_empty() {
            self.clock_rule(h - 70., w);
        }
        let title = if alarm {
            tr("鳴る時刻")
        } else {
            tr("終了予定")
        };
        self.text(23., h - 48., 12., title, true, 155.);
        self.clock_value(
            23.,
            h - 26.,
            &end.map(|v| timers::scheduled(t, v)).unwrap_or_default(),
            175.,
        );
        if alarm {
            if active {
                self.button(w - 211., h - 52., 76., tr("解除"), Alt, false)
            }
            if let Some(elapsed) = tm.alarm_elapsed(t) {
                let msg = if let Some(at) = tm.alarm {
                    let state = if tm.snoozing {
                        tr("スヌーズ中")
                    } else {
                        tr("設定中")
                    };
                    format!(
                        "{} {}  ·  {}",
                        state,
                        timers::display(at),
                        trf!("セットから {elapsed}", elapsed = elapsed)
                    )
                } else {
                    trf!(
                        "前回の目覚まし  ·  セットから停止まで {elapsed}",
                        elapsed = elapsed
                    )
                };
                let width = w - 404.;
                fit(
                    self.pen,
                    &msg,
                    (self.origin.0 + 172. + width / 2., self.origin.1 + h - 35.),
                    13.,
                    width,
                    self.sub,
                    false,
                );
            } else if let Some(due) = end {
                let n = ((due - t) / 60.).ceil().max(1.) as u16;
                self.text(
                    185.,
                    h - 35.,
                    13.,
                    &trf!("あと {time}", time = span(n)),
                    true,
                    w - 350.,
                );
            }
        }
        self.button(
            w - 124.,
            h - 52.,
            101.,
            if active {
                tr("変更")
            } else if alarm {
                tr("セットする")
            } else {
                tr("開始")
            },
            Apply,
            true,
        );
    }
}

pub(super) fn alarm(f: &mut Form, w: f32, h: f32, tm: &Timers) {
    f.clock_header(w, true);
    f.panel.clock.dial = None;
    let compact = w < 740.;
    let kind = f.panel.clock.choices.kind(true);
    let x = if compact { 0. } else { (w * 0.54).round() };
    let width = w - x;
    let y = if compact { h - 210. } else { 123. };
    if compact && f.panel.clock.audio {
        f.sound_controls(0., 80., w, tm);
        f.text(
            23.,
            314.,
            12.,
            tr("全体音量とは独立しています。再生できない場合は内蔵音を鳴らします。"),
            true,
            w - 46.,
        );
    } else {
        f.dial_area(
            0.,
            71.,
            if compact { w } else { x },
            if compact { y - 97. } else { h - 155. },
            compact,
        );
    }
    if !compact {
        f.pen
            .rect(f.origin.0 + x, f.origin.1 + 79., 1., h - 166., f.line);
        f.text(
            x + 23.,
            86.,
            13.,
            if kind == TIME {
                tr("鳴る時刻")
            } else {
                tr("今からの時間")
            },
            true,
            width - 46.,
        );
    }
    f.clock_number(
        kind,
        x + 19.,
        y,
        width - 166.,
        if compact { 49. } else { 58. },
    );
    f.button(
        w - 136.,
        y - 17.,
        53.,
        &format!("−1{}", tr("分")),
        Pick(21),
        false,
    );
    f.button(
        w - 76.,
        y - 17.,
        53.,
        &format!("+1{}", tr("分")),
        Pick(22),
        false,
    );
    if compact {
        let text = if f.panel.clock.audio {
            tr("時計に戻る")
        } else {
            tr("アラーム音")
        };
        f.button(23., h - 176., 150., text, Pick(23), false);
        let seconds = if f.panel.clock.fade {
            f.panel.fields[0].as_str()
        } else {
            "0"
        };
        f.text(
            188.,
            h - 159.,
            13.,
            &format!(
                "{}%   ·   {}  {}{}",
                f.panel.fields[1],
                tr("フェードイン"),
                seconds,
                tr("秒")
            ),
            true,
            w - 220.,
        );
        #[cfg(windows)]
        f.awake_switch(0., h - 137., w);
        f.sound_note(0., h - 91., w, tm);
    } else {
        fit(
            f.pen,
            tr("数字をクリックで編集、針をダブルクリックでセット"),
            (f.origin.0 + x + width / 2., f.origin.1 + 174.),
            12.,
            width - 36.,
            f.sub,
            false,
        );
        let sy = (h - 353.).min(250.);
        f.pen.rect(
            f.origin.0 + x + 23.,
            f.origin.1 + sy - 19.,
            width - 46.,
            1.,
            f.line,
        );
        f.sound_controls(x, sy, width, tm);
        #[cfg(windows)]
        f.awake_switch(x, sy + 187., width);
        f.sound_note(x, sy + 237., width, tm);
    }
    f.end_row(w, h, tm, true);
}

pub(super) fn sleep(f: &mut Form, w: f32, h: f32, tm: &Timers, prefs: &store::Preferences) {
    f.clock_header(w, false);
    let now = timers::now();
    let progress = if tm.sleep.is_some() {
        1. - tm.remaining_fraction(now)
    } else {
        0.
    };
    let (x, y) = f.origin;
    scenery::lake(f.pen, [x, y + 61., w, 185.], progress);
    let center = x + w / 2.;
    let caption = if tm.sleep.is_some() {
        tr("残り時間")
    } else {
        tr("再生を止めるまで")
    };
    f.pen
        .center(caption, center, y + 102., 14., 0xe1dff4, false);
    if let Some(end) = tm.sleep {
        let left = (end - now).max(0.);
        let gain = timers::sleep_gain(left, prefs.sleep_fade);
        f.pen.center(
            &view::time(left.ceil()),
            center,
            y + 148.,
            50.,
            0xf8f2ff,
            false,
        );
        f.text(
            23.,
            275.,
            14.,
            if gain < 1. {
                tr("フェードアウト中")
            } else {
                tr("残り時間")
            },
            false,
            210.,
        );
        f.text(
            w - 205.,
            275.,
            13.,
            &format!("{}  {}", tr("終了予定"), timers::scheduled(now, end)),
            true,
            184.,
        );
        f.pen.round(x + 23., y + 298., w - 46., 6., 3., f.line);
        f.pen
            .round(x + 23., y + 298., (w - 46.) * progress, 6., 3., f.accent);
        f.clock_icon(Icon::Speaker, 34., 333., 18., f.sub);
        f.text(
            55.,
            333.,
            13.,
            &trf!("元の音量の {pct}%", pct = (gain * 100.).round() as u32),
            false,
            255.,
        );
        for i in 0..34 {
            let ht = 6. + ((i * 17 + i * i) % 15) as f32;
            f.pen.round(
                x + w - 192. + i as f32 * 5.,
                y + 333. - ht / 2.,
                3.,
                ht,
                1.,
                if (i as f32) < gain * 34. {
                    f.accent
                } else {
                    f.line
                },
            );
        }
        f.text(
            23.,
            363.,
            13.,
            if gain < 1. {
                tr("延長すると元の音量に戻ります。")
            } else {
                tr("指定した時間が経つと、すべてのペインを一時停止します。")
            },
            true,
            w - 46.,
        );
        f.clock_rule(h - 70., w);
        f.button(23., h - 52., 149., tr("タイマーを解除"), Alt, false);
        f.button(w - 155., h - 52., 132., tr("10分延長"), Pick(7), true);
        return;
    }
    let orig = (f.key, f.line, f.fg, f.accent);
    (f.key, f.line, f.fg, f.accent) = (0x2c3051, 0x646282, 0xf4f3ff, 0xc3afff);
    f.button(114., 130., 64., &format!("−5{}", tr("分")), Pick(21), false);
    f.button(
        w - 178.,
        130.,
        64.,
        &format!("+5{}", tr("分")),
        Pick(22),
        false,
    );
    f.clock_number(0, 187., 147., w - 374., 68.);
    (f.key, f.line, f.fg, f.accent) = orig;
    f.choices_row(0, 23., 264., w - 46.);
    f.clock_rule(323., w);
    f.fade_control(w, 356., false);
    let text = if f.panel.clock.fade {
        trf!(
            "最後の {seconds} 秒で音量を下げ、全ペインを一時停止します。",
            seconds = &f.panel.fields[0]
        )
    } else {
        tr("指定した時間が経つと、すべてのペインを一時停止します。").into()
    };
    f.text(23., 404., 13., &text, true, w - 46.);
    f.end_row(w, h, tm, false);
}
