use nacre_core::monitor::{self, SnapMode};
use windows::Win32::Foundation::RECT;
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId, IsWindow, IsWindowVisible,
    SetWindowPos, ShowWindow, SWP_NOACTIVATE, SWP_NOOWNERZORDER, SWP_NOZORDER, SW_RESTORE,
};

/// Applies a snap rectangle to the foreground top-level window on its current monitor.
/// ARCHYT's own windows are excluded so the action cannot interfere with its recovery state.
pub fn snap_foreground(mode: SnapMode) -> bool {
    // SAFETY: GetForegroundWindow returns a borrowed live HWND or null; all later calls check it.
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.0.is_null() {
        return false;
    }
    // SAFETY: hwnd is the non-null foreground HWND returned immediately above.
    if unsafe { !IsWindow(Some(hwnd)).as_bool() || !IsWindowVisible(hwnd).as_bool() } {
        return false;
    }
    let mut pid = 0u32;
    // SAFETY: pid is writable storage and hwnd was checked as a live window.
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    if pid == std::process::id() {
        return false;
    }
    let mut rect = RECT::default();
    // SAFETY: hwnd is a live window; rect is writable storage.
    if unsafe { GetWindowRect(hwnd, &mut rect) }.is_err() {
        return false;
    }
    let center = (
        rect.left.saturating_add(rect.right) / 2,
        rect.top.saturating_add(rect.bottom) / 2,
    );
    let monitors = crate::monitor::enumerate();
    let bounds: Vec<_> = monitors.iter().map(|m| (m.rect, m.primary)).collect();
    let Some(index) = monitor::select_for_point(&bounds, center) else {
        return false;
    };
    let monitor = &monitors[index];
    let work = if monitor.work_area.is_valid() {
        monitor.work_area
    } else {
        monitor.rect
    };
    let Some(target) = monitor::snap_rect(work, mode) else {
        return false;
    };

    // SAFETY: hwnd is a live top-level window and target is a valid rectangle inside a connected
    // monitor's work area. Restoring first ensures maximized windows accept the requested bounds.
    unsafe {
        let _ = ShowWindow(hwnd, SW_RESTORE);
        SetWindowPos(
            hwnd,
            None,
            target.left,
            target.top,
            target.right - target.left,
            target.bottom - target.top,
            SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOOWNERZORDER,
        )
        .is_ok()
    }
}
