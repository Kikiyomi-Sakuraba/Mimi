//! Software rendering straight into the window buffer (BGRX, opaque).
use ab_glyph::{point, Font, FontRef, ScaleFont};
use memmap2::Mmap;
use std::{collections::HashMap, fs::File, path::PathBuf};
use tiny_skia::{Color, LineCap, Paint, PathBuilder, PixmapMut, Rect, Stroke, Transform};

pub type Ink = u32;
pub fn blend(a: Ink, b: Ink, t: f32) -> Ink {
    let channel = |q: u32| {
        let v = ((a >> q) & 255) as f32;
        (v + (((b >> q) & 255) as f32 - v) * t).round() as u32
    };
    channel(16) << 16 | channel(8) << 8 | channel(0)
}
fn color(a: Ink) -> Color {
    Color::from_rgba8(a as u8, (a >> 8) as u8, (a >> 16) as u8, 255)
}
pub fn system_fonts() -> Vec<Mmap> {
    #[cfg(target_os = "windows")]
    let (folder, names) = (
        PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into()))
            .join("Fonts"),
        vec![
            "segoeui.ttf",
            "seguisb.ttf",
            "YuGothM.ttc",
            "meiryo.ttc",
            "msgothic.ttc",
            "msyh.ttc",
            "msjh.ttc",
            "malgun.ttf",
        ],
    );
    #[cfg(not(target_os = "windows"))]
    let (folder, names) = (
        PathBuf::from("/usr/share/fonts"),
        vec![
            "truetype/open-sans/OpenSans-Regular.ttf",
            "truetype/open-sans/OpenSans-Bold.ttf",
            "opentype/noto/NotoSansCJK-Regular.ttc",
            "truetype/dejavu/DejaVuSans.ttf",
        ],
    );
    names
        .into_iter()
        .filter_map(|name| {
            let file = File::open(folder.join(name)).ok()?;
            // Read-only mapping of installed OS fonts. No media paths are ever mapped.
            unsafe { Mmap::map(&file).ok() }
        })
        .collect()
}
struct Bitmap {
    w: usize,
    left: i32,
    top: i32,
    advance: f32,
    mask: Vec<u8>,
}
// Japanese, Simplified Chinese, Traditional Chinese, Korean.
// Only UI glyphs are embedded. Normal system fonts cover user content.
const UI_FONTS: [&[u8]; 4] = [
    include_bytes!("fonts/JP.otf"),
    include_bytes!("fonts/SC.otf"),
    include_bytes!("fonts/TC.otf"),
    include_bytes!("fonts/KR.otf"),
];

