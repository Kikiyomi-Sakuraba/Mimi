//! The application only opens the clipboard in response to Copy or Paste.
use crate::i18n::t as tr;
use crate::player::{
    pages::{
        browser::{Format, Input, Selection},
        MAX_INPUT,
    },
    Track,
};
use std::{
    ffi::OsString,
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
    sync::OnceLock,
};
use windows::core::w;
use windows::Win32::{
    Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND},
    System::{
        DataExchange::*,
        Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE},
        Ole::{CF_HDROP, CF_UNICODETEXT},
    },
    UI::Shell::{
        DragQueryFileW, ILCreateFromPathW, ILFree, SHOpenFolderAndSelectItems, CFSTR_INETURLW,
        HDROP,
    },
};
use winit::{
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::Window,
};
struct Open;
impl Open {
    fn new(w: &Window) -> Option<Self> {
        let RawWindowHandle::Win32(h) = w.window_handle().ok()?.as_raw() else {
            return None;
        };
        // SAFETY: the live, calling-thread winit window owns this HWND.
        unsafe { OpenClipboard(HWND(h.hwnd.get())).ok()? }
        Some(Self)
    }
}
impl Drop for Open {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseClipboard();
        }
    }
}
/// Shared priority for paste and OLE drag. Ties go to the first format.
pub(crate) fn formats() -> impl Iterator<Item = (u16, Format)> {
    static FORMATS: OnceLock<[(u16, Format); 8]> = OnceLock::new();
    // SAFETY: Windows copies the static NUL-terminated format names.
    FORMATS
        .get_or_init(|| unsafe {
            [
                (
                    RegisterClipboardFormatW(w!("text/uri-list")) as u16,
                    Format::UriList,
                ),
                (
                    RegisterClipboardFormatW(w!("text/x-moz-url-data")) as u16,
                    Format::MozillaData,
                ),
                (
                    RegisterClipboardFormatW(w!("text/x-moz-url")) as u16,
                    Format::MozillaUrl,
                ),
                (
                    RegisterClipboardFormatW(CFSTR_INETURLW) as u16,
                    Format::UnicodeUrl,
                ),
                (CF_UNICODETEXT.0, Format::UnicodeText),
                (
                    RegisterClipboardFormatW(w!("text/plain")) as u16,
                    Format::Plain,
                ),
                (
                    RegisterClipboardFormatW(w!("HTML Format")) as u16,
                    Format::Html,
                ),
                (
                    RegisterClipboardFormatW(w!("text/html")) as u16,
                    Format::Html,
                ),
            ]
        })
        .iter()
        .copied()
        .filter(|(id, _)| *id != 0)
}

/// The caller keeps the clipboard open or holds the OLE medium throughout.
pub(crate) fn text_block(block: HGLOBAL, format: Format) -> Option<String> {
    if block.is_invalid() {
        return None;
    }
    // SAFETY: sizes are bounded by both the allocation and our input limit.
    // Decode into an owned string before unlocking the borrowed storage.
    unsafe {
        let len = GlobalSize(block).min(MAX_INPUT + 2);
        if len == 0 {
            return None;
        }
        let ptr = GlobalLock(block).cast::<u8>();
        if ptr.is_null() {
            return None;
        }
        let result = format.decode(std::slice::from_raw_parts(ptr, len));
        let _ = GlobalUnlock(block);
        result
    }
}

pub(crate) fn paths(block: HGLOBAL) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if block.is_invalid() {
        return paths;
    }
    let mut remaining = MAX_INPUT;
    // SAFETY: callers pass only a borrowed CF_HDROP. DragQueryFileW copies
    // each name to an owned UTF-16 buffer before the medium is released.
    unsafe {
        let handle = HDROP(block.0 as isize);
        let count = DragQueryFileW(handle, u32::MAX, None);
        for i in 0..count.min(10_000) {
            let n = DragQueryFileW(handle, i, None) as usize;
            if !(1..=32767).contains(&n) {
                continue;
            }
            if n > remaining {
                break;
            }
            remaining -= n;
            let mut wide = vec![0; n + 1];
            if DragQueryFileW(handle, i, Some(&mut wide)) as usize == n {
                paths.push(OsString::from_wide(&wide[..n]).into());
            }
        }
    }
    paths
}

fn input(w: &Window) -> Option<(Selection, Vec<PathBuf>)> {
    let _clip = Open::new(w)?;
    let mut selection = Selection::default();
    let mut files = Vec::new();
    // SAFETY: GetClipboardData returns borrowed storage while Open is alive.
    unsafe {
        for (id, format) in formats() {
            if let Ok(h) = GetClipboardData(id.into()) {
                if let Some(text) = text_block(HGLOBAL(h.0 as *mut _), format) {
                    selection.offer(format, text);
                }
            }
        }
        if let Ok(h) = GetClipboardData(CF_HDROP.0.into()) {
            files = paths(HGLOBAL(h.0 as *mut _));
        }
    }
    Some((selection, files))
}

pub fn links(w: &Window) -> Result<Vec<Track>, &'static str> {
    let (selection, files) = input(w).ok_or(tr("クリップボードを開けませんでした。"))?;
    selection.tracks(files)
}

pub(crate) fn batch(w: &Window) -> Result<Input, &'static str> {
    let (selection, files) = input(w).ok_or(tr("クリップボードを開けませんでした。"))?;
    selection.input(files)
}

pub fn paste(w: &Window) -> Option<String> {
    let _clip = Open::new(w)?;
    // SAFETY: the clipboard owns the handle and remains open through the copy.
    // Check allocation length and cap the view before decoding untrusted data.
    unsafe {
        let block = HGLOBAL(GetClipboardData(CF_UNICODETEXT.0.into()).ok()?.0 as *mut _);
        let len = (GlobalSize(block) / 2).min(4096);
        let ptr = GlobalLock(block) as *const u16;
        if ptr.is_null() {
            return None;
        }
        let chars = std::slice::from_raw_parts(ptr, len);
        let end = chars.iter().position(|v| *v == 0).unwrap_or(len);
        let text = String::from_utf16_lossy(&chars[..end]);
        let _ = GlobalUnlock(block);
        Some(text)
    }
}
pub fn copy(w: &Window, text: &str) -> Option<()> {
    let _clip = Open::new(w)?;
    let units: Vec<u16> = text.encode_utf16().chain([0]).collect();
    // SAFETY: allocate the exact UTF-16 size and release it ourselves unless
    // ownership passes to Windows via a successful SetClipboardData.
    unsafe {
        let block = GlobalAlloc(GMEM_MOVEABLE, units.len() * 2).ok()?;
        let ptr = GlobalLock(block) as *mut u16;
        if !ptr.is_null() {
            ptr.copy_from_nonoverlapping(units.as_ptr(), units.len());
            let _ = GlobalUnlock(block);
            if EmptyClipboard().is_ok()
                && SetClipboardData(CF_UNICODETEXT.0.into(), HANDLE(block.0 as isize)).is_ok()
            {
                return Some(());
            }
        }
        let _ = GlobalFree(block);
        None
    }
}
pub fn reveal(path: &Path) -> bool {
    if !path.is_absolute() {
        return false;
    }
    let units: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: a live NUL-terminated path yields an owned identifier list.
    unsafe {
        let item = ILCreateFromPathW(windows::core::PCWSTR(units.as_ptr()));
        if item.is_null() {
            return false;
        }
        let ok = SHOpenFolderAndSelectItems(item, None, 0).is_ok();
        ILFree(Some(item));
        ok
    }
}
