//! Queue toolbar and scroll edges. A partially visible row is a scroll cue,
//! not another set of edit/remove buttons over the fixed footer.
use super::*;
use crate::i18n::t as tr;

fn tool_centers(right: f32) -> [f32; 3] {
    let clear = right - 17.;
    let save = clear - 36.;
    [save - 36., save, clear]
}

/// Sample a narrow band of the actual pane *before* drawing the rows. This
/// preserves translucent wallpapers and avoids coloring the background itself.
struct Fade {
    x: usize,
    y: usize,
    stride: usize,
    edge: f32,
    span: f32,
    backdrop: Vec<u8>,
}
impl Fade {
    fn capture(pen: &Pen<'_, '_>, x: f32, right: f32, edge: f32, span: f32, overhang: f32) -> Self {
        let s = pen.s;
        let w = pen.pix.width() as usize;
        let h = pen.pix.height() as usize;
        let x = ((x * s).floor() as usize).min(w);
        let right = ((right * s).ceil() as usize).clamp(x, w);
        let top = ((edge + span.min(0.)) * s).floor() as usize;
        let y = top.min(h);
        let end = (((edge + span.max(0.) + overhang) * s).ceil() as usize).clamp(y, h);
        let stride = (right - x) * 4;
        let mut backdrop = Vec::with_capacity((end - y) * stride);
        for row in y..end {
            let start = (row * w + x) * 4;
            backdrop.extend_from_slice(&pen.pix.as_ref().data()[start..start + stride]);
        }
        Self {
            x,
            y,
            stride,
            edge: edge * s,
            span: span * s,
            backdrop,
        }
    }

    fn apply(self, pen: &mut Pen<'_, '_>) {
        if self.stride == 0 {
            return;
        }
        let w = pen.pix.width() as usize;
        let data = pen.pix.data_mut();
        for (dy, bg) in self.backdrop.chunks_exact(self.stride).enumerate() {
            let y = self.y + dy;
            let start = (y * w + self.x) * 4;
            let pixels = &mut data[start..start + self.stride];
            let t = ((y as f32 + 0.5 - self.edge) / self.span).clamp(0., 1.);
            let weight = (t * t * (3. - 2. * t) * 256.).round() as u32;
            if weight == 0 {
                pixels.copy_from_slice(bg);
            } else if weight < 256 {
                for (value, &base) in pixels.iter_mut().zip(bg) {
                    *value = ((u32::from(*value) * weight + u32::from(base) * (256 - weight) + 128)
                        >> 8) as u8;
                }
            }
        }
    }
}

