use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};
use std::sync::Mutex;
use windows::core::w;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::Shell::{
    SHAppBarMessage, ABE_BOTTOM, ABE_TOP, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS, APPBARDATA,
};
use windows::Win32::UI::WindowsAndMessaging::RegisterWindowMessageW;

static BOTTOM: AtomicIsize = AtomicIsize::new(0);
static TOP: AtomicIsize = AtomicIsize::new(0);
static APPBAR_CALLBACK: AtomicU32 = AtomicU32::new(0);
static TOP_POS: Mutex<Option<(i32, i32, i32, i32)>> = Mutex::new(None);
static BOTTOM_POS: Mutex<Option<(i32, i32, i32, i32)>> = Mutex::new(None);

#[derive(Clone, Copy, Debug, Default)]
pub struct SlotSnapshot {
    pub top_hwnd: isize,
    pub bottom_hwnd: isize,
}

pub fn snapshot() -> SlotSnapshot {
    SlotSnapshot {
        top_hwnd: TOP.load(Ordering::Acquire),
        bottom_hwnd: BOTTOM.load(Ordering::Acquire),
    }
}

pub fn is_callback_message(message: u32) -> bool {
    let registered = APPBAR_CALLBACK.load(Ordering::Acquire);
    registered != 0 && message == registered
}

fn emit_state(event: &str) {
    if !crate::log::smart_diagnostics_enabled() {
        return;
    }
    let slots = snapshot();
    crate::log::smart_line(&format!(
        "appbar-state event={event} top_hwnd={:#x} bottom_hwnd={:#x} deck_appbar_registered={} taskbar_hidden={} taskbar_registered_by_archyt=false taskbar_appbar=Windows-Shell-owned",
        slots.top_hwnd,
        slots.bottom_hwnd,
        slots.bottom_hwnd != 0,
        crate::shell::taskbar::is_hidden(),
    ));
    for monitor in crate::monitor::enumerate() {
        crate::log::smart_line(&format!(
            "appbar-workarea event={event} device={:?} rcMonitor={},{},{},{} rcWork={},{},{},{}",
            monitor.device_name,
            monitor.rect.left, monitor.rect.top, monitor.rect.right, monitor.rect.bottom,
            monitor.work_area.left, monitor.work_area.top, monitor.work_area.right, monitor.work_area.bottom,
        ));
    }
}

fn record_position(
    slot: &AtomicIsize,
    previous: &Mutex<Option<(i32, i32, i32, i32)>>,
    edge: &str,
    hwnd: HWND,
    rect: RECT,
) -> bool {
    if !crate::log::smart_diagnostics_enabled() {
        return false;
    }
    let next = (rect.left, rect.top, rect.right, rect.bottom);
    let Ok(mut previous) = previous.lock() else { return false };
    let changed = *previous != Some(next);
    if changed {
        *previous = Some(next);
        crate::log::smart_line(&format!(
            "appbar-position edge={edge} hwnd={:#x} slot_hwnd={:#x} rect={next:?}",
            hwnd.0 as isize,
            slot.load(Ordering::Acquire)
        ));
    }
    changed
}

fn data(h: HWND) -> APPBARDATA {
    APPBARDATA {
        cbSize: std::mem::size_of::<APPBARDATA>() as u32,
        hWnd: h,
        ..Default::default()
    }
}

