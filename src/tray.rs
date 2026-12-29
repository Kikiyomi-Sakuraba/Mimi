//! The tray icon exists only while the main window is in the notification area.
use crate::i18n::t as tr;
use crate::{timers, DropEvent};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    rc::Rc,
};
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};
use winit::{
    event_loop::EventLoopProxy,
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::Window,
};

#[derive(Clone, Copy, Debug)]
pub enum Command {
    Restore,
    Toggle,
    Quit,
    CancelSleep,
    StopAlarm,
}

// Copy deadlines into the tray. A nested Win32 popup loop must never borrow
// the app, and remaining time should reflect the moment of the right-click.
#[derive(Clone, Copy, Default, PartialEq)]
struct Schedule {
    sleep: Option<f64>,
    alarm: Option<f64>,
    ringing: bool,
}

impl Schedule {
    fn minutes(self, now: f64) -> u32 {
        ((self.sleep.unwrap_or(now) - now) / 60.).ceil() as u32
    }

    fn labels(self, now: f64) -> (Option<String>, Option<String>) {
        let minutes = self.minutes(now);
        let sleep = self.sleep.filter(|_| minutes > 0).map(|end| {
            let at = timers::display(end);
            trf!(
                "スリープ · 残り {minutes} 分（{at} 終了）",
                minutes = minutes,
                at = at
            )
        });
        let alarm = if self.ringing {
            Some(tr("目覚まし · 鳴動中").into())
        } else {
            self.alarm.filter(|&end| end > now).map(|end| {
                let title = tr("目覚まし");
                format!("{title} · {}", timers::display(end))
            })
        };
        (sleep, alarm)
    }

    fn tip(self, now: f64) -> [u16; 128] {
        let (sleep, alarm) = self.labels(now);
        let mut label = "Mimi".to_string();
        for text in [sleep, alarm].into_iter().flatten() {
            label.push_str("  /  ");
            label.push_str(&text);
        }
        let mut units = [0; 128];
        for (unit, ch) in units[..127].iter_mut().zip(label.encode_utf16()) {
            *unit = ch;
        }
        units
    }
}

pub struct Tray(Rc<State>);

struct State {
    hwnd: HWND,
    proxy: EventLoopProxy<DropEvent>,
    callback: u32,
    taskbar_created: u32,
    attached: Cell<bool>,
    visible: Cell<bool>,
    in_menu: Cell<bool>,
    schedule: Cell<Schedule>,
    last_tip: Cell<Option<(Schedule, u32, u64)>>,
}

// Subclass procedures run on the HWND's owning thread. Keep an Rc during
// nested message loops (e.g. TrackPopupMenu), never a borrowed Rust pointer.
thread_local! {
    static TRAYS: RefCell<BTreeMap<isize, Rc<State>>> = const { RefCell::new(BTreeMap::new()) };
}
const ID: usize = 1;

impl Tray {
    pub fn attach(window: &Window, proxy: EventLoopProxy<DropEvent>) -> Result<Self, String> {
        let RawWindowHandle::Win32(handle) =
            window.window_handle().map_err(|e| e.to_string())?.as_raw()
        else {
            return Err("Win32 window required".into());
        };
        let hwnd = HWND(handle.hwnd.get());
        // SAFETY: static null-terminated UTF-16 strings, live winit window on this thread.
        let callback = unsafe { RegisterWindowMessageW(w!("Mimi.Native.Tray")) };
        let taskbar_created = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
        if callback == 0
            || taskbar_created == 0
            || TRAYS.with(|trays| trays.borrow().contains_key(&hwnd.0))
            || !unsafe { SetWindowSubclass(hwnd, Some(subclass), ID, 0) }.as_bool()
        {
            return Err("Cannot register Mimi tray notifications".into());
        }
        let state = Rc::new(State {
            hwnd,
            proxy,
            callback,
            taskbar_created,
            attached: Cell::new(true),
            visible: Cell::new(false),
            in_menu: Cell::new(false),
            schedule: Cell::default(),
            last_tip: Cell::default(),
        });
        TRAYS.with(|trays| trays.borrow_mut().insert(hwnd.0, state.clone()));
        Ok(Self(state))
    }

