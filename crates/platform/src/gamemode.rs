use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, RwLock, RwLockReadGuard};

static PAUSED: AtomicBool = AtomicBool::new(false);
static BACKGROUND: RwLock<()> = RwLock::new(());
static RESUME: (Mutex<()>, Condvar) = (Mutex::new(()), Condvar::new());

/// Establish a boundary against an in-flight download scan without blocking the UI.
pub fn try_pause_background() -> bool {
    let Ok(_exclusive) = BACKGROUND.try_write() else {
        return false;
    };
    PAUSED.store(true, Ordering::Release);
    true
}

pub fn resume_background() {
    let _lock = RESUME.0.lock().unwrap_or_else(|e| e.into_inner());
    PAUSED.store(false, Ordering::Release);
    RESUME.1.notify_all();
}

pub fn background_paused() -> bool {
    PAUSED.load(Ordering::Acquire)
}

pub(crate) fn background_section() -> Option<RwLockReadGuard<'static, ()>> {
    let guard = BACKGROUND.try_read().ok()?;
    (!background_paused()).then_some(guard)
}

pub(crate) fn wait_until_resumed() {
    if background_paused() {
        let lock = RESUME.0.lock().unwrap_or_else(|e| e.into_inner());
        let _guard = RESUME
            .1
            .wait_while(lock, |_| background_paused())
            .unwrap_or_else(|e| e.into_inner());
    }
}

pub fn enable_pausable_wmi() {
    crate::wmi_watch::enable_pause();
}

pub fn set_wmi_paused(paused: bool) {
    crate::osd::set_wmi_paused(paused);
    crate::brightness::set_wmi_paused(paused);
}

use nacre_core::gamemode::NotificationState;
use windows::Win32::UI::Shell::{
    SHQueryUserNotificationState, QUNS_ACCEPTS_NOTIFICATIONS, QUNS_APP, QUNS_BUSY,
    QUNS_NOT_PRESENT, QUNS_PRESENTATION_MODE, QUNS_QUIET_TIME, QUNS_RUNNING_D3D_FULL_SCREEN,
};

pub fn probe() -> (NotificationState, bool) {
    // SAFETY: This Shell query takes no caller-provided pointers or process handles.
    let notification = match unsafe { SHQueryUserNotificationState() }.ok() {
        Some(QUNS_ACCEPTS_NOTIFICATIONS) => NotificationState::Normal,
        Some(QUNS_RUNNING_D3D_FULL_SCREEN) => NotificationState::ExclusiveD3dFullscreen,
        Some(QUNS_BUSY) => NotificationState::Busy,
        Some(QUNS_PRESENTATION_MODE) => NotificationState::Presentation,
        Some(QUNS_NOT_PRESENT) => NotificationState::NotPresent,
        Some(QUNS_QUIET_TIME) => NotificationState::QuietTime,
        Some(QUNS_APP) => NotificationState::StoreApp,
        _ => NotificationState::Unknown,
    };
    let fullscreen = notification == NotificationState::ExclusiveD3dFullscreen
        && crate::wins::overlap::foreground_fullscreen();
    (notification, fullscreen)
}
