//! Companion sends a small thumbnail and transport state. The browser keeps
//! the actual media, so the position bar has no fabricated PCM waveform.
use super::{Action::*, Icon, Ink, View};
use crate::i18n::t as tr;
use crate::{
    companion::Connection,
    paint::Pen,
    player::{Pane, Player, Track},
};
use image::{ImageFormat, ImageReader, RgbaImage};
use std::{collections::VecDeque, io::Cursor};
use tiny_skia::{FilterQuality, Pattern, PixmapRef, SpreadMode, Transform};

/// The waiting state contains the pairing code. Keep it out of tooltips.
pub(crate) fn connection_label(connection: &Connection) -> String {
    match connection {
        Connection::Offline => tr("未接続").into(),
        Connection::Waiting { .. } => tr("ペアリング待ち").into(),
        Connection::Reconnecting => tr("再接続待ち").into(),
        Connection::Conflict => tr("接続情報が競合しています").into(),
        Connection::Ready { browser, temporary } => {
            let state = if *temporary {
                tr("接続済み（今回のみ）")
            } else {
                tr("接続済み")
            };
            format!("{browser}  ·  {state}")
        }
    }
}

pub(crate) fn connection_color(connection: &Connection, light: bool) -> (Ink, bool) {
    let (day, night) = match connection {
        Connection::Ready { .. } => (0x008165, 0x58d8af),
        Connection::Waiting { .. } | Connection::Reconnecting => (0xb86100, 0xffc36d),
        Connection::Conflict => (0xc22b42, 0xff8595),
        Connection::Offline => (0x697086, 0xb1b4c5),
    };
    (
        if light { day } else { night },
        matches!(connection, Connection::Offline),
    )
}

/// Space for the inline help after reserving a simultaneous confirmation.
/// Keep enough room for a short instruction on the smallest pane.
fn help_width(room: f32, label_width: f32) -> f32 {
    let full = label_width.ceil() + 37.;
    if full + 8. + 145. <= room {
        full
    } else {
        29.
    }
}

// The extension generates JPEGs with a maximum side of 144 px. Bound the
// decoder even when the sending browser supplies an invalid thumbnail.
fn thumbnail(data: &[u8]) -> Option<RgbaImage> {
    if data.len() > 48 * 1024 || !data.starts_with(&[0xff, 0xd8, 0xff]) {
        return None;
    }
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(144);
    limits.max_image_height = Some(144);
    limits.max_alloc = Some(1 << 20);
    let mut reader = ImageReader::with_format(Cursor::new(data), ImageFormat::Jpeg);
    reader.limits(limits);
    let mut rgba = reader.decode().ok()?.into_rgba8();
    for pixel in rgba.chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    Some(rgba)
}

struct Image {
    url: String,
    bytes: Vec<u8>,
    pixels: Option<RgbaImage>,
}

#[derive(Default)]
pub struct WebArt {
    cache: VecDeque<Image>,
}
impl WebArt {
    pub(super) fn update(&mut self, app: &Player) {
        if !app.video_art {
            self.cache.clear();
            return;
        }
        for (i, p) in app.panes[..app.count].iter().enumerate() {
            let Some(url) = p.track().and_then(Track::url) else {
                continue;
            };
            let bytes = &p.remote.image;
            if bytes.is_empty() || bytes.len() > 48 * 1024 {
                continue;
            }
            // Two panes may carry different encodings of the same video
            // thumbnail. Keep one, instead of decoding both on every redraw.
            if app.panes[..i].iter().any(|other| {
                !other.remote.image.is_empty()
                    && other.remote.image.len() <= 48 * 1024
                    && other.track().and_then(Track::url) == Some(url)
            }) {
                continue;
            }
            self.insert(url, bytes);
        }
    }

    fn insert(&mut self, url: &str, bytes: &[u8]) {
        if let Some(pos) = self.cache.iter().position(|image| image.url == url) {
            if self.cache[pos].bytes == bytes {
                return;
            }
            self.cache.remove(pos);
        }
        // Keep negative results too, so malformed data isn't decoded on
        // each frame. Total pixel plus JPEG storage stays below 1.1 MiB.
        if self.cache.len() >= 8 {
            self.cache.pop_front();
        }
        self.cache.push_back(Image {
            url: url.into(),
            bytes: bytes.to_vec(),
            pixels: thumbnail(bytes),
        });
    }

