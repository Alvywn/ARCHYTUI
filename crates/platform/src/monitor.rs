use nacre_core::monitor::{self, MonitorRect};
use windows::Win32::Foundation::{LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFOEXW,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::MONITORINFOF_PRIMARY;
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

pub fn for_point(point: (i32, i32)) -> Option<Monitor> {
    let monitors = enumerate();
    let bounds: Vec<_> = monitors.iter().map(|m| (m.rect, m.primary)).collect();
    monitor::select_for_point(&bounds, point).and_then(|index| monitors.into_iter().nth(index))
}
