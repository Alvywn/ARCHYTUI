//! Smart bars share one watchdog. WinEvents schedule an earlier check without
//! moving the deadline when a second event arrives.
use nacre_platform::wins::tracker;
use std::cell::Cell;
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowThreadProcessId, KillTimer, SetTimer,
};

pub const RAIL: u8 = 1;
pub const VISOR: u8 = 2;
pub const DECK: u8 = 4;
const EVENT_TIMER: usize = 0x5341;
const WATCHDOG: usize = 0x5342;

thread_local! {
    static ENABLED: Cell<bool> = const { Cell::new(false) };
    static BARS: Cell<u8> = const { Cell::new(0) };
    static PENDING: Cell<bool> = const { Cell::new(false) };
    static ARMED: Cell<bool> = const { Cell::new(false) };
}

pub fn init(enabled: bool) {
    ENABLED.set(enabled);
    if enabled {
        tracker::install_fx(|_, _| schedule());
    }
}

pub fn subscribe(bar: u8, on: bool) {
    if !ENABLED.get() {
        return;
    }
    let mask = BARS.get();
    BARS.set(if on { mask | bar } else { mask & !bar });
    if BARS.get() == 0 {
        if ARMED.get() || PENDING.get() {
            pause();
        }
    } else if !ARMED.get() && !crate::gamemode::is_active() {
        resume();
    }
}

fn schedule() {
    if BARS.get() == 0 || PENDING.get() || crate::gamemode::is_active() {
        return;
    }
    if let Some(hwnd) = crate::mainwin::handle() {
        // SAFETY: unique timer ID on our UI window; no callback or pointer payload.
        PENDING.set(unsafe { SetTimer(Some(hwnd), EVENT_TIMER, 40, None) } != 0);
    }
}

pub fn resume() {
    if BARS.get() == 0 || ARMED.get() {
        return;
    }
    if let Some(hwnd) = crate::mainwin::handle() {
        // SAFETY: the UI thread owns the target HWND and both timer IDs.
        ARMED.set(unsafe { SetTimer(Some(hwnd), WATCHDOG, 1000, None) } != 0);
        schedule();
    }
}

pub fn pause() {
    if let Some(hwnd) = crate::mainwin::handle() {
        // SAFETY: release only our own timers from the owning UI thread.
        unsafe {
            if ARMED.replace(false) {
                let _ = KillTimer(Some(hwnd), WATCHDOG);
            }
            if PENDING.replace(false) {
                let _ = KillTimer(Some(hwnd), EVENT_TIMER);
            }
        }
    }
}

pub fn on_timer(id: usize) -> bool {
    if id != EVENT_TIMER && id != WATCHDOG {
        return false;
    }
    if id == EVENT_TIMER {
        if !PENDING.replace(false) {
            return true;
        }
        if let Some(hwnd) = crate::mainwin::handle() {
            // SAFETY: this is our one-shot event timer on the main window.
            unsafe {
                let _ = KillTimer(Some(hwnd), EVENT_TIMER);
            }
        }
    }
    if !crate::gamemode::is_active() {
        let bars = BARS.get();
        if bars & RAIL != 0 {
            crate::menubar::reconcile_overlap();
        }
        if bars & VISOR != 0 {
            crate::notch::reconcile_overlap();
        }
        if bars & DECK != 0 {
            crate::dock::reconcile_overlap();
        }
    }
    true
}

pub fn foreground(smart: bool) -> isize {
    if smart && ENABLED.get() && !crate::gamemode::is_active() {
        // SAFETY: reads a borrowed HWND and writes only to the stack PID.
        unsafe {
            let hwnd = GetForegroundWindow();
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid != 0 && pid != std::process::id() {
                return hwnd.0 as isize;
            }
        }
    }
    tracker::external_foreground()
}
