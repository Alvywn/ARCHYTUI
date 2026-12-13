use nacre_platform::tray::{self, TrayApp, WindowChoice};
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};

pub const TIMER_BASE: usize = 0x10000;
const VERIFY_ACTIVATION_MS: u32 = 400;
const VERIFY_FALLBACK_MS: u32 = 1500;

static NEXT_TIMER: AtomicUsize = AtomicUsize::new(TIMER_BASE);
static PENDING: OnceLock<Mutex<HashMap<usize, PendingOpen>>> = OnceLock::new();

#[derive(Clone, Copy)]
enum Phase {
    AfterActivation { activate_return: bool, hwnd: isize },
    AfterFallback,
}

struct PendingOpen {
    app: TrayApp,
    pids: Vec<u32>,
    phase: Phase,
}

fn pending() -> &'static Mutex<HashMap<usize, PendingOpen>> {
    PENDING.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn owns_timer(timer_id: usize) -> bool {
    pending()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .contains_key(&timer_id)
}

fn state_fields(pids: &[u32]) -> String {
    match tray::app_window_snapshot(pids) {
        Some(window) => format!(
            "state_hwnd={:#x} state_pid={} visible={} minimized={} cloaked={} offscreen={}",
            window.hwnd,
            window.pid,
            window.visible,
            window.minimized,
            window.cloaked,
            window.offscreen
        ),
        None => "state=none".into(),
    }
}

fn schedule(hwnd: HWND, pending_open: PendingOpen, delay_ms: u32) -> bool {
    let timer_id = NEXT_TIMER.fetch_add(1, Ordering::Relaxed);
    {
        let mut timers = pending()
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        timers.insert(timer_id, pending_open);
    }
    // SAFETY: `hwnd` is ARCHYT's live main window, and the timer is handled by its window procedure.
    let result = unsafe { SetTimer(Some(hwnd), timer_id, delay_ms, None) };
    if result == 0 {
        let _ = pending()
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .remove(&timer_id);
        nacre_platform::log::tray_line(&format!(
            "timer_set_failed timer={timer_id} delay_ms={delay_ms}"
        ));
        return false;
    }
    true
}

fn start_timer_or_log(hwnd: HWND, pending_open: PendingOpen, delay_ms: u32) {
    let app_name = pending_open.app.name.clone();
    let phase = match pending_open.phase {
        Phase::AfterActivation { .. } => "activation",
        Phase::AfterFallback => "fallback",
    };
    if schedule(hwnd, pending_open, delay_ms) {
        nacre_platform::log::tray_line(&format!(
            "verify_scheduled app={app_name:?} phase={phase} delay_ms={delay_ms}"
        ));
    }
}

fn begin_fallback(hwnd: HWND, app: TrayApp, pids: Vec<u32>, reason: &str) {
    if !nacre_core::tray::fallback_needed(false, false) {
        return;
    }
    nacre_platform::log::tray_line(&format!(
        "fallback_start app={:?} exe={:?} reason={reason} attempts=1",
        app.name, app.exe
    ));
    tray::launch_app(&app);
    let pending_open = PendingOpen {
        app,
        pids,
        phase: Phase::AfterFallback,
    };
    start_timer_or_log(hwnd, pending_open, VERIFY_FALLBACK_MS);
}


pub fn pause_for_game() {
    if let Some(hwnd) = crate::mainwin::handle() {
        let handles: Vec<_> = pending().lock().unwrap_or_else(|e| e.into_inner())
            .drain().map(|(id, _)| id).collect();
        crate::gamemode::timers(hwnd, &handles);
    }
}

pub fn open_or_focus(app: &TrayApp) {
    if crate::gamemode::is_active() { return; }
    let Some(hwnd) = crate::mainwin::handle() else {
        nacre_platform::log::tray_line("open_aborted reason=main_window_unavailable");
        return;
    };
    let choice: Option<WindowChoice> = tray::choose_app_window(app);
    let Some(choice) = choice else {
        begin_fallback(
            hwnd,
            app.clone(),
            app.pids.clone(),
            "no_eligible_target_or_descendant_window",
        );
        return;
    };

    let activated = tray::activate_window(choice.candidate.hwnd);
    nacre_platform::log::tray_line(&format!(
        "activate app={:?} source={} hwnd={:#x} pid={} activate_return={} {}",
        app.name,
        choice.source,
        choice.candidate.hwnd,
        choice.candidate.pid,
        activated,
        state_fields(&choice.pids),
    ));
    let pending_open = PendingOpen {
        app: app.clone(),
        pids: choice.pids,
        phase: Phase::AfterActivation {
            activate_return: activated,
            hwnd: choice.candidate.hwnd,
        },
    };
    start_timer_or_log(hwnd, pending_open, VERIFY_ACTIVATION_MS);
}

pub fn on_timer(hwnd: HWND, timer_id: usize) {
    let Some(pending_open) = pending()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .remove(&timer_id)
    else {
        return;
    };
    // SAFETY: This is the live main window handling its own timer message.
    unsafe {
        let _ = KillTimer(Some(hwnd), timer_id);
    }

    let visible = tray::has_visible_app_window(&pending_open.pids);
    let state = state_fields(&pending_open.pids);
    match pending_open.phase {
        Phase::AfterActivation {
            activate_return,
            hwnd: selected,
        } => {
            nacre_platform::log::tray_line(&format!(
                "verify app={:?} phase=activation selected={selected:#x} activate_return={activate_return} visible_app_window={visible} {state}",
                pending_open.app.name
            ));
            if nacre_core::tray::fallback_needed(visible, false) {
                begin_fallback(
                    hwnd,
                    pending_open.app,
                    pending_open.pids,
                    "activation_not_visible_after_400ms",
                );
            }
        }
        Phase::AfterFallback => {
            let fallback_again = nacre_core::tray::fallback_needed(visible, true);
            nacre_platform::log::tray_line(&format!(
                "verify app={:?} phase=fallback visible_app_window={visible} retry_allowed={fallback_again} {state}",
                pending_open.app.name
            ));
        }
    }
}