    pub(super) fn draw(&self, pen: &mut Pen, url: &str, x: f32, y: f32, size: f32) -> bool {
        let Some(image) = self
            .cache
            .iter()
            .find(|img| img.url == url)
            .and_then(|img| img.pixels.as_ref())
        else {
            return false;
        };
        let Some(texture) = PixmapRef::from_bytes(image, image.width(), image.height()) else {
            return false;
        };
        let scale = size / image.width().min(image.height()) as f32;
        let tx = x + (size - image.width() as f32 * scale) / 2.;
        let ty = y + (size - image.height() as f32 * scale) / 2.;
        let transform = Transform::from_row(scale, 0., 0., scale, tx, ty);
        let shader = Pattern::new(
            texture,
            SpreadMode::Pad,
            FilterQuality::Bilinear,
            1.,
            transform,
        );
        pen.pattern([x, y, size, size, size * 0.18], shader);
        true
    }
}

impl View<'_, '_, '_> {
    pub(super) fn browser_info(&self, t: &Track) -> String {
        let url = t.url().unwrap_or_default();
        let site = if url.starts_with("https://www.youtube.com/") {
            "YouTube"
        } else if url.starts_with("https://www.bilibili.com/") {
            "Bilibili"
        } else {
            tr("ニコニコ動画")
        };
        format!("{site}   /   {}", tr("ブラウザー"))
    }

    fn media_status(&self, connection: &Connection, mode: &str) -> &'static str {
        match connection {
            Connection::Offline => tr("未接続"),
            Connection::Waiting { .. } => tr("接続待ち"),
            Connection::Reconnecting => tr("自動再接続待ち"),
            Connection::Conflict => tr("接続設定を確認"),
            Connection::Ready { .. } => match mode {
                "loading" => tr("読み込み中"),
                "wait" => tr("ブラウザーで確認"),
                "blocked" => tr("自動再生をブロック"),
                "invalid" => tr("再生範囲を確認"),
                "playing" => tr("再生中"),
                "buffer" => tr("バッファリング"),
                "paused" => tr("一時停止"),
                "error" => tr("ブラウザーで確認"),
                "openFailed" => tr("動画を開けません"),
                "lost" | "closed" => tr("タブが閉じました"),
                "ended" => tr("終了"),
                _ => tr("再生で専用タブを開く"),
            },
        }
    }

    pub(super) fn browser_controls(
        &mut self,
        i: usize,
        p: &Pane,
        connection: &Connection,
        [left, y, width, h]: [f32; 4],
    ) {
        let c = self.theme();
        let accent = self.colors[i];
        self.pen.round(left, y, width, h, 9., c.wave);
        let compact = h < 95.;
        let inset = if width < 350. { 10. } else { 16. };
        let x = left + inset;
        let w = width - 2. * inset;
        let agent = if let Connection::Ready { browser, .. } = connection {
            *browser
        } else {
            tr("ブラウザー")
        };
        let active = p.remote.id.is_some();
        let mode = p.remote.mode.as_str();
        let mut status = self.media_status(connection, mode);
        let focus = if active {
            trf!("{agent} を表示", agent = agent)
        } else {
            tr("接続設定").to_string()
        };
        let fw = self.pen.width(&focus, 12., false) + 41.;
        let head = y + if compact { 16. } else { h * 0.22 };
        let blocked = mode == "blocked" && matches!(connection, Connection::Ready { .. });
        let status_size = if w < 350. { 13. } else { 14. };
        if blocked {
            self.pen.round(left, y + 6., 3., h - 12., 1.5, accent);
            let full = tr("自動再生がブロックされました");
            if self.pen.width(full, status_size, true) <= w - fw - 8. {
                status = full;
            }
        }
        let head_ink = if matches!(mode, "error" | "invalid" | "openFailed") {
            c.hot
        } else {
            c.text
        };
        self.pen
            .text(status, x, head, status_size, head_ink, true, w - fw - 8.);
        self.button(
            WebFocus(i),
            x + w - fw,
            head,
            fw,
            if compact { 24. } else { 30. },
            &focus,
            Some(Icon::Browser),
            accent,
            blocked,
        );

        let mid = y + h * 0.5;
        self.pen.rect(x, mid - 2., w, 4., c.rail);
        if p.duration() > 0. {
            let band = (h - 58.).clamp(12., 18.);
            let hot = self.hit(Seek(i), x, mid - band / 2., w, band);
            let progress = w * p.fraction();
            self.pen.rect(x, mid - 2., progress, 4., accent);
            self.pen
                .dot(x + progress, mid, if hot { 7. } else { 6. }, accent);
        }
        let mut room = w;
        let footer = y + h - if compact { 15. } else { h * 0.22 };
        if !p.remote.confirm.is_empty() {
            room -= 98.;
            self.button(
                WebConfirm(i),
                x + w - 90.,
                footer,
                90.,
                if compact { 23. } else { 28. },
                tr("本編を確認"),
                None,
                accent,
                true,
            );
        }
        if blocked {
            let help = tr("許可の方法");
            let width = help_width(room, self.pen.width(help, 12., false));
            self.button(
                Autoplay(i),
                x + room - width,
                footer,
                width,
                if compact { 23. } else { 28. },
                if width <= 29. { "" } else { help },
                Some(Icon::Help),
                accent,
                false,
            );
            room -= width + 8.;
        }
        // Only display the status text. A confirmation nonce or pairing code
        // must never be rendered in the media pane.
        let size = if w < 350. { 11. } else { 12. };
        let note = if blocked {
            let long = trf!("{agent} で再生ボタンを押してください。", agent = agent);
            if self.pen.width(&long, size, false) <= room {
                long
            } else {
                tr("動画の再生ボタンを押す").into()
            }
        } else if !p.remote.notice.is_empty() {
            p.remote.notice.replace(['\n', '\r'], " ")
        } else if mode == "openFailed" {
            tr("拡張機能の権限とバージョンを確認してください。").into()
        } else if !matches!(connection, Connection::Ready { .. }) {
            tr("Mimi Companion でブラウザーと接続してください。").into()
        } else {
            trf!("音声出力は {agent}　•　EQ と波形解析はオフ", agent = agent)
        };
        let note_ink = if blocked { c.soft } else { c.dim };
        if h >= 100. && self.pen.width(&note, size, false) > room {
            let mut used = 0.;
            let mut split = note.len();
            let mut space = None;
            for (pos, ch) in note.char_indices() {
                if ch.is_whitespace() && used > room * 0.6 {
                    space = Some(pos);
                }
                used += self.pen.width(ch.encode_utf8(&mut [0; 4]), size, false);
                if used > room {
                    split = space.unwrap_or(pos);
                    break;
                }
            }
            self.pen
                .text(&note[..split], x, footer - 8., size, note_ink, false, room);
            self.pen.text(
                note[split..].trim_start(),
                x,
                footer + 8.,
                size,
                note_ink,
                false,
                room,
            );
        } else {
            self.pen.text(&note, x, footer, size, note_ink, false, room);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn indicator_states_are_distinct_and_never_reveal_pairing_code() {
        let pending = Connection::Waiting {
            code: "123456".into(),
        };
        let ready = Connection::Ready {
            browser: "Firefox",
            temporary: true,
        };
        {
            assert!(!connection_label(&pending).contains("123456"));
            assert!(connection_label(&ready).contains("Firefox"));
        }
        for light in [false, true] {
            let marks = [
                &Connection::Offline,
                &pending,
                &Connection::Conflict,
                &ready,
            ]
            .map(|c| connection_color(c, light));
            assert!(marks[0].1);
            assert!(!marks[3].1);
            assert_eq!(marks[1], connection_color(&Connection::Reconnecting, light));
            assert_eq!(
                marks
                    .map(|(color, _)| color)
                    .into_iter()
                    .collect::<std::collections::HashSet<_>>()
                    .len(),
                4
            );
        }
    }

    #[test]
    fn autoplay_help_retains_instruction_space_with_confirmation() {
        for width in [289., 304., 375., 536.] {
            for confirm in [true, false] {
                let room = width - if confirm { 98. } else { 0. };
                for label in [60., 82., 90.] {
                    let help = help_width(room, label);
                    assert!(help >= 29.);
                    assert!(room - help - 8. >= 145.);
                    if !confirm {
                        assert!(help > label);
                    }
                }
            }
        }
    }

    #[test]
    fn remote_cache_is_bounded_and_rejects_bad_images() {
        let mut art = WebArt::default();
        for i in 0..50 {
            art.insert(&format!("page{i}"), &[0xff, 0xd8, 0xff, 0]);
        }
        assert_eq!(art.cache.len(), 8);
        assert!(art.cache.iter().all(|p| p.pixels.is_none()));
        assert_eq!(art.cache.front().unwrap().url, "page42");
    }
    #[test]
    fn browser_jpeg_cannot_exceed_the_thumbnail_dimensions() {
        let jpeg = |w| {
            let pixels = image::RgbImage::new(w, 32);
            let mut data = vec![];
            image::codecs::jpeg::JpegEncoder::new(&mut data)
                .encode_image(&pixels)
                .unwrap();
            data
        };
        assert_eq!(thumbnail(&jpeg(144)).unwrap().dimensions(), (144, 32));
        assert!(thumbnail(&jpeg(145)).is_none());
    }
}