fn reserve(
    slot: &AtomicIsize,
    hwnd: HWND,
    top_edge: bool,
    bounds: RECT,
    strip_h: i32,
) -> Option<i32> {
    unsafe {
        let mut abd = data(hwnd);
        abd.uCallbackMessage = RegisterWindowMessageW(w!("NacreAppBar"));
        APPBAR_CALLBACK.store(abd.uCallbackMessage, Ordering::Release);
        if slot.load(Ordering::Relaxed) != hwnd.0 as isize {
            let _ = SHAppBarMessage(ABM_REMOVE, &mut abd);
            if SHAppBarMessage(ABM_NEW, &mut abd) == 0 {
                crate::log::smart_line(&format!(
                    "appbar-register-failed edge={} hwnd={:#x}",
                    if top_edge { "top" } else { "bottom" },
                    hwnd.0 as isize
                ));
                return None;
            }
            slot.store(hwnd.0 as isize, Ordering::Relaxed);
            crate::log::smart_line(&format!(
                "appbar-register edge={} hwnd={:#x}",
                if top_edge { "top" } else { "bottom" },
                hwnd.0 as isize
            ));
            emit_state("register");
        }
        if top_edge {
            abd.uEdge = ABE_TOP;
            abd.rc = RECT {
                left: bounds.left,
                top: bounds.top,
                right: bounds.right,
                bottom: bounds.top + strip_h,
            };
            SHAppBarMessage(ABM_QUERYPOS, &mut abd);
            abd.rc.bottom = abd.rc.top + strip_h;
            SHAppBarMessage(ABM_SETPOS, &mut abd);
            if record_position(slot, &TOP_POS, "top", hwnd, abd.rc) {
                emit_state("top-position-changed");
            }
            Some(abd.rc.bottom)
        } else {
            abd.uEdge = ABE_BOTTOM;
            abd.rc = RECT {
                left: bounds.left,
                top: bounds.bottom - strip_h,
                right: bounds.right,
                bottom: bounds.bottom,
            };
            SHAppBarMessage(ABM_QUERYPOS, &mut abd);
            abd.rc.top = abd.rc.bottom - strip_h;
            SHAppBarMessage(ABM_SETPOS, &mut abd);
            if record_position(slot, &BOTTOM_POS, "bottom", hwnd, abd.rc) {
                emit_state("bottom-position-changed");
            }
            Some(abd.rc.top)
        }
    }
}

pub fn reserve_bottom(hwnd: HWND, screen_w: i32, screen_h: i32, strip_h: i32) -> Option<i32> {
    reserve(
        &BOTTOM,
        hwnd,
        false,
        RECT {
            left: 0,
            top: 0,
            right: screen_w,
            bottom: screen_h,
        },
        strip_h,
    )
}

pub fn reserve_bottom_on(hwnd: HWND, bounds: RECT, strip_h: i32) -> Option<i32> {
    if bounds.right <= bounds.left || bounds.bottom <= bounds.top || strip_h <= 0 {
        return None;
    }
    reserve(&BOTTOM, hwnd, false, bounds, strip_h)
}

pub fn reserve_top(hwnd: HWND, screen_w: i32, strip_h: i32) -> Option<i32> {
    reserve(
        &TOP,
        hwnd,
        true,
        RECT {
            left: 0,
            top: 0,
            right: screen_w,
            bottom: 0,
        },
        strip_h,
    )
}

pub fn reserve_top_on(hwnd: HWND, bounds: RECT, strip_h: i32) -> Option<i32> {
    if bounds.right <= bounds.left || bounds.bottom <= bounds.top || strip_h <= 0 {
        return None;
    }
    reserve(&TOP, hwnd, true, bounds, strip_h)
}

fn remove(slot: &AtomicIsize) {
    let h = slot.swap(0, Ordering::Relaxed);
    if h != 0 {
        unsafe {
            let mut abd = data(HWND(h as *mut _));
            SHAppBarMessage(ABM_REMOVE, &mut abd);
        }
        let (edge, previous) = if std::ptr::eq(slot, &TOP) {
            ("top", &TOP_POS)
        } else {
            ("bottom", &BOTTOM_POS)
        };
        if let Ok(mut previous) = previous.lock() {
            *previous = None;
        }
        crate::log::smart_line(&format!("appbar-remove edge={edge} hwnd={h:#x}"));
        emit_state("remove");
    }
}

pub fn release_top() {
    remove(&TOP);
}

pub fn release_bottom() {
    remove(&BOTTOM);
}

pub fn release() {
    remove(&BOTTOM);
    remove(&TOP);
}
