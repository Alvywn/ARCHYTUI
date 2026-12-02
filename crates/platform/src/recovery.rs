use std::path::Path;

pub const WM_MANUAL_RECOVERY: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 240;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RestoreCounts {
    pub parked: usize,
    pub opening: usize,
}

pub fn restore_files(config_dir: &Path) -> RestoreCounts {
    crate::desktopicons::set_visible(true);
    let parked = config_dir.join("parked.txt");
    let opening = config_dir.join("opening.txt");
    RestoreCounts {
        parked: if parked.exists() {
            crate::wins::park::restore_file(&parked)
        } else {
            0
        },
        opening: if opening.exists() {
            crate::wins::park::restore_file(&opening)
        } else {
            0
        },
    }
}

pub fn notify_running_app() -> bool {
    use windows::core::w;
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW};
    // SAFETY: The class name is a static, NUL-terminated string. The returned HWND is only
    // used as the destination of an asynchronous message and is not dereferenced here.
    unsafe {
        let Ok(hwnd) = FindWindowW(w!("NacreMain"), None) else {
            return false;
        };
        PostMessageW(
            Some(hwnd),
            WM_MANUAL_RECOVERY,
            Default::default(),
            Default::default(),
        )
        .is_ok()
    }
}