impl View<'_, '_, '_> {
    fn queue_heading(&mut self, i: usize, p: &Pane, x: f32, right: f32, mid: f32) {
        let c = self.theme();
        let a = self.colors[i];
        let title = tr("再生キュー");
        let [open, save, clear] = tool_centers(right);
        self.glyph(Playlist(i), Icon::Folder, open, mid, 19., a);
        self.glyph(Save(i), Icon::Save, save, mid, 19., a);
        self.glyph(Clear(i), Icon::Trash, clear, mid, 19., a);

        Icon::List.draw(self.pen, x + 10., mid, 19., c.text);
        let title_x = x + 25.;
        let title_w = self.pen.width(title, 14., true).ceil();
        self.pen
            .text(title, title_x, mid, 14., c.text, true, title_w);
        let count = p.queue.len().to_string();
        let tx = title_x + title_w + 6.;
        let tw = self.pen.width(&count, 12., false).ceil() + 12.;
        self.pen.round(tx, mid - 10.5, tw, 21., 5., c.count);
        self.pen
            .center(&count, tx + tw / 2., mid, 12., c.soft, false);
        let name_x = tx + tw + 12.;
        let room = open - 23. - name_x;
        if let Some(list) = p.collection.as_ref().filter(|_| room >= 60.) {
            self.pen
                .text(&list.name, name_x, mid, 12., c.dim, false, room);
        }
    }

    pub(super) fn queue(&mut self, i: usize, p: &Pane, left: f32, w: f32, l: &Layout) {
        let c = self.theme();
        let a = self.colors[i];
        let y = l.queue;
        let h = l.bottom - y - 1.;
        if !self.wall.active() {
            self.pen
                .round(left + 1., y, w - 2., h, PANE_RADIUS - 1., c.queue);
            self.pen
                .rect(left + 1., y, w - 2., h - PANE_RADIUS, c.queue);
        }
        self.pen.rect(left + 1., y, w - 2., 1., c.line);
        let pad = (w * 0.03).round() + 1.;
        let x = left + pad;
        let right = left + w - pad;
        self.queue_heading(i, p, x, right, (y + l.list) / 2. + 0.5);

        let buttons = l.add_buttons(i, x, right);
        let edge = buttons[0].y;
        let span = edge - l.list;
        let total = p.queue.len();
        let max = total.saturating_sub(l.rows);
        let offset = p.scroll.min(max);
        // Only the preview is cropped. Changing the queue length cannot
        // move a row, its cover or the corresponding mouse targets.
        let start_next = l.row_top(l.rows);
        let top_fade = (offset > 0).then(|| Fade::capture(self.pen, x, right, l.list, 13., 0.));
        let bottom_fade = (offset < max).then(|| {
            let depth = (edge - start_next + 4.).max(14.);
            Fade::capture(
                self.pen,
                x,
                right,
                edge,
                -depth,
                (start_next + ROW - edge + 1.).max(0.),
            )
        });
        for k in offset..(offset + l.rows).min(total) {
            self.row(i, p, k, [x, l.row_top(k - offset), right - x]);
        }
        if let Some(fade) = bottom_fade {
            let count = self.hits.len();
            self.row(i, p, offset + l.rows, [x, start_next, right - x]);
            self.hits.truncate(count);
            fade.apply(self.pen);
        }
        if let Some(fade) = top_fade {
            fade.apply(self.pen);
        }
        if max > 0 {
            let thumb = thumb_height(span, max, l.rows);
            let top = l.list + (span - thumb) * offset as f32 / max as f32;
            let hot = self.hit(
                Scroll(i, max, offset, l.rows),
                right,
                l.list,
                pad.min(14.),
                span,
            );
            let width = if hot { 7. } else { 4. };
            self.pen.round(
                right + 5. - width / 2.,
                top,
                width,
                thumb,
                3.5,
                if hot { a } else { c.rail },
            );
        } else if total == 0 {
            let hot = self.hit(Add(i), x, l.list, right - x, span);
            let msg = tr("ここにファイル・フォルダー・URL をドロップ");
            let ink = if hot || self.drop_pane == Some(i) {
                a
            } else {
                c.dim
            };
            self.pen
                .center(msg, left + w / 2., l.list + span / 2., 13., ink, false);
        }
        self.add_control(i, buttons);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn queue_tools_share_spacing_and_leave_room_for_the_count() {
        for (width, panes) in [(1090., 3), (790., 2), (680., 1), (1680., 1)] {
            let w = pane_width(width, panes);
            let inner = w - 2. * ((w * 0.03).round() + 1.);
            let [open, save, clear] = tool_centers(inner);
            // The title glyph and a wide heading with a multi-digit count.
            assert!(25. + 135. < open - 16.5);
            assert_eq!(save - open, clear - save);
            assert!(open + 33. < save && save + 33. < clear);
            assert!(clear + 16.5 <= inner);
        }
    }
    #[test]
    fn queue_grid_is_independent_of_window_height_width_and_eq() {
        for (width, panes) in [(680., 1), (790., 2), (1090., 3), (1130., 3), (1680., 1)] {
            for h in [
                600., 682.5, 699., 700., 790., 844., 845., 1080., 2160., 4320.,
            ] {
                for open in [false, true] {
                    let l = Layout::new(pane_width(width, panes), h, open);
                    assert!(l.rows >= if open { 1 } else { 4 });
                    for slot in 0..l.rows {
                        assert!((l.row_top(slot + 1) - l.row_top(slot) - 42.).abs() < 0.001);
                    }
                    let edge = l.add_buttons(0, 0., width)[0].y;
                    let rest = edge - l.row_top(l.rows);
                    assert!((7.99..ROW + 8.).contains(&rest));
                    if h >= 1200. {
                        assert_eq!(l.wave_h, 185.);
                    }
                }
            }
        }
    }
    #[test]
    fn starting_to_scroll_preserves_targets_and_only_full_rows_are_clickable() {
        let data = crate::paint::system_fonts();
        if data.is_empty() {
            return;
        }
        let mut pix = tiny_skia::Pixmap::new(335, 840).unwrap();
        let mut pen = crate::paint::Pen {
            pix: pix.as_mut(),
            fonts: &mut crate::paint::Fonts::new(&data),
            s: 1.,
        };
        let mut v = View {
            pen: &mut pen,
            hits: vec![],
            hover: None,
            pointer: (0., 0.),
            drop_pane: None,

            art: &mut Cache::new(),
            light: true,
            colors: crate::store::LIGHT,
            accent: crate::store::LIGHT[0],
            update_available: false,
            mini_volume: None,
            sleep_label: "",
            alarm_label: "",
            wall: &mut Default::default(),
            web_art: &mut Default::default(),
            eq_presets: &[],
            wallpaper: &Default::default(),
        };
        v.art.enabled = false;
        for (h, eq) in [(600., false), (654.2857, true), (790., false), (840., true)] {
            let layout = Layout::new(335., h, eq);
            let mut pane = Pane::default();
            let mut targets = |p: &Pane| {
                v.hits.clear();
                v.queue(0, p, 0., 335., &layout);
                v.hits
                    .iter()
                    .filter(|hit| matches!(hit.action, Choose(..) | Remove(..) | Edit(..)))
                    .map(|hit| (hit.action, hit.x, hit.y, hit.w, hit.h))
                    .collect::<Vec<_>>()
            };
            let track = Track::from(art::demo(0));
            pane.queue = vec![track.clone(); layout.rows];
            let full = targets(&pane);
            assert_eq!(full.len(), layout.rows * 3);
            pane.queue.push(track);
            assert_eq!(full, targets(&pane));
            pane.scroll = usize::MAX;
            let bottom = targets(&pane);
            assert_eq!(bottom.len(), full.len());
            assert_eq!(bottom[bottom.len() - 3].0, Choose(0, layout.rows));
            assert_eq!(bottom.last().unwrap().0, Remove(0, layout.rows));
        }
    }

    #[test]
    fn fade_reveals_original_wallpaper_and_clips_at_footer() {
        for scale in [1., 1.25, 1.5, 1.75, 2.] {
            let mut fonts = crate::paint::Fonts::default();
            let mut pix = tiny_skia::Pixmap::new(90, 120).unwrap();
            let mut pen = Pen {
                pix: pix.as_mut(),
                fonts: &mut fonts,
                s: scale,
            };
            pen.clear(0xfafbfe);
            pen.rect(10., 0., 10., 60., 0x171820);
            let frame = pen.pix.as_ref().data().to_vec();
            let fade = Fade::capture(&pen, 0., 30., 31., -20., 12.);
            pen.rect(0., 1., 30., 41., 0x8958ec);
            fade.apply(&mut pen);
            let sample = |buf: &[u8], x: f32, y: f32| {
                let pos = ((y * scale) as usize * 90 + (x * scale) as usize) * 4;
                [buf[pos], buf[pos + 1], buf[pos + 2]]
            };
            for x in [5., 15., 25.] {
                let after = |y| sample(pen.pix.as_ref().data(), x, y);
                let bg = sample(&frame, x, 35.);
                assert_eq!(after(35.), bg);
                assert_eq!(after(7.), [0xec, 0x58, 0x89]);
                assert_ne!(after(21.), bg);
                assert_ne!(after(21.), after(7.));
                assert!(after(29.)[1].abs_diff(bg[1]) < after(21.)[1].abs_diff(bg[1]));
            }
        }
    }
}