    /// Only hide the window if set_visible(true) succeeds.
    pub fn set_visible(&mut self, visible: bool) -> bool {
        self.0.set_visible(visible)
    }

    pub fn update(&self, timers: &timers::Timers) {
        let schedule = Schedule {
            sleep: timers.sleep,
            alarm: timers.alarm,
            ringing: timers.ringing,
        };
        self.0.schedule.set(schedule);
        if !self.0.visible.get() {
            return;
        }
        let now = timers::now();
        // Recheck local end times on minute boundaries too (DST, timezone
        // changes). No periodic Shell calls for an idle player.
        let minute = if schedule.sleep.is_some() || schedule.alarm.is_some() {
            now as u64 / 60
        } else {
            0
        };
        let stamp = (schedule, schedule.minutes(now), minute);
        if self.0.last_tip.get() == Some(stamp) {
            return;
        }
        let icon = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.0.hwnd,
            uID: ID as u32,
            uFlags: NIF_TIP,
            szTip: schedule.tip(now),
            ..Default::default()
        };
        // SAFETY: The tray icon belongs to this HWND. Only its tip changes.
        if unsafe { Shell_NotifyIconW(NIM_MODIFY, &icon) }.as_bool() {
            self.0.last_tip.set(Some(stamp));
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        self.0.detach();
    }
}

impl State {
    fn set_visible(&self, visible: bool) -> bool {
        if !self.attached.get() {
            return !visible;
        }
        if visible == self.visible.get() {
            return true;
        }
        let mut icon = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: ID as u32,
            ..Default::default()
        };
        if !visible {
            self.visible.set(false);
            // SAFETY: the pair (hWnd, uID) uniquely identifies our icon.
            return unsafe { Shell_NotifyIconW(NIM_DELETE, &icon) }.as_bool();
        }
        // SAFETY: the icon is borrowed from winit or the shared system icon
        // table. Shell_NotifyIcon copies it and we must not call DestroyIcon.
        unsafe {
            let mut handle = HICON(
                SendMessageW(
                    self.hwnd,
                    WM_GETICON,
                    WPARAM(ICON_SMALL as usize),
                    LPARAM(0),
                )
                .0,
            );
            if handle.0 == 0 {
                let Ok(default) = LoadIconW(None, IDI_APPLICATION) else {
                    return false;
                };
                handle = default;
            }
            icon.hIcon = handle;
            icon.uCallbackMessage = self.callback;
            icon.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            icon.szTip = self.schedule.get().tip(timers::now());
            self.last_tip.set(None);
            let added = self.attached.get()
                && (Shell_NotifyIconW(NIM_ADD, &icon).as_bool()
                    || Shell_NotifyIconW(NIM_MODIFY, &icon).as_bool());
            self.visible.set(added && self.attached.get());
            self.visible.get()
        }
    }

    fn detach(&self) {
        if self.attached.replace(false) {
            let _ = TRAYS.try_with(|trays| trays.borrow_mut().remove(&self.hwnd.0));
            // SAFETY: drop and WM_NCDESTROY both run on this HWND's owner thread.
            unsafe {
                let _ = RemoveWindowSubclass(self.hwnd, Some(subclass), ID);
                if self.visible.replace(false) {
                    let icon = NOTIFYICONDATAW {
                        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
                        hWnd: self.hwnd,
                        uID: ID as u32,
                        ..Default::default()
                    };
                    let _ = Shell_NotifyIconW(NIM_DELETE, &icon);
                }
            }
        }
    }

    fn send(&self, command: Command) {
        if self.attached.get() {
            let _ = self.proxy.send_event(DropEvent::Tray(command));
        }
    }

    fn fill_menu(&self, menu: HMENU) -> windows::core::Result<()> {
        let s = self.schedule.get();
        let item = |id, text: &str| {
            let wide: Vec<_> = text.encode_utf16().chain([0]).collect();
            let flags = if text.is_empty() {
                MF_SEPARATOR
            } else if id == 0 {
                MF_STRING | MF_GRAYED
            } else {
                MF_STRING
            };
            // SAFETY: AppendMenuW copies this terminated string into our menu.
            unsafe { AppendMenuW(menu, flags, id, PCWSTR(wide.as_ptr())) }
        };
        item(1, tr("Mimi を表示"))?;
        item(2, tr("一括再生・一時停止"))?;
        let (sleep, alarm) = s.labels(timers::now());
        if let Some(label) = sleep {
            item(0, "")?;
            item(0, &label)?;
            item(4, tr("タイマーを解除"))?;
        }
        if let Some(label) = alarm {
            item(0, "")?;
            item(0, &label)?;
            item(
                5,
                if s.ringing {
                    tr("目覚ましを止める")
                } else {
                    tr("目覚ましを解除")
                },
            )?;
        }
        item(0, "")?;
        item(3, tr("終了する"))
    }

    fn menu(&self) -> Option<Command> {
        // SAFETY: this thread owns and destroys
        // the menu after the synchronous popup returns, including cancellation.
        unsafe {
            let mut pt = POINT::default();
            GetCursorPos(&mut pt).ok()?;
            let menu = CreatePopupMenu().ok()?;
            let choice = if self.fill_menu(menu).is_ok() {
                let _ = SetForegroundWindow(self.hwnd);
                let result = TrackPopupMenu(
                    menu,
                    TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
                    pt.x,
                    pt.y,
                    0,
                    self.hwnd,
                    None,
                );
                // Required to let a notification-area popup dismiss normally.
                let _ = PostMessageW(self.hwnd, WM_NULL, WPARAM(0), LPARAM(0));
                result.0
            } else {
                1
            };
            let _ = DestroyMenu(menu);
            match choice {
                1 => Some(Command::Restore),
                2 => Some(Command::Toggle),
                3 => Some(Command::Quit),
                4 => Some(Command::CancelSleep),
                5 => Some(Command::StopAlarm),
                _ => None,
            }
        }
    }
}

