//! Bounded, asynchronous folder artwork. Demo graphics from Mimi 1.0.0 src/demo.js.
use crate::paint::Pen;
use image::imageops::FilterType;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        mpsc::{self, Receiver, SyncSender},
        OnceLock,
    },
};

pub const NAMES: [&str; 8] = [
    "夜の雨音",
    "遠くの波音",
    "焚き火のそばで",
    "木々のざわめき",
    "深海のゆらぎ",
    "静かな小川",
    "夜更けの風",
    "まどろみの音",
];
pub fn directory() -> &'static Path {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let exe = std::env::current_exe().unwrap_or_default();
        let dir = exe.with_file_name("demo");
        #[cfg(debug_assertions)]
        if !dir.is_dir() {
            return PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("demo");
        }
        dir
    })
}
pub fn demo_index(path: &Path) -> Option<usize> {
    if path.parent()? != directory() {
        return None;
    }
    let name = path.file_stem()?.to_str()?;
    NAMES.iter().position(|&v| v == name)
}
pub fn demo(i: usize) -> PathBuf {
    directory().join(format!("{}.wav", NAMES[i % 8]))
}
const COVERS: [&[u8]; 8] = [
    include_bytes!("art/0.png"),
    include_bytes!("art/1.png"),
    include_bytes!("art/2.png"),
    include_bytes!("art/3.png"),
    include_bytes!("art/4.png"),
    include_bytes!("art/5.png"),
    include_bytes!("art/6.png"),
    include_bytes!("art/7.png"),
];
fn load(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(64 << 20);
    reader.limits(limits);
    let pic = reader.decode().ok()?;
    if pic.width() == 0 || pic.height() == 0 {
        return None;
    }
    let mut bytes = pic
        .resize_to_fill(120, 120, FilterType::Triangle)
        .to_rgba8()
        .into_raw();
    for px in bytes.chunks_exact_mut(4) {
        px.swap(0, 2)
    }
    Some(bytes)
}
fn read_folder(dir: &Path) -> Option<Vec<u8>> {
    use std::io::Read;
    for name in [
        "cover.jpg",
        "cover.png",
        "cover.jpeg",
        "cover.webp",
        "cover.bmp",
    ] {
        let file = dir.join(name);
        if file
            .metadata()
            .is_ok_and(|m| m.is_file() && m.len() <= 16 << 20)
        {
            let mut data = Vec::new();
            if let Ok(f) = std::fs::File::open(file) {
                if f.take((16 << 20) + 1).read_to_end(&mut data).is_ok() && data.len() <= 16 << 20 {
                    if let Some(bitmap) = load(&data) {
                        return Some(bitmap);
                    }
                }
            }
        }
    }
    None
}
type ResultImage = (PathBuf, Option<Vec<u8>>);
pub struct Cache {
    map: HashMap<PathBuf, Option<Vec<u8>>>,
    sender: SyncSender<PathBuf>,
    receiver: Receiver<ResultImage>,
    pub enabled: bool,
}
impl Cache {
    pub fn new() -> Self {
        let (sender, q) = mpsc::sync_channel::<PathBuf>(24);
        let (tx, receiver) = mpsc::sync_channel(8);
        std::thread::spawn(move || {
            for path in q {
                let data = read_folder(&path);
                if tx.send((path, data)).is_err() {
                    break;
                }
            }
        });
        Self {
            map: HashMap::new(),
            sender,
            receiver,
            enabled: true,
        }
    }
    pub fn tick(&mut self) -> bool {
        let mut changed = false;
        while let Ok((path, image)) = self.receiver.try_recv() {
            if let Some(slot) = self.map.get_mut(&path) {
                *slot = image;
            }
            changed = true;
        }
        changed
    }
    pub fn draw(&mut self, pen: &mut Pen<'_, '_>, path: &Path, x: f32, y: f32, size: f32) -> bool {
        let demo = demo_index(path);
        if demo.is_none() && !self.enabled {
            return false;
        }
        let key = if demo.is_some() {
            path
        } else {
            path.parent().unwrap_or(path)
        };
        if !self.map.contains_key(key) {
            if self.map.len() >= 96 {
                self.map.clear();
            }
            if let Some(id) = demo {
                self.map.insert(key.to_owned(), load(COVERS[id]));
            } else if self.sender.try_send(key.to_owned()).is_ok() {
                self.map.insert(key.to_owned(), None);
            }
        }
        let Some(Some(data)) = self.map.get(key) else {
            return false;
        };
        let s = (size * pen.s).round() as usize;
        let (a, b) = ((x * pen.s).round() as usize, (y * pen.s).round() as usize);
        let (w, h) = (pen.pix.width() as usize, pen.pix.height() as usize);
        let output = pen.pix.data_mut();
        let r = (s / 9).max(2);
        for v in 0..s.min(h.saturating_sub(b)) {
            for u in 0..s.min(w.saturating_sub(a)) {
                let dx = r.saturating_sub(u.min(s - 1 - u));
                let dy = r.saturating_sub(v.min(s - 1 - v));
                if dx * dx + dy * dy > r * r {
                    continue;
                }
                let from = ((v * 120 / s) * 120 + u * 120 / s) * 4;
                let to = ((v + b) * w + u + a) * 4;
                let alpha = data[from + 3] as u32;
                for k in 0..3 {
                    output[to + k] = ((alpha * data[from + k] as u32
                        + (255 - alpha) * output[to + k] as u32)
                        / 255) as u8;
                }
            }
        }
        true
    }
}
