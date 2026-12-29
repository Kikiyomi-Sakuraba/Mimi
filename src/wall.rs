//! Optional wallpaper with one bounded image load in flight. The normal
//! player uses the original for the gutters and a frosted copy in the panes.
//! Both textures are independent of display resolution. Neither is needed
//! when wallpaper is disabled.
use crate::i18n::t as tr;
use crate::paint::{blend, Ink, Pen};
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, RgbaImage};
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::BufReader,
    path::{Path, PathBuf},
    sync::{
        mpsc::{self, Receiver, TryRecvError},
        Arc,
    },
};
use tiny_skia::{FilterQuality, Pattern, PixmapRef, SpreadMode, Transform};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    pub path: Option<PathBuf>,
    pub opacity: u8,
    pub transparency: u8,
    pub blur: u8,
    pub mini: bool,
    /// Cover, contain, or tile.
    pub fit: u8,
    /// Center, top, bottom, left, or right.
    pub anchor: u8,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            path: None,
            opacity: 50,
            transparency: 50,
            blur: 4,
            mini: false,
            fit: 0,
            anchor: 0,
        }
    }
}

const OPEN_ERROR: &str = "背景画像を開けません。ファイルの場所とアクセス権を確認してください。";
const SIZE_ERROR: &str = "背景画像が大きすぎます。小さい画像を選んでください。";
const FORMAT_ERROR: &str =
    "背景画像を読み込めません。PNG・JPEG・WebP・BMP のいずれかを選んでください。";

struct Source {
    pixels: RgbaImage,
    // A bounded thumbnail must not change the repeat period of a large tile.
    natural: (u32, u32),
}

fn load(path: &Path) -> Result<Source, &'static str> {
    let file = File::open(path).map_err(|_| tr(OPEN_ERROR))?;
    let info = file.metadata().map_err(|_| tr(OPEN_ERROR))?;
    if !info.is_file() {
        return Err(tr(OPEN_ERROR));
    }
    if info.len() > 32 << 20 {
        return Err(tr(SIZE_ERROR));
    }
    decode(BufReader::new(file))
}

fn decode(input: impl std::io::BufRead + std::io::Seek) -> Result<Source, &'static str> {
    let mut reader = ImageReader::new(input)
        .with_guessed_format()
        .map_err(|_| tr(OPEN_ERROR))?;
    if !matches!(
        reader.format(),
        Some(ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::WebP | ImageFormat::Bmp)
    ) {
        return Err(tr(FORMAT_ERROR));
    }
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(64 << 20);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(|e| match e {
        image::ImageError::Limits(_) => tr(SIZE_ERROR),
        _ => tr(FORMAT_ERROR),
    })?;
    if decoder.total_bytes() > 64 << 20 {
        return Err(tr(SIZE_ERROR));
    }
    let orientation = decoder.orientation().ok();
    let mut image = DynamicImage::from_decoder(decoder).map_err(|_| tr(FORMAT_ERROR))?;
    let mut natural = (image.width(), image.height());
    if natural.0 == 0 || natural.1 == 0 {
        return Err(tr(FORMAT_ERROR));
    }
    if image.width() > 1280 || image.height() > 960 {
        image = image.thumbnail(1280, 960);
    }
    if let Some(orientation) = orientation {
        use image::metadata::Orientation::*;
        if matches!(
            orientation,
            Rotate90 | Rotate90FlipH | Rotate270 | Rotate270FlipH
        ) {
            natural = (natural.1, natural.0);
        }
        image.apply_orientation(orientation);
    }
    let mut image = image.into_rgba8();
    premultiply(&mut image);
    Ok(Source {
        pixels: image,
        natural,
    })
}

fn premultiply(image: &mut RgbaImage) {
    // The window is BGRA. Interpolating premultiplied values avoids halos at
    // the edges of partially transparent PNGs, including during blur.
    for px in image.chunks_exact_mut(4) {
        px.swap(0, 2);
        let alpha = px[3] as u16;
        for channel in &mut px[..3] {
            *channel = ((*channel as u16 * alpha + 127) / 255) as u8;
        }
    }
}

