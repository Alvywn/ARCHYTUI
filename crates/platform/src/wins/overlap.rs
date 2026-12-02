use nacre_core::monitor::MonitorRect;
use std::ffi::c_void;
use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{
    DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindowLongW, GetWindowRect, GetWindowThreadProcessId, IsIconic,
    IsWindow, IsWindowVisible, IsZoomed, GWL_EXSTYLE, GWL_STYLE, WS_CAPTION, WS_EX_TOOLWINDOW,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Overlap {
    pub overlapped: bool,
    pub fullscreen: bool,
}

fn class_of(h: HWND) -> String {
    let mut b = [0u16; 128];
    let n = unsafe { GetClassNameW(h, &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}

fn is_shell_class(c: &str) -> bool {
    matches!(
        c,
        "Progman"
            | "WorkerW"
            | "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "Windows.UI.Core.CoreWindow"
            | "SimpleWindow"
    )
}

fn frame_rect(h: HWND) -> Option<RECT> {
    let mut r = RECT::default();
    unsafe {
        if DwmGetWindowAttribute(
            h,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut r as *mut RECT as *mut c_void,
            std::mem::size_of::<RECT>() as u32,
        )
            .is_ok()
        {
            return Some(r);
        }
        GetWindowRect(h, &mut r).ok()?;
    }
    Some(r)
}

fn eval_window(
    h: HWND,
    own_pid: u32,
    dock: (i32, i32, i32, i32),
    bounds: MonitorRect,
) -> Option<Overlap> {
    unsafe {
        if h.0.is_null()
            || !IsWindow(Some(h)).as_bool()
            || !IsWindowVisible(h).as_bool()
            || IsIconic(h).as_bool()
        {
            return None;
        }
        let mut cloaked = 0u32;
        if DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut c_void, 4)
            .is_ok()
            && cloaked != 0
        {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, Some(&mut pid));
        if pid == own_pid || is_shell_class(&class_of(h)) {
            return None;
        }
        if GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0 {
            return None;
        }
        let r = frame_rect(h)?;
        let (cx, cy) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
        if !bounds.contains((cx, cy)) {
            return None;
        }
        let covers = r.left <= bounds.left
            && r.top <= bounds.top
            && r.right >= bounds.right
            && r.bottom >= bounds.bottom;
        let captioned_max =
            IsZoomed(h).as_bool() && (GetWindowLongW(h, GWL_STYLE) as u32 & WS_CAPTION.0) != 0;
        let fullscreen = covers && !captioned_max;
        if fullscreen || IsZoomed(h).as_bool() {
            return Some(Overlap {
                overlapped: true,
                fullscreen,
            });
        }
        let hit = r.bottom > dock.1 && r.top < dock.3 && r.right > dock.0 && r.left < dock.2;
        Some(Overlap {
            overlapped: hit,
            fullscreen: false,
        })
    }
}

pub fn evaluate(
    fg: isize,
    own_pid: u32,
    dock: (i32, i32, i32, i32),
    screen: (i32, i32),
) -> Overlap {
    evaluate_on(
        fg,
        own_pid,
        dock,
        MonitorRect {
            left: 0,
            top: 0,
            right: screen.0,
            bottom: screen.1,
        },
    )
}

pub fn evaluate_on(
    fg: isize,
    own_pid: u32,
    dock: (i32, i32, i32, i32),
    bounds: MonitorRect,
) -> Overlap {
    if fg != 0 {
        if let Some(ov) = eval_window(HWND(fg as *mut _), own_pid, dock, bounds) {
            return ov;
        }
    }
    struct Ctx {
        own_pid: u32,
        dock: (i32, i32, i32, i32),
        bounds: MonitorRect,
        found: Option<Overlap>,
    }
    unsafe extern "system" fn each(h: HWND, lp: LPARAM) -> BOOL {
        let ctx = &mut *(lp.0 as *mut Ctx);
        if let Some(ov) = eval_window(h, ctx.own_pid, ctx.dock, ctx.bounds) {
            ctx.found = Some(ov);
            return BOOL(0);
        }
        BOOL(1)
    }
    let mut ctx = Ctx {
        own_pid,
        dock,
        bounds,
        found: None,
    };
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut ctx as *mut Ctx as isize));
    }
    ctx.found.unwrap_or_default()
}