#[cfg_attr(test, derive(Default))]
pub struct Fonts<'f> {
    faces: Vec<FontRef<'f>>,
    ui: Vec<FontRef<'static>>,
    language: u8,
    cache: HashMap<(char, u16, bool), Bitmap>,
}
impl<'f> Fonts<'f> {
    pub fn new(data: &'f [Mmap]) -> Self {
        let faces: Vec<_> = data
            .iter()
            .filter_map(|d| FontRef::try_from_slice(d).ok())
            .collect();
        assert!(!faces.is_empty(), "No supported system fonts");
        Self {
            faces,
            ui: UI_FONTS
                .iter()
                .map(|bytes| FontRef::try_from_slice(bytes).expect("UI font"))
                .collect(),
            language: crate::i18n::current(),
            cache: HashMap::new(),
        }
    }
    pub fn language_changed(&mut self) {
        self.language = crate::i18n::current();
        self.cache.clear();
    }
    fn glyph(&mut self, c: char, size: u16, bold: bool) -> &Bitmap {
        if self.cache.len() > 3000 {
            self.cache.clear()
        }
        let faces = &self.faces;
        // A shared Han code point may have different regional glyph shapes.
        let regional = match self.language {
            3..=5 if c >= '　' => self.ui.get(self.language as usize - 2),
            _ => None,
        };
        self.cache.entry((c, size, bold)).or_insert_with(|| {
            let system = faces
                .iter()
                .skip(usize::from(bold && c.is_ascii() && faces.len() > 1));
            let font = regional
                .into_iter()
                .chain(system)
                .chain(&self.ui)
                .find(|f| f.glyph_id(c).0 != 0)
                .unwrap_or(&faces[0]);
            let scale = size as f32 * font.height_unscaled() / font.units_per_em().unwrap_or(1000.);
            let f = font.as_scaled(scale);
            let id = f.glyph_id(c);
            let mut b = Bitmap {
                w: 0,
                left: 0,
                top: 0,
                advance: f.h_advance(id),
                mask: vec![],
            };
            if let Some(g) = font.outline_glyph(id.with_scale_and_position(scale, point(0., 0.))) {
                let r = g.px_bounds();
                b.w = r.width() as usize;
                b.left = r.min.x as i32;
                b.top = r.min.y as i32;
                b.mask = vec![0; b.w * r.height() as usize];
                g.draw(|x, y, v| b.mask[y as usize * b.w + x as usize] = (255. * v) as u8);
                // System CJK fallbacks often only supply a regular face. Thicken
                // its strokes in the cached mask, keeping its full-width advance.
                if bold && !c.is_ascii() && b.w != 0 {
                    let weight = (size as u32 * 10).min(255);
                    for row in b.mask.chunks_exact_mut(b.w) {
                        for i in (1..row.len()).rev() {
                            let a = row[i] as u32;
                            row[i] = (a + (255 - a) * row[i - 1] as u32 * weight / 65025) as u8;
                        }
                    }
                }
            }
            b
        })
    }
}
pub struct Pen<'a, 'f> {
    pub pix: PixmapMut<'a>,
    pub fonts: &'a mut Fonts<'f>,
    pub s: f32,
}
impl Pen<'_, '_> {
    pub fn clear(&mut self, c: Ink) {
        self.pix.fill(color(c))
    }
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Ink) {
        if w <= 0. || h <= 0. {
            return;
        }
        let s = self.s;
        if let Some(r) = Rect::from_xywh(
            (x * s).round(),
            (y * s).round(),
            (w * s).round().max(1.),
            (h * s).round().max(1.),
        ) {
            let mut p = Paint::default();
            p.set_color(color(c));
            p.anti_alias = false;
            self.pix.fill_rect(r, &p, Transform::identity(), None);
        }
    }
    fn fill(&mut self, b: PathBuilder, c: Ink) {
        let mut p = Paint::default();
        p.set_color(color(c));
        if let Some(path) = b.finish() {
            self.pix.fill_path(
                &path,
                &p,
                tiny_skia::FillRule::Winding,
                Transform::from_scale(self.s, self.s),
                None,
            )
        }
    }
    pub fn round(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Ink) {
        if w <= 0. || h <= 0. {
            return;
        }
        self.fill(Self::rounded_path(x, y, w, h, r), c);
    }
    pub fn pattern(&mut self, [x, y, w, h, r]: [f32; 5], shader: tiny_skia::Shader<'_>) {
        self.paint_pattern(Self::rounded_path(x, y, w, h, r), shader);
    }
    fn paint_pattern(&mut self, path: PathBuilder, shader: tiny_skia::Shader<'_>) {
        if let Some(path) = path.finish() {
            let paint = Paint {
                shader,
                ..Paint::default()
            };
            self.pix.fill_path(
                &path,
                &paint,
                tiny_skia::FillRule::Winding,
                Transform::from_scale(self.s, self.s),
                None,
            );
        }
    }
    /// Clip the pane to a non-repeating photo without allocating a mask the
    /// size of the window. Cropping a rounded rectangle and rounding the crop
    /// would also round its newly cut edges.
    pub fn clipped_pattern(
        &mut self,
        frame: [f32; 5],
        [cx, cy, cw, ch]: [f32; 4],
        shader: tiny_skia::Shader<'_>,
    ) {
        let [x, y, w, h, r] = frame;
        let (left, top) = (cx.max(x), cy.max(y));
        let (right, bottom) = ((cx + cw).min(x + w), (cy + ch).min(y + h));
        if left >= right || top >= bottom {
            return;
        }
        if left == x && top == y && right == x + w && bottom == y + h {
            return self.pattern(frame, shader);
        }
        if r <= 0. {
            return self.pattern([left, top, right - left, bottom - top, 0.], shader);
        }
        // Only intersecting rounded panels reach this path. Eight straight
        // segments per corner keep the maximum error under 0.07 DIP at r=13.
        let r = r.min(w * 0.5).min(h * 0.5);
        let mut poly = Vec::with_capacity(36);
        for (i, (a, b)) in [
            (x + w - r, y + h - r),
            (x + r, y + h - r),
            (x + r, y + r),
            (x + w - r, y + r),
        ]
        .into_iter()
        .enumerate()
        {
            for j in 0..=8 {
                let angle = (i * 8 + j) as f32 * std::f32::consts::PI / 16.;
                let (s, c) = angle.sin_cos();
                poly.push([a + r * c, b + r * s]);
            }
        }
        let mut out = Vec::with_capacity(40);
        for (axis, edge, keep_greater) in [
            (0, left, true),
            (0, right, false),
            (1, top, true),
            (1, bottom, false),
        ] {
            let inside = |p: [f32; 2]| {
                if keep_greater {
                    p[axis] >= edge
                } else {
                    p[axis] <= edge
                }
            };
            let Some(mut prev) = poly.last().copied() else {
                return;
            };
            for &point in &poly {
                if inside(prev) != inside(point) {
                    let t = (edge - prev[axis]) / (point[axis] - prev[axis]);
                    out.push([
                        prev[0] + (point[0] - prev[0]) * t,
                        prev[1] + (point[1] - prev[1]) * t,
                    ]);
                }
                if inside(point) {
                    out.push(point);
                }
                prev = point;
            }
            std::mem::swap(&mut poly, &mut out);
            out.clear();
        }
        let Some((&[x, y], rest)) = poly.split_first() else {
            return;
        };
        let mut path = PathBuilder::new();
        path.move_to(x, y);
        for &[x, y] in rest {
            path.line_to(x, y);
        }
        path.close();
        self.paint_pattern(path, shader);
    }
    fn rounded_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> PathBuilder {
        let r = r.min(w * 0.5).min(h * 0.5);
        let mut b = PathBuilder::new();
        let k = 0.5522848 * r;
        let (u, v) = (x + w, y + h);
        b.move_to(x + r, y);
        b.line_to(u - r, y);
        b.cubic_to(u - r + k, y, u, y + r - k, u, y + r);
        b.line_to(u, v - r);
        b.cubic_to(u, v - r + k, u - r + k, v, u - r, v);
        b.line_to(x + r, v);
        b.cubic_to(x + r - k, v, x, v - r + k, x, v - r);
        b.line_to(x, y + r);
        b.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
        b.close();
        b
    }
    pub fn dot(&mut self, x: f32, y: f32, r: f32, c: Ink) {
        let mut b = PathBuilder::new();
        b.push_circle(x, y, r);
        self.fill(b, c)
    }
    pub fn poly(&mut self, points: &[(f32, f32)], c: Ink) {
        let mut b = PathBuilder::new();
        b.move_to(points[0].0, points[0].1);
        for &(x, y) in &points[1..] {
            b.line_to(x, y)
        }
        b.close();
        self.fill(b, c)
    }
    pub fn line(&mut self, xy: &[(f32, f32)], width: f32, c: Ink) {
        let mut b = PathBuilder::new();
        b.move_to(xy[0].0, xy[0].1);
        for &(x, y) in &xy[1..] {
            b.line_to(x, y)
        }
        self.stroke(b, width, c);
    }
    pub fn stroke(&mut self, b: PathBuilder, width: f32, c: Ink) {
        if let Some(path) = b.finish() {
            let mut p = Paint::default();
            p.set_color(color(c));
            let st = Stroke {
                width,
                line_cap: LineCap::Round,
                line_join: tiny_skia::LineJoin::Round,
                ..Default::default()
            };
            self.pix
                .stroke_path(&path, &p, &st, Transform::from_scale(self.s, self.s), None)
        }
    }
    pub fn width(&mut self, t: &str, sz: f32, bold: bool) -> f32 {
        let size = (sz * self.s).round() as u16;
        t.chars()
            .map(|c| self.fonts.glyph(c, size, bold).advance)
            .sum::<f32>()
            / self.s
    }
    pub fn center(&mut self, t: &str, x: f32, y: f32, sz: f32, c: Ink, bold: bool) {
        let w = self.width(t, sz, bold);
        self.text(t, x - 0.5 * w, y, sz, c, bold, w + 2.)
    }
    #[allow(clippy::too_many_arguments)]
    pub fn text(&mut self, t: &str, x: f32, y: f32, sz: f32, c: Ink, bold: bool, max: f32) {
        if max <= 0. {
            return;
        }
        let s = self.s;
        let mut at = x * s;
        let size = (sz * s).round() as u16;
        let y = (y * s + 0.36 * size as f32).round() as i32;
        let dots = self.fonts.glyph('…', size, bold).advance;
        let end = if self.width(t, sz, bold) > max {
            (x + max) * s - dots
        } else {
            f32::INFINITY
        };
        let (pw, ph) = (self.pix.width() as usize, self.pix.height() as usize);
        let data = self.pix.data_mut();
        for ch in t.chars() {
            let mut b = self.fonts.glyph(ch, size, bold);
            let last = at + b.advance > end;
            if last {
                b = self.fonts.glyph('…', size, bold)
            }
            if b.w != 0 {
                let left = at.round() as i32 + b.left;
                for (j, row) in b.mask.chunks_exact(b.w).enumerate() {
                    let py = (y + b.top + j as i32) as usize;
                    if py >= ph {
                        continue;
                    }
                    for (i, &alpha) in row.iter().enumerate() {
                        let px = (left + i as i32) as usize;
                        if alpha == 0 || px >= pw {
                            continue;
                        }
                        let start = (py * pw + px) * 4;
                        let a = alpha as u32;
                        for (k, v) in data[start..start + 3].iter_mut().enumerate() {
                            *v = ((*v as u32 * (255 - a) + ((c >> (8 * k)) & 255) * a + 127) / 255)
                                as u8
                        }
                    }
                }
            }
            at += b.advance;
            if last {
                break;
            }
        }
    }
}

#[test]
fn ui_subsets_cover_non_latin_labels_without_os_language_packs() {
    let strings: std::collections::BTreeMap<String, [String; 4]> =
        serde_json::from_str(include_str!("locales.json")).unwrap();
    for (index, bytes) in UI_FONTS.iter().enumerate() {
        let face = FontRef::try_from_slice(bytes).unwrap();
        let mut chars = std::collections::BTreeSet::new();
        for (key, row) in &strings {
            let text = if index == 0 { key } else { &row[index] };
            chars.extend(text.chars().filter(|&c| c >= '　'));
        }
        for ch in chars {
            let glyph = face.glyph_id(ch);
            assert_ne!(glyph.0, 0, "UI font {index} lacks {ch}");
            if !ch.is_whitespace() {
                assert!(
                    face.outline_glyph(glyph.with_scale(16.)).is_some(),
                    "UI font {index} cannot draw {ch}"
                );
            }
        }
    }
}
