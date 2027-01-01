use super::*;

#[derive(Clone, Copy)]
pub(super) struct Drag {
    start: Pt,
    initial: Choices,
    sleep_fade: Option<u16>,
    edited: bool,
    last: Option<f32>,
    raw: f32,
    id: usize,
    moved: bool,
}
fn quantize(raw: f32, step: f32, kind: usize) -> u16 {
    let n = (raw / step).round() * step;
    if kind == TIME {
        n.rem_euclid(1440.) as u16
    } else {
        n.clamp(1., 720.) as u16
    }
}
fn step(o: Choices, shift: bool) -> f32 {
    if o.fine ^ shift {
        1.
    } else {
        5.
    }
}
pub(super) fn parse(kind: usize, value: &str) -> Option<u16> {
    let text: String = value
        .trim()
        .chars()
        .map(|c| match c {
            '０'..='９' => char::from(b'0' + (c as u32 - '０' as u32) as u8),
            '：' => ':',
            _ => c,
        })
        .collect();
    if text.contains(':') {
        let n = Choices::parse(TIME, &text)?;
        return Choices::limits(kind).contains(&n).then_some(n);
    }
    if !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if kind == TIME || kind == 2 && text.len() >= 3 {
        let n = text.parse::<u16>().ok()?;
        let minutes = match text.len() {
            1 | 2 => n * 60,
            3 | 4 if n % 100 < 60 => n / 100 * 60 + n % 100,
            _ => return None,
        };
        return Choices::limits(kind).contains(&minutes).then_some(minutes);
    }
    Choices::parse(kind, &text)
}
impl Panel {
    pub(crate) fn clock_hit(&self, pt: Pt) -> Option<Cmd> {
        if self.page != Some(Alarm) || self.clock.popup.is_some() {
            return None;
        }
        let p = self.clock.dial?.pos(pt);
        if !(24.0..=170.).contains(&p.0.hypot(p.1)) {
            return None;
        }
        Some(Hand(dial::nearest(self.clock.choices, p).unwrap_or(5)))
    }
    fn editable_clock(&self) -> Option<usize> {
        if self.fields.is_empty() {
            return None;
        }
        match self.page {
            Some(Sleep) => Some(0),
            Some(Alarm) => Some(self.clock.choices.kind(true)),
            _ => None,
        }
    }
    pub(crate) fn clock_key(&mut self, key: KeyCode, shift: bool) -> Option<Cmd> {
        use KeyCode::*;
        self.editable_clock()?;
        if self.clock.typing {
            return match key {
                Enter | NumpadEnter | Tab => Some(Pick(34)),
                Escape => Some(Pick(35)),
                _ => None,
            };
        }
        if key == Escape && (self.clock.drag.is_some() || self.clock.popup.is_some()) {
            self.cancel_clock_drag();
            self.clock.popup = None;
            return Some(Pick(30));
        }
        if matches!(key, ArrowUp | ArrowDown) {
            return Some(Nudge(
                9,
                if key == ArrowUp { 1 } else { -1 } * if shift { 5 } else { 1 },
            ));
        }
        None
    }
    pub(super) fn change(&mut self, kind: usize, value: u16) {
        let o = &mut self.clock.choices;
        o.values[kind][o.indices[kind]] = value;
        self.clock.edited = true;
        self.error.clear();
        if kind == 0 {
            self.clamp_sleep_fade()
        }
    }
    pub(crate) fn cancel_clock_drag(&mut self) {
        if let Some(d) = self.clock.drag.take() {
            self.clock.choices = d.initial;
            self.clock.edited = d.edited;
            if let Some(fade) = d.sleep_fade {
                self.set(0, fade.to_string());
            }
        }
    }
    pub(crate) fn clock_move(&mut self, pt: Pt, shift: bool) {
        let Some(mut drag) = self.clock.drag else {
            return;
        };
        let Some(kind) = self.editable_clock() else {
            return;
        };
        let dx = pt.0 - drag.start.0;
        if !drag.moved && dx.hypot(pt.1 - drag.start.1) < 3. {
            return;
        }
        drag.moved = true;
        let o = self.clock.choices;
        let v = if kind == 0 {
            let step = if shift { 1. } else { 5. };
            (drag.raw + (dx / 7.).round() * step).clamp(1., 720.) as u16
        } else {
            let Some(dial) = self.clock.dial else { return };
            let (x, y) = dial.pos(pt);
            if x.hypot(y) < 20. {
                drag.last = None;
                self.clock.drag = Some(drag);
                return;
            }
            let a = x.atan2(-y);
            if let Some(last) = drag.last {
                drag.raw += dial::delta(a, last) * dial::period(o) / TAU;
                if kind != TIME {
                    drag.raw = drag.raw.clamp(1., 720.)
                }
            }
            drag.last = Some(a);
            quantize(drag.raw, step(o, shift), kind)
        };
        self.clock.drag = Some(drag);
        // A brief detour through shorter durations should not erase the fade.
        if let Some(fade) = drag.sleep_fade {
            self.set(0, fade.to_string());
        }
        self.change(kind, v);
    }
}
use std::f32::consts::TAU;
impl App<'_> {
    pub(super) fn save_clock_options(&mut self) {
        let Some(kind) = self.panel.editable_clock() else {
            return;
        };
        let o = self.panel.clock.choices;
        let saved = &mut self.store.data.prefs.clock;
        saved.values[kind] = o.values[kind];
        saved.indices[kind] = o.indices[kind];
        if kind != 0 {
            saved.midnight_top = o.midnight_top;
            saved.half = o.half;
            saved.fine = o.fine;
            saved.relative = o.relative;
        }
        self.schedule();
    }
    pub(crate) fn clock_press(&mut self, right: bool) -> bool {
        let Some(kind) = self.panel.editable_clock() else {
            return false;
        };
        let hit = self.panel.hit(self.pointer);
        if self.panel.clock.typing {
            if hit == Some(Field(self.panel.fields.len() - 1))
                || matches!(hit, Some(Pick(34) | Close))
            {
                return false;
            }
            if !self.finish_choice(kind, true) {
                return true;
            }
        }
        if self.panel.clock.popup.take().is_some() {
            if let Some(cmd @ Pick(9 | 30..=33)) = hit {
                self.panel_action(cmd)
            }
            return true;
        }
        let id = match hit {
            Some(Hand(i)) => i,
            Some(Pick(i @ 0..=4)) if right => i,
            Some(Pick(9)) if right => self.panel.clock.choices.indices[kind],
            _ => return false,
        };
        self.panel.clear_cursor();
        let initial = self.panel.clock.choices;
        let edited = self.panel.clock.edited;
        if id < 5 {
            self.panel.clock.choices.indices[kind] = id;
            if kind == 0 {
                self.panel.clamp_sleep_fade()
            }
        }
        if right {
            self.panel.clock.reset = false;
            self.panel.clock.popup = Some(self.pointer);
            self.panel.click = None;
            return true;
        }
        let last = self.panel.clock.dial.map(|d| {
            let (x, y) = d.pos(self.pointer);
            x.atan2(-y)
        });
        if id == 5 {
            let value = dial::from_angle(
                initial,
                last.unwrap_or_default(),
                step(initial, self.modifiers.shift_key()),
            );
            self.panel.change(kind, value);
        }
        self.panel.clock.drag = Some(Drag {
            start: self.pointer,
            sleep_fade: if kind == 0 {
                self.panel.fields[0].trim().parse().ok()
            } else {
                None
            },
            initial,
            edited,
            last,
            raw: self.panel.clock.choices.value(kind) as f32,
            id,
            moved: false,
        });
        true
    }
    pub(crate) fn clock_release(&mut self) {
        let Some(d) = self.panel.clock.drag.take() else {
            return;
        };
        if d.moved || d.id == 5 {
            self.panel.click = None;
            self.save_clock_options();
        } else if d.id == 6 {
            self.panel_action(Pick(9))
        } else {
            self.panel_action(Pick(d.id))
        }
    }
    pub(crate) fn clock_wheel(&mut self, up: bool) -> bool {
        let Some(kind) = self.panel.editable_clock() else {
            return false;
        };
        if self.panel.clock.typing
            || self.panel.clock.popup.is_some()
            || self.panel.clock.drag.is_some()
        {
            return true;
        }
        let i = match self.panel.hit(self.pointer) {
            Some(Pick(i @ 0..=4)) => Some(i),
            Some(Hand(_) | Pick(9)) => None,
            _ => return false,
        };
        if let Some(i) = i {
            self.panel.clock.choices.indices[kind] = i;
        }
        let d = if self.modifiers.shift_key() { 5 } else { 1 };
        self.adjust_clock(kind, if up { d } else { -d });
        true
    }
    fn adjust_clock(&mut self, kind: usize, by: i16) {
        let old = self.panel.clock.choices.value(kind);
        self.panel
            .change(kind, quantize(old as f32 + by as f32, 1., kind));
        self.save_clock_options()
    }
    pub(super) fn clock_command(&mut self, c: Cmd, kind: usize) {
        self.panel.click = None;
        let o = &mut self.panel.clock.choices;
        match c {
            Pick(14 | 15) => o.half = c == Pick(15),
            Pick(16 | 17) => o.midnight_top = c == Pick(17),
            Pick(18 | 19) => {
                let n = o.value(kind) % 720 + if c == Pick(19) { 720 } else { 0 };
                self.panel.change(kind, n);
            }
            Pick(20) => o.fine = !o.fine,
            Pick(21 | 22) => {
                let small = (kind == 0) == self.modifiers.shift_key();
                let by = if small { 1 } else { 5 };
                self.adjust_clock(kind, if c == Pick(22) { by } else { -by });
                return;
            }
            Pick(23) => {
                self.panel.clock.audio = !self.panel.clock.audio;
                return;
            }
            Pick(29) => {
                self.panel.clock.popup =
                    Some((self.panel.anchor.0 + 340., self.panel.anchor.1 + 45.));
                self.panel.clock.reset = true;
                return;
            }
            Pick(31) => {
                self.apply_clock(kind != 0, false);
                return;
            }
            Pick(32) => {
                self.adjust_clock(kind, 720);
                return;
            }
            Pick(33) => {
                let defaults = Choices::default();
                o.values[kind] = defaults.values[kind];
                o.indices[kind] = defaults.indices[kind];
                if kind != 0 {
                    o.half = false;
                    o.midnight_top = false;
                    o.fine = false
                }
                self.panel.clock.edited = true;
                if kind == 0 {
                    self.panel.clamp_sleep_fade()
                }
            }
            Nudge(9, d) => {
                self.adjust_clock(kind, d.into());
                return;
            }
            _ => return,
        }
        self.save_clock_options()
    }
}
pub(super) fn popup(f: &mut Form, w: f32, h: f32) {
    let Some(pt) = f.panel.clock.popup else {
        return;
    };
    let time = f.panel.editable_clock() == Some(TIME);
    let reset = f.panel.clock.reset;
    let menu_h = if time && !reset { 120. } else { 84. };
    let x = (pt.0 - f.origin.0).clamp(8., w - 230.);
    let y = (pt.1 - f.origin.1).clamp(5., h - menu_h - 5.);
    f.pen.round(
        f.origin.0 + x - 1.,
        f.origin.1 + y - 1.,
        224.,
        menu_h + 2.,
        10.,
        f.line,
    );
    f.pen
        .round(f.origin.0 + x, f.origin.1 + y, 222., menu_h, 10., f.bg);
    if reset {
        f.button(
            x + 8.,
            y + 6.,
            206.,
            tr("時間候補を初期値に戻す"),
            Pick(33),
            false,
        );
        f.button(x + 8., y + 43., 206., tr("キャンセル"), Pick(30), false);
    } else {
        f.button(
            x + 8.,
            y + 6.,
            206.,
            tr("数字で入力  ·  F2"),
            Pick(9),
            false,
        );
        f.button(
            x + 8.,
            y + 43.,
            206.,
            if f.panel.page == Some(Alarm) {
                tr("セットする")
            } else {
                tr("開始")
            },
            Pick(31),
            false,
        );
        if time {
            f.button(x + 8., y + 80., 206., tr("12時間ずらす"), Pick(32), false)
        }
    }
}
pub(super) fn edit_label(kind: usize, v: u16) -> String {
    if kind == 0 {
        v.to_string()
    } else {
        Choices::label(TIME, v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parse_shortcuts() {
        assert_eq!(parse(TIME, "７３５"), Some(455));
        assert_eq!(parse(TIME, "２４：００"), None);
        assert_eq!(parse(2, "130"), Some(90));
        assert_eq!(parse(2, "90"), Some(90));
        assert_eq!(parse(0, "1:30"), Some(90));
        assert_eq!(parse(0, "130"), Some(130));
        assert_eq!(parse(2, "1201"), None);
    }
    #[test]
    fn rollover_and_snap() {
        assert_eq!(quantize(1444., 5., TIME), 5);
        assert_eq!(quantize(-2., 1., TIME), 1438);
        assert_eq!(quantize(-2., 1., 2), 1);
        assert_eq!(quantize(725., 5., 2), 720);
    }
}
