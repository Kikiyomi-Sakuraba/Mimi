//! OLE gives us the actual pointer position for every DragOver and the final Drop.
//! winit 0.30 exposes file entry/exit but discards these positions on Windows.
use crate::{
    clipboard,
    player::pages::browser::{Format, Selection},
    DropEvent,
};
use std::{cell::Cell, path::PathBuf};
use windows::{
    core::{implement, Result},
    Win32::{
        Foundation::{HWND, POINT, POINTL, S_OK},
        Graphics::Gdi::ScreenToClient,
        System::{
            Com::{IDataObject, DVASPECT_CONTENT, FORMATETC, TYMED_HGLOBAL},
            Ole::{
                IDropTarget, IDropTarget_Impl, OleInitialize, OleUninitialize, RegisterDragDrop,
                ReleaseStgMedium, RevokeDragDrop, CF_HDROP, DROPEFFECT, DROPEFFECT_COPY,
                DROPEFFECT_LINK, DROPEFFECT_NONE,
            },
            SystemServices::MODIFIERKEYS_FLAGS,
        },
    },
};
use winit::{
    event_loop::EventLoopProxy,
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::Window,
};

/// Owned by the display, on the creating UI thread. Revoke before destroying the HWND.
pub struct Registration(HWND);
impl Registration {
    pub fn attach(
        window: &Window,
        proxy: EventLoopProxy<DropEvent>,
    ) -> std::result::Result<Self, String> {
        let RawWindowHandle::Win32(handle) =
            window.window_handle().map_err(|e| e.to_string())?.as_raw()
        else {
            return Err("Win32 window required".into());
        };
        let hwnd = HWND(handle.hwnd.get());
        // SAFETY: the UI thread owns the live HWND and runs the OLE message pump.
        // The registration balances initialization even when registration fails.
        unsafe { OleInitialize(None).map_err(|e| e.to_string())? };
        let target: IDropTarget = Target {
            hwnd,
            proxy,
            offer: Cell::new(Offer::None),
        }
        .into();
        // SAFETY: Windows retains its own COM reference until RevokeDragDrop.
        unsafe {
            if let Err(e) = RegisterDragDrop(hwnd, &target) {
                OleUninitialize();
                return Err(e.to_string());
            }
        }
        Ok(Self(hwnd))
    }
}
impl Drop for Registration {
    fn drop(&mut self) {
        // SAFETY: paired with attach, on the same thread. WM_DESTROY may already
        // have revoked the target if Windows initiated window destruction.
        unsafe {
            let _ = RevokeDragDrop(self.0);
            OleUninitialize();
        }
    }
}

