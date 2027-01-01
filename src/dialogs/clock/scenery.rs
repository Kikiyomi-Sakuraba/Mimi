//! Layers exported from the timer mockups. Only the illustrated backgrounds are
//! bitmaps. All controls, text, hands and hit targets use logical coordinates.
use super::*;
use std::sync::OnceLock;
use tiny_skia::{FilterQuality, IntSize, Pattern, Pixmap, SpreadMode, Transform};

fn decode(data: &[u8]) -> Pixmap {
    let img = image::load_from_memory(data)
        .expect("embedded clock layer")
        .into_rgba8();
    let size = IntSize::from_wh(img.width(), img.height()).unwrap();
    let mut rgba = img.into_raw();
    for p in rgba.chunks_exact_mut(4) {
        p.swap(0, 2);
        let a = p[3] as u16;
        for v in &mut p[..3] {
            *v = (((*v as u16) * a + 127) / 255) as u8;
        }
    }
    Pixmap::from_vec(rgba, size).unwrap()
}
macro_rules! layer {
    ($name:literal) => {{
        static IMG: OnceLock<Pixmap> = OnceLock::new();
        IMG.get_or_init(|| decode(include_bytes!(concat!("../../art/clock/", $name, ".png"))))
    }};
}
fn stamp(p: &mut Pen, img: &Pixmap, dst: [f32; 4], clip: Option<[f32; 5]>) {
    let [x, y, w, h] = dst;
    let tr = Transform::from_row(
        w / img.width() as f32,
        0.,
        0.,
        h / img.height() as f32,
        x,
        y,
    );
    p.pattern(
        clip.unwrap_or([x, y, w, h, 0.]),
        Pattern::new(
            img.as_ref(),
            SpreadMode::Pad,
            FilterQuality::Bilinear,
            1.,
            tr,
        ),
    );
}
pub(super) fn face(p: &mut Pen, geom: Dial, opts: Choices) {
    let Dial { x, y, s } = geom;
    let frame = [x - 164. * s, y - 164. * s, 328. * s, 328. * s];
    let n = opts.value(opts.kind(true));
    p.dot(x, y, 168. * s, 0x171925);
    if !opts.relative {
        let img = match (opts.half, opts.midnight_top, n >= 720) {
            (true, _, true) => layer!("pm"),
            (true, _, false) => layer!("am"),
            (false, true, _) => layer!("reverse"),
            _ => layer!("day"),
        };
        stamp(p, img, frame, None);
        return;
    }
    let r = 162. * s;
    stamp(p, layer!("pool"), [x - r, y - r, 2. * r, 2. * r], None);
    let level = 101. - 193. * n as f32 / 720.;
    stamp(
        p,
        layer!("water"),
        [x - r, y + (level - 20.) * s, 2. * r, 303. * s],
        Some([x - r, y - r, 2. * r, 2. * r, r]),
    );
    let dx = -58. + (level.abs() - 58.).max(0.) * 0.64;
    let k = s * (1. - 0.36 * (level.abs() / 101.).powi(3));
    let by = y + (level + 3. - (dx + 58.) * 0.16) * s;
    stamp(
        p,
        layer!("boat"),
        [x + s * dx - 28. * k, by - 26. * k, 56. * k, 46. * k],
        None,
    );
    stamp(p, layer!("edge"), frame, None);
}
pub(super) fn lake(p: &mut Pen, frame: [f32; 4], progress: f32) {
    let [x, y, w, h] = frame;
    let sx = w / 600.;
    let sy = h / 190.;
    stamp(p, layer!("sky"), frame, None);
    let r = 76. * sy;
    stamp(
        p,
        layer!("moon"),
        [
            x + (100. + 29. * progress) * sx - r,
            y + (42. + 94. * progress) * sy - r,
            2. * r,
            2. * r,
        ],
        Some([x, y, w, h, 0.]),
    );
    stamp(p, layer!("forest"), frame, None);
    stamp(
        p,
        layer!("boat"),
        [
            x + (170. + 208. * progress) * sx,
            y + (140. - 9. * progress) * sy,
            56. * sx,
            46. * sy,
        ],
        None,
    );
    if progress > 0. {
        p.pattern(
            [x, y, w, h, 0.],
            tiny_skia::Shader::SolidColor(tiny_skia::Color::from_rgba8(
                37,
                16,
                11,
                (117. * progress) as u8,
            )),
        );
    }
}