#[derive(PartialEq, Eq, Clone)]
struct Key {
    path: PathBuf,
    blur: u8,
    mini: bool,
    fit: u8,
    // Recalculate the blur at resize milestones, not on every mouse motion.
    width: u32,
    height: u32,
}
impl Key {
    fn sigma(&self, natural: (u32, u32), img: &RgbaImage) -> f32 {
        let [_, _, w, h] = placement(self.width as f32, self.height as f32, natural, self.fit, 0);
        let scale = (w / img.width() as f32).max(h / img.height() as f32);
        let radius = self.blur as f32 * if self.mini { 0.25 } else { 1. };
        radius / scale
    }
}
struct Picture {
    original: Arc<Source>,
    blurred: Option<RgbaImage>,
}
impl Picture {
    fn prepare(original: Arc<Source>, key: &Key) -> Self {
        let pixels = &original.pixels;
        let sigma = key.sigma(original.natural, pixels);
        let blurred = if sigma < 0.5 {
            None
        } else {
            // A half-resolution panel texture is sufficient for larger radii.
            // The two retained textures together occupy at most 5.86 MiB.
            let small = if pixels.width() > 640 || pixels.height() > 480 {
                Some(image::imageops::thumbnail(
                    pixels,
                    (pixels.width() / 2).max(1),
                    (pixels.height() / 2).max(1),
                ))
            } else {
                None
            };
            let img = small.as_ref().unwrap_or(pixels);
            Some(image::imageops::fast_blur(
                img,
                key.sigma(original.natural, img).max(0.6),
            ))
        };
        Self { original, blurred }
    }
}
type LoadResult = Result<Picture, &'static str>;

#[derive(Default)]
pub struct Wall {
    key: Option<Key>,
    picture: Option<Picture>,
    pending: Option<Receiver<LoadResult>>,
    error: Option<&'static str>,
    opacity: f32,
    transparency: f32,
    fit: u8,
    anchor: u8,
}

impl Wall {
    pub fn error(&self) -> Option<&str> {
        self.error
    }

    pub fn tick(&mut self) -> bool {
        let Some(rx) = self.pending.as_ref() else {
            return false;
        };
        let result = match rx.try_recv() {
            Ok(res) => res,
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => Err(tr(FORMAT_ERROR)),
        };
        self.pending = None;
        // The user may have cleared or replaced the image during a load.
        if self.key.is_some() {
            match result {
                Ok(img) => {
                    self.picture = Some(img);
                    self.error = None;
                }
                Err(msg) => {
                    self.picture = None;
                    self.error = Some(msg);
                }
            }
        }
        true
    }

    pub fn active(&self) -> bool {
        self.picture.is_some()
    }

    pub fn prepare(&mut self, options: &Options, w: f32, h: f32, mini: bool) {
        self.opacity = options.opacity.min(100) as f32 / 100.;
        self.transparency = options.transparency.min(100) as f32 / 100.;
        self.fit = options.fit;
        self.anchor = options.anchor;
        let Some(path) = options
            .path
            .as_ref()
            .filter(|_| self.opacity > 0. && (!mini || options.mini))
        else {
            self.picture = None;
            self.key = None;
            self.error = None;
            return;
        };
        let blur = options.blur.min(32);
        let bucket = |x: f32| {
            if blur == 0 || self.fit == 2 {
                1
            } else {
                (x as u32 + 32).max(64) / 64 * 64
            }
        };
        let (width, height) = (bucket(w), bucket(h));
        if let Some(current) = &self.key {
            if current.path == *path {
                // While resizing or dragging the blur slider we can continue
                // displaying the same photo. A completion triggers another
                // render, using the latest dimensions/blur.
                if self.pending.is_some()
                    || self.error.is_some()
                    || (
                        current.blur,
                        current.mini,
                        current.width,
                        current.height,
                        current.fit,
                    ) == (blur, mini, width, height, self.fit)
                {
                    return;
                }
            } else {
                self.picture = None;
                self.error = None;
            }
        }
        if self.pending.is_some() {
            // At most one worker: tick discards the obsolete file's result
            // and requests a redraw, which starts the latest request.
            self.key = None;
            return;
        }
        let key = Key {
            path: path.clone(),
            blur,
            mini,
            fit: self.fit,
            width,
            height,
        };
        self.key = Some(key.clone());
        let source = self.picture.as_ref().map(|p| p.original.clone());
        let (tx, rx) = mpsc::sync_channel(1);
        let worker = std::thread::Builder::new()
            .name("wallpaper".to_string())
            .spawn(move || {
                let original = match source {
                    Some(image) => Ok(image),
                    None => load(&key.path).map(Arc::new),
                };
                let _ = tx.send(original.map(|img| Picture::prepare(img, &key)));
            });
        if worker.is_ok() {
            self.pending = Some(rx);
        } else {
            self.error = Some(tr(OPEN_ERROR));
        }
    }

