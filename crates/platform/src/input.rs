use std::sync::atomic::{AtomicIsize, AtomicU32, AtomicUsize, Ordering};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, IsWindow, IsWindowVisible, PostMessageW, SetWindowsHookExW, UnhookWindowsHookEx, HHOOK,
    MSLLHOOKSTRUCT, WH_MOUSE_LL, WM_LBUTTONDOWN, WM_MBUTTONDOWN, WM_RBUTTONDOWN, WM_XBUTTONDOWN,
};

static SUSPENDED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static HOOK: AtomicIsize = AtomicIsize::new(0);
static POPUP: AtomicIsize = AtomicIsize::new(0);
static NOTIFY: AtomicIsize = AtomicIsize::new(0);
static MSG: AtomicU32 = AtomicU32::new(0);
static COOKIE: AtomicUsize = AtomicUsize::new(0);
static EXTRA_RECT: [std::sync::atomic::AtomicI32; 4] = [const { std::sync::atomic::AtomicI32::new(0) }; 4];
static RECT: [std::sync::atomic::AtomicI32; 4] = [const { std::sync::atomic::AtomicI32::new(0) }; 4];

fn unhook_now() {
    let h = HOOK.swap(0, Ordering::AcqRel);
    if h != 0 {
        // SAFETY: `h` was returned by `SetWindowsHookExW` and atomically swapped to 0 above,
        // ensuring `UnhookWindowsHookEx` is called at most once for this handle.
        unsafe {
            let _ = UnhookWindowsHookEx(HHOOK(h as *mut _));
        }
    }
}

unsafe extern "system" fn proc(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code >= 0 {
        let m = wp.0 as u32;
        if matches!(m, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN) {
            let popup = POPUP.load(Ordering::Acquire);
            let notify = NOTIFY.load(Ordering::Acquire);
            let popup_hwnd = HWND(popup as *mut _);
            let notify_hwnd = HWND(notify as *mut _);
            // SAFETY: `IsWindow` and `IsWindowVisible` accept any HWND value safely and return
            // FALSE if the handle is invalid or already destroyed. Visibility is checked on
            // `popup_hwnd` (the visible menu/popup), while `notify_hwnd` may be a hidden
            // `HWND_MESSAGE` controller window that only needs to still exist (`IsWindow`).
            if popup == 0
                || notify == 0
                || !IsWindow(Some(popup_hwnd)).as_bool()
                || !IsWindowVisible(popup_hwnd).as_bool()
                || !IsWindow(Some(notify_hwnd)).as_bool()
            {
                POPUP.store(0, Ordering::Release);
                NOTIFY.store(0, Ordering::Release);
                unhook_now();
                return CallNextHookEx(None, code, wp, lp);
            }
            // SAFETY: Per Win32 `LowLevelMouseProc` contract, when `code >= 0`, `lp` points to a
            // valid `MSLLHOOKSTRUCT` for the duration of the callback.
            let pt = (*(lp.0 as *const MSLLHOOKSTRUCT)).pt;

            let inside = [&RECT, &EXTRA_RECT].iter().any(|bounds| {
                let [left, top, right, bottom] = bounds.each_ref().map(|value| value.load(Ordering::Relaxed));
                pt.x >= left && pt.x < right && pt.y >= top && pt.y < bottom
            });
            if !inside {
                let packed = ((pt.y as i16 as u16 as u32) << 16) | (pt.x as i16 as u16 as u32);
                let _ = PostMessageW(Some(notify_hwnd), MSG.load(Ordering::Acquire), WPARAM(COOKIE.load(Ordering::Acquire)), LPARAM(packed as isize));
                return LRESULT(1);
            }
        }
    }
    CallNextHookEx(None, code, wp, lp)
}


pub fn set_suspended(suspended: bool) {
    SUSPENDED.store(suspended, Ordering::Release);
    if suspended {
        POPUP.store(0, Ordering::Release);
        NOTIFY.store(0, Ordering::Release);
        unhook_now();
    }
}


pub fn begin_dismiss(rect: (i32, i32, i32, i32), popup: isize, notify: isize, msg: u32) {
    begin_dismiss_with_cookie(rect, None, popup, notify, msg, 0);
}

/// Opt-in identity for asynchronous dismissal and popup replacement. Legacy callers still receive WPARAM(0).
pub fn begin_dismiss_with_cookie(rect: (i32, i32, i32, i32), extra: Option<(i32, i32, i32, i32)>, popup: isize, notify: isize, msg: u32, cookie: usize) {
    if SUSPENDED.load(Ordering::Acquire) {
        return;
    }
    unhook_now();

    let previous_cookie = COOKIE.swap(cookie, Ordering::AcqRel);
    let previous_popup = POPUP.load(Ordering::Acquire);
    let previous_notify = NOTIFY.load(Ordering::Acquire);
    if previous_cookie != 0 && previous_popup != 0 && previous_popup != popup && previous_notify != 0 {
        // SAFETY: Previous notification target is an opaque HWND. The posted message
        // carries only an identity and never raw pointer data.
        unsafe {
            let _ = PostMessageW(Some(HWND(previous_notify as *mut _)), MSG.load(Ordering::Acquire), WPARAM(previous_cookie), LPARAM(0));
        }
    }
    RECT[0].store(rect.0, Ordering::Relaxed);
    RECT[1].store(rect.1, Ordering::Relaxed);
    RECT[2].store(rect.2, Ordering::Relaxed);

    RECT[3].store(rect.3, Ordering::Relaxed);
    let (left, top, right, bottom) = extra.unwrap_or_default();
    for (slot, value) in EXTRA_RECT.iter().zip([left, top, right, bottom]) {
        slot.store(value, Ordering::Relaxed);
    }
    MSG.store(msg, Ordering::Release);
    NOTIFY.store(notify, Ordering::Release);
    POPUP.store(popup, Ordering::Release);
    // SAFETY: `proc` is a valid `extern "system"` callback for `WH_MOUSE_LL` with matching signature.
    if let Ok(h) = unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(proc), None, 0) } {
        HOOK.store(h.0 as isize, Ordering::Release);
    }
}

pub fn end_dismiss(popup: isize) {
    if popup == 0 {
        return;
    }
    if POPUP.compare_exchange(popup, 0, Ordering::AcqRel, Ordering::Acquire).is_ok() {
        NOTIFY.store(0, Ordering::Release);
        unhook_now();
    }
}
