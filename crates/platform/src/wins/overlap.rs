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
use crate::monitor;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Overlap {
    pub overlapped: bool,
    pub fullscreen: bool,
}

#[derive(Clone, Debug, Default)]
pub struct WindowSnapshot {
    pub hwnd: isize,
    pub pid: u32,
    pub class: String,
    pub exe: String,
    pub rect: Option<MonitorRect>,
    pub is_zoomed: bool,
    pub is_iconic: bool,
    pub style: u32,
    pub ex_style: u32,
}

#[derive(Clone, Debug, Default)]
pub struct Diagnostic {
    pub result: Overlap,
    pub foreground: Option<WindowSnapshot>,
    pub evaluated: Option<WindowSnapshot>,
    pub source: &'static str,
    pub reason: String,
    pub classification: &'static str,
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

fn snapshot_window(h: HWND) -> Option<WindowSnapshot> {
    // SAFETY: IsWindow accepts an opaque HWND and performs no pointer dereference in this caller.
    if h.0.is_null() || !unsafe { IsWindow(Some(h)) }.as_bool() {
        return None;
    }
    let mut pid = 0u32;
    // SAFETY: `h` is checked with IsWindow immediately above; `pid` is a valid writable output.
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    let rect = frame_rect(h).map(|r| MonitorRect {
        left: r.left,
        top: r.top,
        right: r.right,
        bottom: r.bottom,
    });
    Some(WindowSnapshot {
        hwnd: h.0 as isize,
        pid,
        class: class_of(h),
        exe: crate::wins::enumerate::exe_path_of_pid(pid).unwrap_or_default(),
        rect,
        // SAFETY: these APIs accept a live HWND; a window destroyed after IsWindow yields false.
        is_zoomed: unsafe { IsZoomed(h) }.as_bool(),
        // SAFETY: same validated HWND; no pointers are passed to these query APIs.
        is_iconic: unsafe { IsIconic(h) }.as_bool(),
        // SAFETY: querying GWL_STYLE/GWL_EXSTYLE for the validated HWND requires no output pointer.
        style: unsafe { GetWindowLongW(h, GWL_STYLE) } as u32,
        // SAFETY: querying GWL_STYLE/GWL_EXSTYLE for the validated HWND requires no output pointer.
        ex_style: unsafe { GetWindowLongW(h, GWL_EXSTYLE) } as u32,
    })
}

fn eval_window_diagnostic(
    h: HWND,
    own_pid: u32,
    dock: (i32, i32, i32, i32),
    bounds: MonitorRect,
    work: MonitorRect,
) -> Option<(Overlap, WindowSnapshot, String, &'static str)> {
    // SAFETY: all handles passed to this helper originate from the foreground query or EnumWindows;
    // all output pointers below point to live local values for the duration of each Win32 call.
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
        let class = class_of(h);
        if pid == own_pid || is_shell_class(&class) {
            return None;
        }
        let ex_style = GetWindowLongW(h, GWL_EXSTYLE) as u32;
        if ex_style & WS_EX_TOOLWINDOW.0 != 0 {
            return None;
        }
        let r = frame_rect(h)?;
        let (cx, cy) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
        if !bounds.contains((cx, cy)) {
            return None;
        }
        let is_zoomed = IsZoomed(h).as_bool();
        let style = GetWindowLongW(h, GWL_STYLE) as u32;
        let has_caption = style & WS_CAPTION.0 != 0;
        let frame = MonitorRect { left: r.left, top: r.top, right: r.right, bottom: r.bottom };
        let monitor_class = nacre_core::smart_diag::classify_window(
            frame, bounds, work, is_zoomed, has_caption,
            r.bottom > dock.1 && r.top < dock.3 && r.right > dock.0 && r.left < dock.2,
        );
        let covers = r.left <= bounds.left
            && r.top <= bounds.top
            && r.right >= bounds.right
            && r.bottom >= bounds.bottom;
        let captioned_max = is_zoomed && has_caption;
        let fullscreen = covers && !captioned_max;
        let hit = r.bottom > dock.1 && r.top < dock.3 && r.right > dock.0 && r.left < dock.2;
        let result = if fullscreen || is_zoomed {
            Overlap { overlapped: true, fullscreen }
        } else {
            Overlap { overlapped: hit, fullscreen: false }
        };
        let reason = if fullscreen {
            "frame covers rcMonitor and is not a captioned maximized window".to_string()
        } else if is_zoomed {
            "IsZoomed is true".to_string()
        } else {
            format!("bar_intersection={hit}")
        };
        let classification = match monitor_class {
            nacre_core::smart_diag::WindowClass::Fullscreen => "fullscreen",
            nacre_core::smart_diag::WindowClass::CaptionedMaximized => "captioned-maximized",
            nacre_core::smart_diag::WindowClass::Maximized => "zoomed-no-caption",
            nacre_core::smart_diag::WindowClass::CustomFrameMaximized => "custom-frame-maximized-heuristic",
            nacre_core::smart_diag::WindowClass::Overlapping => "overlap",
            nacre_core::smart_diag::WindowClass::Other => "other",
        };
        let snapshot = WindowSnapshot {
            hwnd: h.0 as isize,
            pid,
            class,
            exe: crate::wins::enumerate::exe_path_of_pid(pid).unwrap_or_default(),
            rect: Some(frame),
            is_zoomed,
            is_iconic: false,
            style,
            ex_style,
        };
        Some((result, snapshot, reason, classification))
    }
}