    pub fn background(&self, pen: &mut Pen, bg: Ink, panel: Ink, mini: bool) {
        let w = pen.pix.width() as f32 / pen.s;
        let h = pen.pix.height() as f32 / pen.s;
        let frame = [0., 0., w, h, 0.];
        if mini && self.active() {
            self.panel(pen, frame, bg, panel, self.transparency);
        } else {
            pen.clear(bg);
            if let Some(pic) = self.picture.as_ref() {
                self.photo(pen, frame, &pic.original.pixels, pic.original.natural, 1.);
            }
        }
    }
    pub fn pane(&self, pen: &mut Pen, frame: [f32; 5], bg: Ink, card: Ink) {
        self.panel(pen, frame, bg, card, self.transparency);
    }
    pub fn header(&self, pen: &mut Pen, w: f32, bg: Ink, header: Ink) {
        self.panel(pen, [0., 0., w, 65., 0.], bg, header, 0.12);
    }
    fn panel(&self, pen: &mut Pen, frame: [f32; 5], bg: Ink, tone: Ink, transparency: f32) {
        let [x, y, w, h, r] = frame;
        let Some(pic) = &self.picture else {
            if r == 0. {
                pen.rect(x, y, w, h, tone);
            } else {
                pen.round(x, y, w, h, r, tone);
            }
            return;
        };
        pen.round(x, y, w, h, r, blend(tone, bg, transparency));
        if transparency > 0. {
            let texture = pic.blurred.as_ref().unwrap_or(&pic.original.pixels);
            self.photo(pen, frame, texture, pic.original.natural, transparency);
        }
    }
    fn photo(
        &self,
        pen: &mut Pen,
        frame: [f32; 5],
        source: &RgbaImage,
        natural: (u32, u32),
        strength: f32,
    ) {
        let Some(image) = PixmapRef::from_bytes(source, source.width(), source.height()) else {
            return;
        };
        let w = pen.pix.width() as f32 / pen.s;
        let h = pen.pix.height() as f32 / pen.s;
        // The image and every blurred panel share one window-space origin,
        // including when the two textures have different pixel dimensions.
        let bounds = placement(w, h, natural, self.fit, self.anchor);
        let [x, y, iw, ih] = bounds;
        let transform = Transform::from_row(
            iw / image.width() as f32,
            0.,
            0.,
            ih / image.height() as f32,
            x,
            y,
        );
        let shader = Pattern::new(
            image,
            if self.fit == 2 {
                SpreadMode::Repeat
            } else {
                SpreadMode::Pad
            },
            FilterQuality::Bilinear,
            self.opacity * strength,
            transform,
        );
        if self.fit == 1 {
            pen.clipped_pattern(frame, bounds, shader);
        } else {
            pen.pattern(frame, shader);
        }
    }
}