unsafe extern "system" fn subclass(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    // Registered window messages live in the range 0xC000..=0xFFFF.
    if msg >= 0xc000 || msg == WM_NCDESTROY {
        let tray = TRAYS
            .try_with(|trays| trays.borrow().get(&hwnd.0).cloned())
            .ok()
            .flatten();
        if let Some(tray) = tray {
            if msg == WM_NCDESTROY {
                tray.detach();
            } else if msg == tray.taskbar_created {
                // Explorer restarted. Never strand a hidden player without an icon.
                if tray.visible.replace(false) && !tray.set_visible(true) {
                    tray.send(Command::Restore);
                }
            } else if msg == tray.callback && wp.0 == ID && tray.visible.get() {
                // Default notification protocol: wParam is the ID, lParam the message.
                match lp.0 as u32 {
                    WM_LBUTTONUP | NIN_SELECT => tray.send(Command::Restore),
                    WM_RBUTTONUP | WM_CONTEXTMENU if !tray.in_menu.replace(true) => {
                        let command = tray.menu();
                        tray.in_menu.set(false);
                        if let Some(command) = command {
                            tray.send(command);
                        }
                    }
                    _ => {}
                }
                return LRESULT(0);
            }
        }
    }
    // SAFETY: forward unhandled messages along the original subclass chain.
    unsafe { DefSubclassProc(hwnd, msg, wp, lp) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn popup_uses_current_deadlines_and_hides_expired_timers() {
        let s = Schedule {
            sleep: Some(1060.1),
            alarm: Some(1160.),
            ..Schedule::default()
        };
        assert_eq!(s.minutes(1000.), 2);
        assert_eq!(s.minutes(1001.), 1);
        assert!(s
            .labels(1001.)
            .0
            .unwrap()
            .contains(&timers::display(1060.1)));
        assert_eq!(s.labels(1060.1).0, None);
        assert_eq!(s.labels(1200.), (None, None));
        let ringing = Schedule { ringing: true, ..s };
        assert!(ringing.labels(1200.).1.unwrap().contains("鳴動中"));
        assert_eq!(ringing.tip(1000.)[127], 0);
    }
}
