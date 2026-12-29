//! Each executable has its own local-session mutex and message-only window.
//! Portable installations in different directories stay independent.
use super::{Inbox, LIMIT};
use crate::i18n::t as tr;
use std::{
    cell::RefCell,
    ffi::OsString,
    hash::{DefaultHasher, Hash, Hasher},
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::PathBuf,
    rc::{Rc, Weak},
    time::{Duration, Instant},
};
use windows::{
    core::{w, PCWSTR, PWSTR},
    Win32::{
        Foundation::{
            CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HWND, LPARAM, LRESULT, WPARAM,
        },
        System::{DataExchange::COPYDATASTRUCT, Threading::*},
        UI::{
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    },
};

const TAG: usize = 0x4D4E_0001;
const MAX_BYTES: usize = 128 * 1024;
const FAILED: &str =
    "起動中の Mimi にファイルを渡せません。開いているウィンドウを確認してください。";

type Destination = (HWND, Weak<RefCell<Inbox>>);
thread_local! {
    static TARGET:RefCell<Option<Destination>>=const {RefCell::new(None)};
}

struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: successful CreateMutexW or OpenProcess, closed exactly once.
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
struct MessageWindow(HWND);
impl MessageWindow {
    fn new() -> Result<Self, String> {
        // An empty title keeps this window undiscoverable by the application
        // lookup until a primary window has installed its subclass.
        let hwnd = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                PCWSTR::null(),
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                None,
                None,
                None,
            )
        };
        if hwnd.0 == 0 {
            return Err(windows::core::Error::from_win32().to_string());
        }
        Ok(Self(hwnd))
    }
}
impl Drop for MessageWindow {
    fn drop(&mut self) {
        // SAFETY: message-only window created on this same thread.
        unsafe {
            let _ = DestroyWindow(self.0);
        }
    }
}

pub(super) struct Guard {
    window: MessageWindow,
    _mutex: Handle,
}
impl Guard {
    pub(super) fn start(
        inbox: &Rc<RefCell<Inbox>>,
        files: &[PathBuf],
    ) -> Result<Option<Self>, String> {
        let mut id = DefaultHasher::new();
        identity(std::env::current_exe().map_err(|e| e.to_string())?).hash(&mut id);
        let name = format!("Mimi.Native.Open.{:016X}", id.finish());
        let token: Vec<u16> = name.encode_utf16().chain([0]).collect();
        let mutex_name: Vec<u16> = format!(r"Local\{name}").encode_utf16().chain([0]).collect();
        // SAFETY: both names are NUL-terminated and live through each call.
        let mutex = unsafe { CreateMutexW(None, false, PCWSTR(mutex_name.as_ptr())) }
            .map_err(|e| e.to_string())?;
        let exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
        let mutex = Handle(mutex);
        let window = MessageWindow::new()?;
        if exists {
            forward(PCWSTR(token.as_ptr()), window.0, files)?;
            return Ok(None);
        }
        let hwnd = window.0;
        if !unsafe { SetWindowSubclass(hwnd, Some(subclass), TAG, 0) }.as_bool() {
            return Err(tr("ファイル受信用のウィンドウを作成できません。").into());
        }
        TARGET.with(|t| *t.borrow_mut() = Some((hwnd, Rc::downgrade(inbox))));
        let guard = Self {
            window,
            _mutex: mutex,
        };
        unsafe { SetWindowTextW(hwnd, PCWSTR(token.as_ptr())) }.map_err(|e| e.to_string())?;
        Ok(Some(guard))
    }
}
impl Drop for Guard {
    fn drop(&mut self) {
        let _ = TARGET.try_with(|t| t.borrow_mut().take());
        unsafe {
            let _ = RemoveWindowSubclass(self.window.0, Some(subclass), TAG);
        }
    }
}

fn identity(path: PathBuf) -> String {
    path.to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_lowercase()
}

// Check both the target and the window supplied by the sender before any
// handoff. This is IPC for opening media, never a command-line interpreter.
fn peer(hwnd: HWND) -> Option<u32> {
    let mut pid = 0;
    if hwnd.0 == 0
        || unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) } == 0
        || pid == unsafe { GetCurrentProcessId() }
    {
        return None;
    }
    let process =
        Handle(unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?);
    let mut path = vec![0u16; 32768];
    let mut n = path.len() as u32;
    unsafe {
        QueryFullProcessImageNameW(
            process.0,
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &mut n,
        )
    }
    .ok()?;
    let other = PathBuf::from(OsString::from_wide(path.get(..n as usize)?));
    (identity(other) == identity(std::env::current_exe().ok()?)).then_some(pid)
}