/// Repeats the overlap selection with metadata for opt-in diagnostics only.
pub fn evaluate_on_diagnostic(
    fg: isize,
    own_pid: u32,
    dock: (i32, i32, i32, i32),
    bounds: MonitorRect,
) -> Diagnostic {
    let work = monitor::enumerate()
        .into_iter()
        .find(|m| m.rect == bounds)
        .map(|m| m.work_area)
        .unwrap_or(bounds);
    let foreground = (fg != 0).then(|| snapshot_window(HWND(fg as *mut _))).flatten();
    if fg != 0 {
        if let Some((result, evaluated, reason, classification)) =
            eval_window_diagnostic(HWND(fg as *mut _), own_pid, dock, bounds, work)
        {
            return Diagnostic { result, foreground, evaluated: Some(evaluated), source: "foreground", reason, classification };
        }
    }
    struct Ctx {
        own_pid: u32,
        dock: (i32, i32, i32, i32),
        bounds: MonitorRect,
        work: MonitorRect,
        found: Option<(Overlap, WindowSnapshot, String, &'static str)>,
    }
    unsafe extern "system" fn each(h: HWND, lp: LPARAM) -> BOOL {
        // SAFETY: EnumWindows calls this callback synchronously with a pointer to the live stack context.
        let ctx = unsafe { &mut *(lp.0 as *mut Ctx) };
        if let Some(value) = eval_window_diagnostic(h, ctx.own_pid, ctx.dock, ctx.bounds, ctx.work) {
            ctx.found = Some(value);
            return BOOL(0);
        }
        BOOL(1)
    }
    let mut ctx = Ctx { own_pid, dock, bounds, work, found: None };
    // SAFETY: callback context remains valid until EnumWindows returns; callback does not retain it.
    unsafe { let _ = EnumWindows(Some(each), LPARAM(&mut ctx as *mut Ctx as isize)); }
    match ctx.found {
        Some((result, evaluated, reason, classification)) => Diagnostic {
            result, foreground, evaluated: Some(evaluated), source: "enum-first-eligible", reason, classification,
        },
        None => Diagnostic {
            result: Overlap::default(), foreground, evaluated: None, source: "none",
            reason: "no eligible external window on this monitor".to_string(), classification: "none",
        },
    }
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


/// Geometry-only probe. Does not enumerate windows or open a process handle.
pub fn foreground_fullscreen() -> bool {
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONULL};
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

    // SAFETY: The foreground window and its monitor are borrowed handles. GetMonitorInfoW
    // receives initialized writable storage of the required size.
    let (window, bounds) = unsafe {
        let window = GetForegroundWindow();
        if window.0.is_null() {
            return false;
        }
        let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONULL);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if monitor.0.is_null() || !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return false;
        }
        let r = info.rcMonitor;
        (window, MonitorRect { left: r.left, top: r.top, right: r.right, bottom: r.bottom })
    };
    eval_window(window, std::process::id(), (0, 0, 0, 0), bounds)
        .is_some_and(|result| result.fullscreen)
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