const FORMAT: FORMATETC = FORMATETC {
    cfFormat: CF_HDROP.0,
    ptd: std::ptr::null_mut(),
    dwAspect: DVASPECT_CONTENT.0,
    lindex: -1,
    tymed: TYMED_HGLOBAL.0 as u32,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Offer {
    None,
    Files,
    Links,
}

fn text_formats() -> impl Iterator<Item = (FORMATETC, Format)> {
    clipboard::formats().map(|(id, kind)| {
        (
            FORMATETC {
                cfFormat: id,
                ..FORMAT
            },
            kind,
        )
    })
}

fn offers(data: &IDataObject, format: &FORMATETC) -> bool {
    // SAFETY: data is borrowed for this callback. Do not request the payload
    // while hovering over panes.
    unsafe { data.QueryGetData(format) == S_OK }
}

fn offer(data: &IDataObject) -> Offer {
    if text_formats().any(|(format, _)| offers(data, &format)) {
        Offer::Links
    } else if offers(data, &FORMAT) {
        Offer::Files
    } else {
        Offer::None
    }
}

fn links(data: &IDataObject) -> Selection {
    let mut selection = Selection::default();
    for (format, kind) in text_formats().filter(|(f, _)| offers(data, f)) {
        // SAFETY: GetData grants ownership of the medium. Copy before
        // releasing, even on an unsupported type or an invalid string.
        let text = unsafe {
            let Ok(mut medium) = data.GetData(&format) else {
                continue;
            };
            let text = if medium.tymed == FORMAT.tymed {
                clipboard::text_block(medium.u.hGlobal, kind)
            } else {
                None
            };
            ReleaseStgMedium(&mut medium);
            text
        };
        if let Some(text) = text {
            selection.offer(kind, text);
        }
    }
    selection
}

fn paths(data: &IDataObject) -> Result<Vec<PathBuf>> {
    // SAFETY: only CF_HDROP is requested. Always release the medium after
    // copying filenames, including when the source uses a custom releaser.
    unsafe {
        let mut medium = data.GetData(&FORMAT)?;
        let files = if medium.tymed == FORMAT.tymed {
            clipboard::paths(medium.u.hGlobal)
        } else {
            Vec::new()
        };
        ReleaseStgMedium(&mut medium);
        Ok(files)
    }
}

#[implement(IDropTarget)]
struct Target {
    hwnd: HWND,
    proxy: EventLoopProxy<DropEvent>,
    offer: Cell<Offer>,
}
impl Target {
    fn client(&self, p: &POINTL) -> Option<(f32, f32)> {
        let mut pos = POINT { x: p.x, y: p.y };
        // SAFETY: the window is registered and pos has the Win32 POINT layout.
        unsafe { ScreenToClient(self.hwnd, &mut pos) }
            .as_bool()
            .then_some((pos.x as f32, pos.y as f32))
    }
    fn post(&self, event: DropEvent) {
        let _ = self.proxy.send_event(event);
    }
    fn effect(&self, out: *mut DROPEFFECT, offer: Offer) {
        // SAFETY: OLE provides a writable in/out effect for the callback.
        // Adding a path to a queue must never move or delete the original.
        unsafe {
            if let Some(effect) = out.as_mut() {
                *effect = if offer != Offer::None && effect.0 & DROPEFFECT_COPY.0 != 0 {
                    DROPEFFECT_COPY
                } else if offer == Offer::Links && effect.0 & DROPEFFECT_LINK.0 != 0 {
                    DROPEFFECT_LINK
                } else {
                    DROPEFFECT_NONE
                };
            }
        }
    }
}
#[allow(non_snake_case)]
impl IDropTarget_Impl for Target {
    fn DragEnter(
        &self,
        data: Option<&IDataObject>,
        keys: MODIFIERKEYS_FLAGS,
        p: &POINTL,
        out: *mut DROPEFFECT,
    ) -> Result<()> {
        self.offer.set(data.map_or(Offer::None, offer));
        self.DragOver(keys, p, out)
    }
    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, p: &POINTL, out: *mut DROPEFFECT) -> Result<()> {
        let pos = self.client(p).filter(|_| self.offer.get() != Offer::None);
        self.effect(out, pos.map_or(Offer::None, |_| self.offer.get()));
        if let Some(pos) = pos {
            self.post(DropEvent::Over(pos));
        }
        Ok(())
    }
    fn DragLeave(&self) -> Result<()> {
        self.offer.set(Offer::None);
        self.post(DropEvent::Leave);
        Ok(())
    }
    fn Drop(
        &self,
        data: Option<&IDataObject>,
        _: MODIFIERKEYS_FLAGS,
        p: &POINTL,
        out: *mut DROPEFFECT,
    ) -> Result<()> {
        // Capture the release point BEFORE obtaining data from the source.
        let pos = self.client(p);
        let offered = self.offer.replace(Offer::None);
        if let (Some(pos), Some(data)) = (pos, data) {
            let files = if offers(data, &FORMAT) {
                paths(data).unwrap_or_default()
            } else {
                Vec::new()
            };
            let selection = links(data);
            if selection.has_links()
                || selection.has_playlist()
                || (files.is_empty() && offered == Offer::Links)
            {
                let tracks = selection.tracks(files);
                self.effect(
                    out,
                    if tracks.is_ok() {
                        Offer::Links
                    } else {
                        Offer::None
                    },
                );
                self.post(DropEvent::Links(pos, tracks));
                return Ok(());
            }
            if !files.is_empty() {
                self.effect(out, Offer::Files);
                self.post(DropEvent::Files(pos, files));
                return Ok(());
            }
        }
        self.effect(out, Offer::None);
        self.post(DropEvent::Leave);
        Ok(())
    }
}

#[cfg(test)]
mod link_tests {
    use super::*;
    use windows::Win32::{
        Foundation::GlobalFree,
        System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE},
    };

    #[test]
    fn ole_text_stops_at_nul_before_unused_storage() {
        let text = "雨音 https://nico.ms/sm1";
        let wide: Vec<u16> = format!("{text}\0ignore\0").encode_utf16().collect();
        // SAFETY: the test owns the allocated storage through the final copy.
        unsafe {
            let mem = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2).unwrap();
            let ptr = GlobalLock(mem).cast::<u16>();
            assert!(!ptr.is_null());
            ptr.copy_from_nonoverlapping(wide.as_ptr(), wide.len());
            let _ = GlobalUnlock(mem);
            let copied = clipboard::text_block(mem, Format::UnicodeText);
            let _ = GlobalFree(mem);
            assert_eq!(copied.as_deref(), Some(text));
        }
    }
}
