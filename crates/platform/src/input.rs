use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, IsWindow, IsWindowVisible, PostMessageW, SetWindowsHookExW, UnhookWindowsHookEx, HHOOK,
    MSLLHOOKSTRUCT, WH_MOUSE_LL, WM_LBUTTONDOWN, WM_MBUTTONDOWN, WM_RBUTTONDOWN, WM_XBUTTONDOWN,
};

static HOOK: AtomicIsize = AtomicIsize::new(0);
static TARGET: AtomicIsize = AtomicIsize::new(0);
static MSG: AtomicU32 = AtomicU32::new(0);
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
            let target = TARGET.load(Ordering::Acquire);
            let target_hwnd = HWND(target as *mut _);
            // SAFETY: `IsWindow` and `IsWindowVisible` accept any HWND value safely and return
            // FALSE if the handle is invalid or already destroyed.
            if target == 0 || !IsWindow(Some(target_hwnd)).as_bool() || !IsWindowVisible(target_hwnd).as_bool() {
                TARGET.store(0, Ordering::Release);
                unhook_now();
                return CallNextHookEx(None, code, wp, lp);
            }
            // SAFETY: Per Win32 `LowLevelMouseProc` contract, when `code >= 0`, `lp` points to a
            // valid `MSLLHOOKSTRUCT` for the duration of the callback.
            let pt = (*(lp.0 as *const MSLLHOOKSTRUCT)).pt;
            let (l, t, r, b) = (
                RECT[0].load(Ordering::Relaxed),
                RECT[1].load(Ordering::Relaxed),
                RECT[2].load(Ordering::Relaxed),
                RECT[3].load(Ordering::Relaxed),
            );
            let inside = pt.x >= l && pt.x < r && pt.y >= t && pt.y < b;
            if !inside {
                let packed = ((pt.y as i16 as u16 as u32) << 16) | (pt.x as i16 as u16 as u32);
                let _ = PostMessageW(Some(target_hwnd), MSG.load(Ordering::Acquire), WPARAM(0), LPARAM(packed as isize));
                return LRESULT(1);
            }
        }
    }
    CallNextHookEx(None, code, wp, lp)
}

pub fn begin_dismiss(rect: (i32, i32, i32, i32), target: isize, msg: u32) {
    unhook_now();
    RECT[0].store(rect.0, Ordering::Relaxed);
    RECT[1].store(rect.1, Ordering::Relaxed);
    RECT[2].store(rect.2, Ordering::Relaxed);
    RECT[3].store(rect.3, Ordering::Relaxed);
    MSG.store(msg, Ordering::Release);
    TARGET.store(target, Ordering::Release);
    // SAFETY: `proc` is a valid `extern "system"` callback for `WH_MOUSE_LL` with matching signature.
    if let Ok(h) = unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(proc), None, 0) } {
        HOOK.store(h.0 as isize, Ordering::Release);
    }
}

pub fn end_dismiss(owner: isize) {
    if owner == 0 {
        return;
    }
    if TARGET.compare_exchange(owner, 0, Ordering::AcqRel, Ordering::Acquire).is_ok() {
        unhook_now();
    }
}