fn placement(w: f32, h: f32, natural: (u32, u32), fit: u8, anchor: u8) -> [f32; 4] {
    let (iw, ih) = (natural.0 as f32, natural.1 as f32);
    let scale = match fit {
        1 => (w / iw).min(h / ih),
        2 => 1.,
        _ => (w / iw).max(h / ih),
    };
    let (ax, ay) = match anchor {
        1 => (0.5, 0.),
        2 => (0.5, 1.),
        3 => (0., 0.5),
        4 => (1., 0.5),
        _ => (0.5, 0.5),
    };
    let (tw, th) = (iw * scale, ih * scale);
    [(w - tw) * ax, (h - th) * ay, tw, th]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_settings_preserve_original_defaults() {
        let prefs: Options = serde_json::from_str("{}").unwrap();
        assert_eq!(
            (prefs.opacity, prefs.transparency, prefs.blur, prefs.mini),
            (50, 50, 4, false)
        );
        let mut wall = Wall::default();
        wall.prepare(&prefs, 1360., 874., false);
        assert!(!wall.active() && wall.pending.is_none());
        let prefs = Options {
            path: Some("hidden.jpg".into()),
            ..prefs
        };
        wall.prepare(&prefs, 460., 60., true);
        assert!(!wall.active() && wall.pending.is_none());
    }

    #[test]
    fn center_cover_preserves_ratio_and_crops_symmetrically() {
        assert_eq!(
            placement(400., 200., (400, 400), 0, 0),
            [0., -100., 400., 400.]
        );
        assert_eq!(
            placement(200., 400., (400, 200), 0, 0),
            [-300., 0., 800., 400.]
        );
    }

    #[test]
    fn anchors_select_cropped_or_visible_edges() {
        let tall = (48, 96);
        assert_eq!(placement(64., 64., tall, 0, 1), [0., 0., 64., 128.]);
        assert_eq!(placement(64., 64., tall, 0, 2), [0., -64., 64., 128.]);
        assert_eq!(placement(64., 64., tall, 1, 3), [0., 0., 32., 64.]);
        assert_eq!(placement(64., 64., tall, 1, 4), [32., 0., 32., 64.]);
    }

    #[test]
    fn contain_clips_the_photo_without_squaring_the_pane_at_high_dpi() {
        let solid = |color| RgbaImage::from_pixel(8, 8, image::Rgba(color));
        let wall = Wall {
            picture: Some(Picture {
                original: Arc::new(Source {
                    pixels: solid([0, 255, 0, 255]),
                    natural: (8, 8),
                }),
                blurred: Some(solid([255, 0, 0, 255])),
            }),
            fit: 1,
            anchor: 3,
            opacity: 1.,
            transparency: 1.,
            ..Wall::default()
        };
        let mut frame = tiny_skia::Pixmap::new(128, 80).unwrap();
        let mut fonts = crate::paint::Fonts::default();
        let mut pen = Pen {
            pix: frame.as_mut(),
            fonts: &mut fonts,
            s: 2.,
        };
        wall.background(&mut pen, 0, 0, false);
        wall.pane(&mut pen, [0., 0., 64., 40., 12.], 0, 0);
        let pixel = |x, y| frame.pixel(x, y).unwrap();
        assert_eq!(pixel(1, 1).green(), 255);
        assert_eq!(pixel(12, 40).red(), 255);
        // The artificial cut at x=80 is straight, even near the top.
        assert_eq!(pixel(78, 1).red(), 255);
        assert_eq!((pixel(81, 40).red(), pixel(81, 40).green()), (0, 0));
    }

    #[test]
    fn tiles_have_the_same_phase_on_multiple_panels_and_scaled_textures() {
        let stripes = |width| {
            RgbaImage::from_fn(width, 4, |x, _| {
                image::Rgba(if x < width / 2 {
                    [255, 0, 0, 255]
                } else {
                    [0, 0, 255, 255]
                })
            })
        };
        let wall = Wall {
            picture: Some(Picture {
                original: Arc::new(Source {
                    pixels: stripes(8),
                    natural: (16, 8),
                }),
                blurred: Some(stripes(4)),
            }),
            fit: 2,
            opacity: 1.,
            transparency: 1.,
            ..Wall::default()
        };
        let mut frame = tiny_skia::Pixmap::new(96, 48).unwrap();
        let mut fonts = crate::paint::Fonts::default();
        let mut pen = Pen {
            pix: frame.as_mut(),
            fonts: &mut fonts,
            s: 1.5,
        };
        wall.background(&mut pen, 0, 0, false);
        wall.pane(&mut pen, [2., 16., 24., 16., 2.], 0, 0);
        wall.pane(&mut pen, [27., 16., 35., 16., 2.], 0, 0);
        for y in [10, 36] {
            for x in [18, 42, 66] {
                assert_eq!(frame.pixel(x, y).unwrap().red(), 255);
                assert_eq!(frame.pixel(x + 12, y).unwrap().blue(), 255);
            }
        }
    }

    #[test]
    fn webp_and_bitmap_are_decoded_from_contents() {
        let img = DynamicImage::new_rgb8(7, 5);
        for format in [ImageFormat::WebP, ImageFormat::Bmp] {
            let mut file = std::io::Cursor::new(Vec::new());
            img.write_to(&mut file, format).unwrap();
            file.set_position(0);
            let image = decode(file).unwrap();
            assert_eq!(image.natural, (7, 5));
        }
    }

    #[test]
    fn png_channels_and_alpha_match_window_buffer() {
        let mut tex = RgbaImage::from_raw(2, 1, vec![255, 128, 0, 128, 0, 255, 255, 0]).unwrap();
        premultiply(&mut tex);
        assert_eq!(tex.as_raw(), &[0, 64, 128, 128, 0, 0, 0, 0]);
    }

    #[test]
    fn wallpaper_and_translucent_panels_use_the_same_center_crop_at_high_dpi() {
        // The original is a red/blue split in window byte order. At half
        // opacity the background and half-transparent panel should display
        // the same split with different intensities.
        let image = RgbaImage::from_fn(64, 32, |x, _| {
            if x < 32 {
                image::Rgba([0, 0, 255, 255])
            } else {
                image::Rgba([255, 0, 0, 255])
            }
        });
        let wall = Wall {
            picture: Some(Picture {
                original: Arc::new(Source {
                    natural: image.dimensions(),
                    pixels: image,
                }),
                blurred: None,
            }),
            opacity: 0.5,
            transparency: 0.5,
            ..Wall::default()
        };
        let mut frame = tiny_skia::Pixmap::new(64, 64).unwrap();
        let mut fonts = crate::paint::Fonts::default();
        let mut pen = Pen {
            pix: frame.as_mut(),
            fonts: &mut fonts,
            s: 2.,
        };
        wall.background(&mut pen, 0, 0, false);
        wall.pane(&mut pen, [0., 16., 32., 16., 0.], 0, 0);
        let pixel = |x, y| frame.pixel(x, y).unwrap();
        assert!(pixel(8, 8).blue().abs_diff(128) <= 1);
        assert!(pixel(56, 8).red().abs_diff(128) <= 1);
        assert!(pixel(8, 48).blue().abs_diff(64) <= 1);
        assert!(pixel(56, 48).red().abs_diff(64) <= 1);
        assert_eq!(pixel(8, 48).alpha(), 255);
    }

    #[test]
    fn original_is_reused_and_mini_blur_is_quarter_strength() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/art/1.png");
        let texture = Arc::new(load(&path).unwrap());
        let mut key = Key {
            path,
            width: texture.natural.0,
            height: texture.natural.1,
            mini: false,
            blur: 4,
            fit: 0,
        };
        let img = Picture::prepare(texture.clone(), &key);
        assert!(Arc::ptr_eq(&texture, &img.original));
        assert!(img.blurred.is_some());
        assert_eq!(key.sigma(texture.natural, &texture.pixels), 4.);
        key.mini = true;
        assert_eq!(key.sigma(texture.natural, &texture.pixels), 1.);
        key.blur = 0;
        assert!(Picture::prepare(texture, &key).blurred.is_none());
    }

    #[test]
    fn clear_during_loading_cannot_restore_old_wallpaper() {
        let (tx, rx) = mpsc::sync_channel(1);
        let mut wall = Wall {
            pending: Some(rx),
            key: Some(Key {
                path: "old.jpg".into(),
                width: 400,
                height: 300,
                blur: 0,
                mini: false,
                fit: 0,
            }),
            ..Wall::default()
        };
        wall.prepare(&Options::default(), 1130., 790., false);
        tx.send(Ok(Picture {
            original: Arc::new(Source {
                natural: (4, 4),
                pixels: RgbaImage::new(4, 4),
            }),
            blurred: None,
        }))
        .unwrap();
        assert!(wall.tick());
        assert!(!wall.active());
        assert!(wall.error().is_none());
    }
}
