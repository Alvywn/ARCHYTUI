use nacre_core::monitor::{self, MonitorRect};
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFOEXW,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindowVisible, SetWindowPos,
    MONITORINFOF_PRIMARY, SWP_NOACTIVATE, SWP_NOOWNERZORDER, SWP_NOZORDER,
};
use windows_core::BOOL;

#[derive(Clone, Debug)]
pub struct Monitor {
    pub handle: HMONITOR,
    pub rect: MonitorRect,
    pub work_area: MonitorRect,
    pub dpi: (u32, u32),
    pub primary: bool,
    pub device_name: String,
}

fn rect(r: RECT) -> MonitorRect {
    MonitorRect {
        left: r.left,
        top: r.top,
        right: r.right,
        bottom: r.bottom,
    }
}

unsafe extern "system" fn collect(
    hmonitor: HMONITOR,
    _hdc: HDC,
    _clip: *mut RECT,
    data: LPARAM,
) -> BOOL {
    if data.0 == 0 {
        return BOOL(0);
    }

    // SAFETY: `data` points to the Vec borrowed by `monitors()` and EnumDisplayMonitors
    // invokes this callback synchronously before that borrow ends.
    let monitors = unsafe { &mut *(data.0 as *mut Vec<Monitor>) };
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;

    // SAFETY: `info` is a writable MONITORINFOEXW whose prefix matches MONITORINFO;
    // cbSize advertises the extended structure so Windows also fills szDevice.
    if !unsafe { GetMonitorInfoW(hmonitor, &mut info.monitorInfo) }.as_bool() {
        return BOOL(1);
    }

    let (mut dpi_x, mut dpi_y) = (96, 96);
    // SAFETY: both outputs are valid writable u32s and hmonitor came from EnumDisplayMonitors.
    if unsafe { GetDpiForMonitor(hmonitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) }.is_err() {
        dpi_x = 96;
        dpi_y = 96;
    }
    let device_name = String::from_utf16_lossy(
        &info.szDevice[..info
            .szDevice
            .iter()
            .position(|c| *c == 0)
            .unwrap_or(info.szDevice.len())],
    );
    monitors.push(Monitor {
        handle: hmonitor,
        rect: rect(info.monitorInfo.rcMonitor),
        work_area: rect(info.monitorInfo.rcWork),
        dpi: (dpi_x.max(1), dpi_y.max(1)),
        primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
        device_name,
    });
    BOOL(1)
}

/// Enumerates connected display monitors. DPI falls back to 96 when Windows cannot report it.
pub fn enumerate() -> Vec<Monitor> {
    let mut monitors = Vec::new();
    let data = LPARAM(&mut monitors as *mut Vec<Monitor> as isize);
    // SAFETY: the callback only borrows `monitors` synchronously for this call; no HDC or clip is needed.
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(collect), data) };
    monitors
}

pub fn primary() -> Option<Monitor> {
    enumerate().into_iter().find(|m| m.primary)
}

pub fn by_device_name(name: &str) -> Option<Monitor> {
    if name.is_empty() {
        return None;
    }
    enumerate()
        .into_iter()
        .find(|m| m.device_name.eq_ignore_ascii_case(name))
}

pub fn selected_or_primary(name: &str) -> Option<Monitor> {
    by_device_name(name).or_else(primary)
}

pub fn for_point(point: (i32, i32)) -> Option<Monitor> {
    let monitors = enumerate();
    let bounds: Vec<_> = monitors.iter().map(|m| (m.rect, m.primary)).collect();
    monitor::select_for_point(&bounds, point).and_then(|index| monitors.into_iter().nth(index))
}

struct WindowRecovery<'a> {
    pid: u32,
    monitors: &'a [Monitor],
    monitor_rects: Vec<MonitorRect>,
    moved: usize,
}

unsafe extern "system" fn recover_window(hwnd: HWND, data: LPARAM) -> BOOL {
    if data.0 == 0 {
        return BOOL(0);
    }
    // SAFETY: `data` points to WindowRecovery borrowed by recover_offscreen_windows;
    // EnumWindows calls this function synchronously before the borrow ends.
    let recovery = unsafe { &mut *(data.0 as *mut WindowRecovery<'_>) };
    // SAFETY: hwnd is a live top-level handle supplied by EnumWindows.
    let visible = unsafe { IsWindowVisible(hwnd) }.as_bool();
    // SAFETY: hwnd is a live top-level handle supplied by EnumWindows.
    let iconic = unsafe { IsIconic(hwnd) }.as_bool();
    if !visible || iconic {
        return BOOL(1);
    }

    let mut pid = 0;
    // SAFETY: a valid pointer to writable process-id storage is supplied.
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    if pid != recovery.pid {
        return BOOL(1);
    }

    let mut bounds = RECT::default();
    // SAFETY: hwnd is provided by EnumWindows and bounds is writable.
    if unsafe { GetWindowRect(hwnd, &mut bounds) }.is_err() {
        return BOOL(1);
    }
    let window = rect(bounds);
    if monitor::has_visible_area(window, &recovery.monitor_rects, 48) {
        return BOOL(1);
    }

    let Some(target) = recovery
        .monitors
        .iter()
        .find(|m| m.primary)
        .or_else(|| recovery.monitors.first())
    else {
        return BOOL(1);
    };
    let area = if target.work_area.is_valid() {
        target.work_area
    } else {
        target.rect
    };
    let Some(visible) = monitor::clamp_to_work_area(window, area) else {
        return BOOL(1);
    };
    // SAFETY: hwnd is an enumerated top-level window owned by this process; geometry is clamped
    // to a currently connected monitor, and flags preserve activation and z-order.
    if unsafe {
        SetWindowPos(
            hwnd,
            None,
            visible.left,
            visible.top,
            visible.right - visible.left,
            visible.bottom - visible.top,
            SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOOWNERZORDER,
        )
    }
    .is_ok()
    {
        recovery.moved += 1;
    }
    BOOL(1)
}

/// Moves visible ARCHYT windows back onto the primary display when no monitor has enough of them visible.
pub fn recover_offscreen_windows() -> usize {
    let monitors = enumerate();
    if monitors.is_empty() {
        return 0;
    }
    let mut recovery = WindowRecovery {
        pid: std::process::id(),
        monitors: &monitors,
        monitor_rects: monitors.iter().map(|m| m.rect).collect(),
        moved: 0,
    };
    let data = LPARAM(&mut recovery as *mut WindowRecovery<'_> as isize);
    // SAFETY: the callback uses `recovery` synchronously during EnumWindows and does not retain its pointer.
    let _ = unsafe { EnumWindows(Some(recover_window), data) };
    recovery.moved
}