fn forward(name: PCWSTR, sender: HWND, files: &[PathBuf]) -> Result<(), String> {
    let mut data = Vec::<u16>::new();
    for path in files {
        data.extend(path.as_os_str().encode_wide());
        data.push(0);
        if data.len() > MAX_BYTES / 2 {
            return Err("ファイル名の合計が長すぎます。".into());
        }
    }
    if data.is_empty() {
        data.push(0);
    }
    // During simultaneous launches the primary may still be creating its
    // message window. Never resend a timed-out batch: it may be in progress.
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let receiver = unsafe { FindWindowExW(HWND_MESSAGE, None, w!("STATIC"), name) };
        if receiver.0 != 0 {
            let pid = peer(receiver).ok_or(tr(FAILED))?;
            let message = COPYDATASTRUCT {
                dwData: TAG,
                cbData: (data.len() * 2) as u32,
                lpData: data.as_mut_ptr().cast(),
            };
            let mut result = 0;
            // SAFETY: WM_COPYDATA is synchronous. Windows marshals the
            // bounded UTF-16 buffer into the receiving process.
            let sent = unsafe {
                let _ = AllowSetForegroundWindow(pid);
                SendMessageTimeoutW(
                    receiver,
                    WM_COPYDATA,
                    WPARAM(sender.0 as usize),
                    LPARAM((&message as *const COPYDATASTRUCT) as isize),
                    SMTO_ABORTIFHUNG | SMTO_BLOCK | SMTO_ERRORONEXIT,
                    5000,
                    Some(&mut result),
                )
            };
            return if sent.0 != 0 && result == 1 {
                Ok(())
            } else {
                Err(tr(FAILED).into())
            };
        }
        if Instant::now() >= deadline {
            return Err(tr(FAILED).into());
        }
        std::thread::sleep(Duration::from_millis(30));
    }
}

fn decode(bytes: &[u8]) -> Option<Vec<PathBuf>> {
    if bytes.len() < 2 || bytes.len() > MAX_BYTES || !bytes.len().is_multiple_of(2) {
        return None;
    }
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|s| u16::from_le_bytes([s[0], s[1]]))
        .collect();
    let names = units.strip_suffix(&[0])?;
    if names.is_empty() {
        return Some(vec![]);
    }
    let mut files = vec![];
    for word in names.split(|c| *c == 0) {
        let path = PathBuf::from(OsString::from_wide(word));
        if files.len() >= LIMIT || !path.is_absolute() || !crate::supported(&path) {
            return None;
        }
        files.push(path);
    }
    Some(files)
}

unsafe extern "system" fn subclass(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    if msg != WM_COPYDATA {
        return unsafe { DefSubclassProc(hwnd, msg, wp, lp) };
    }
    if lp.0 == 0 || peer(HWND(wp.0 as isize)).is_none() {
        return LRESULT(0);
    }
    // SAFETY: Windows validates and maps the WM_COPYDATA structure and its
    // payload into this process for the callback. Never retain either pointer.
    let message = unsafe { &*(lp.0 as *const COPYDATASTRUCT) };
    if message.dwData != TAG || message.cbData as usize > MAX_BYTES || message.lpData.is_null() {
        return LRESULT(0);
    }
    let bytes =
        unsafe { std::slice::from_raw_parts(message.lpData.cast::<u8>(), message.cbData as usize) };
    let Some(files) = decode(bytes) else {
        return LRESULT(0);
    };
    let accepted = TARGET.try_with(|t| {
        let slot = t.try_borrow().ok()?;
        let (h, dest) = slot.as_ref()?;
        if *h != hwnd {
            return None;
        }
        let inbox = dest.upgrade()?;
        let mut inbox = inbox.try_borrow_mut().ok()?;
        Some(inbox.push(files, Instant::now()))
    });
    LRESULT(isize::from(matches!(accepted, Ok(Some(true)))))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filenames_only() {
        let payload = |s: &str| {
            s.encode_utf16()
                .flat_map(u16::to_le_bytes)
                .collect::<Vec<_>>()
        };
        let p = r"C:\music\声 (demo).flac";
        let b = payload(&format!("{p}\0"));
        assert_eq!(decode(&b), Some(vec![PathBuf::from(p)]));
        assert_eq!(decode(&[0, 0]), Some(vec![]));
        for bad in [
            "",
            "--play\0",
            "relative.mp3\0",
            "C:\\music\\app.exe\0",
            "C:\\missing.wav",
        ] {
            assert_eq!(decode(&payload(bad)), None);
        }
    }
}
