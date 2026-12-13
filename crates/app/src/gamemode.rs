use nacre_core::gamemode::{GameMode, Input, NotificationState, Override, State};
use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;
use windows::core::{w, BOOL};
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const TIMER: usize = 0x474D;
const SAMPLE_MS: u32 = 1_000;
static ACTIVE: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy)]
struct Component {
    name: &'static str,
    pause: fn(),
    resume: fn(),
}

struct Controller {
    hwnd: HWND,
    start: Instant,
    mode: GameMode,
    override_mode: Override,
    automatic: bool,
}

thread_local! {
    static CONTROLLER: RefCell<Option<Controller>> = const { RefCell::new(None) };

    static COMPONENTS: RefCell<Vec<Component>> = const { RefCell::new(Vec::new()) };
    static DEMO: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
}

pub fn is_active() -> bool {
    ACTIVE.load(Ordering::Acquire)
}

pub fn enabled() -> bool {
    CONTROLLER.with(|controller| controller.borrow().is_some())
}

/// Register on the UI thread. Each name has one owner and can be registered more than once.
pub fn register(name: &'static str, pause: fn(), resume: fn()) {
    let added = COMPONENTS.with(|components| {
        let mut list = components.borrow_mut();
        if list.iter().any(|component| component.name == name) {
            return false;
        }
        list.push(Component {
            name,
            pause,
            resume,
        });
        true
    });
    if added && is_active() {
        pause();
    }
}

pub fn register_demo(hwnd: HWND) {
    DEMO.set(hwnd);
    register(
        "demo",
        || hide(DEMO.get()),
        || {
            // SAFETY: DEMO is the live, UI-thread-owned ARCHYT demo window.
            unsafe {
                let _ = ShowWindow(DEMO.get(), SW_SHOWNOACTIVATE);
            }
        },
    );
}

pub fn init(hwnd: HWND, automatic: bool) {
    if enabled() {
        return;
    }
    if automatic {
        // SAFETY: hwnd is the live main window and dispatches this dedicated timer.
        if unsafe { SetTimer(Some(hwnd), TIMER, SAMPLE_MS, None) } == 0 {
            nacre_platform::log::line("game", "cannot schedule game mode detection");
            return;
        }
    }
    CONTROLLER.with(|controller| {
        *controller.borrow_mut() = Some(Controller {
            hwnd,
            start: Instant::now(),
            mode: GameMode::default(),
            override_mode: if automatic {
                Override::Auto
            } else {
                Override::ForceOff
            },
            automatic,
        });
    });
    evaluate();
}

pub fn toggle() {
    CONTROLLER.with(|controller| {
        if let Some(controller) = controller.borrow_mut().as_mut() {
            controller.override_mode = if is_active() {
                Override::ForceOff
            } else {
                Override::ForceOn
            };
        }
    });
    evaluate();
}

pub fn use_auto() {
    CONTROLLER.with(|controller| {
        if let Some(controller) = controller.borrow_mut().as_mut().filter(|c| c.automatic) {
            controller.override_mode = Override::Auto;
        }
    });
    evaluate();
}

pub fn automatic_enabled() -> bool {
    CONTROLLER.with(|controller| controller.borrow().as_ref().is_some_and(|c| c.automatic))
}

pub fn reset_observations() {
    CONTROLLER.with(|controller| {
        if let Some(controller) = controller.borrow_mut().as_mut() {
            controller.mode.reset_observations();
        }
    });
}

pub fn evaluate() {
    let desired = CONTROLLER.with(|controller| {
        let mut controller = controller.borrow_mut();
        let controller = controller.as_mut()?;
        let (notification, foreground_fullscreen) = if controller.override_mode == Override::Auto {
            nacre_platform::gamemode::probe()
        } else {
            (NotificationState::Unknown, false)
        };

        if !is_active()
            && (controller.override_mode == Override::ForceOn || foreground_fullscreen)
            && !can_pause()
        {
            controller.mode.reset_observations();
            return None;
        }
        Some(
            controller
                .mode
                .evaluate(Input {
                    notification,
                    foreground_fullscreen,
                    override_mode: controller.override_mode,
                    now: controller.start.elapsed(),
                })
                .state,
        )
    });
    match desired {
        Some(State::Active) if !is_active() => {
            if nacre_platform::gamemode::try_pause_background() {
                set_active(true);
            } else {
                CONTROLLER.with(|slot| {
                    if let Some(controller) = slot.borrow_mut().as_mut() {
                        controller.mode = GameMode::default();
                    }
                });
            }
        }
        Some(State::Inactive) if is_active() => {
            nacre_platform::gamemode::resume_background();
            set_active(false);
        }
        _ => {}
    }
}

fn can_pause() -> bool {
    // SAFETY: GetCapture reads the UI thread's capture state and takes no parameters.
    let captured = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetCapture() };

    // SAFETY: Both calls query window metadata, using no process handle.
    let archyt_active = unsafe {
        let foreground = GetForegroundWindow();
        let mut pid = 0;
        GetWindowThreadProcessId(foreground, Some(&mut pid));
        pid == std::process::id()
    };
    captured.0.is_null()
        && !archyt_active
        && !crate::mainwin::game_busy()
        && !crate::stage::game_busy()
        && !crate::fx::game_busy()
        && !crate::updates::game_busy()
        && !crate::notch::game_busy()
        && !crate::widgets::game_busy()
        && !crate::controlcenter::game_busy()
        && !has_visible_dialog()
}

fn has_visible_dialog() -> bool {
    unsafe extern "system" fn check(hwnd: HWND, result: LPARAM) -> BOOL {
        // SAFETY: EnumThreadWindows passes a window of the calling UI thread and a pointer
        // to the live bool on the caller's stack. The class buffer is writable.
        unsafe {
            let mut class = [0u16; 64];
            if IsWindowVisible(hwnd).as_bool() && GetClassNameW(hwnd, &mut class) > 0 {
                let end = class.iter().position(|&ch| ch == 0).unwrap_or(class.len());
                let name = &class[..end];
                if [
                    w!("ArchytSettings"),
                    w!("ArchytLocalWidgetEditor"),
                    w!("#32770"),
                ]
                .iter()
                .any(|class| class.as_wide() == name)
                {
                    *(result.0 as *mut bool) = true;
                    return BOOL(0);
                }
            }
            BOOL(1)
        }
    }
    let mut found = false;
    // SAFETY: Enumeration is synchronous and limited to this UI thread's windows.
    unsafe {
        let _ = EnumThreadWindows(
            GetCurrentThreadId(),
            Some(check),
            LPARAM(&mut found as *mut bool as isize),
        );
    }
    found
}

fn set_active(active: bool) {
    if ACTIVE.swap(active, Ordering::AcqRel) == active {
        return;
    }
    let components = COMPONENTS.with(|components| components.borrow().clone());
    if active {
        for component in components {
            (component.pause)();
        }
    } else {
        for component in components.into_iter().rev() {
            (component.resume)();
        }
    }
}

pub fn request_exit_on_panic() {
    if !is_active() {
        return;
    }
    crate::mainwin::request_close();
}

pub fn shutdown() {
    let controller = CONTROLLER.with(|controller| controller.borrow_mut().take());
    if let Some(controller) = controller {
        // SAFETY: This timer belongs to the controller's main window on the current UI thread.
        unsafe {
            let _ = KillTimer(Some(controller.hwnd), TIMER);
        }
    }
    // Don't run resume callbacks during shutdown. Owners still perform their normal cleanup.
}

pub fn suppress_message(message: &MSG, main: HWND) -> bool {
    is_active()
        && message.hwnd != main
        && (message.message >= WM_APP
            || matches!(
                message.message,
                WM_TIMER | WM_HOTKEY | WM_SETTINGCHANGE | WM_DISPLAYCHANGE | WM_DPICHANGED | 0x02A1
                    ..=0x02A3
            )
            || (WM_KEYFIRST..=WM_KEYLAST).contains(&message.message)
            || (WM_MOUSEFIRST..=WM_MOUSELAST).contains(&message.message))
        && is_archyt_window(message.hwnd)
}

fn is_archyt_window(hwnd: HWND) -> bool {
    let mut class = [0; 64];
    // SAFETY: The copied MSG has an opaque HWND and the class buffer is writable.
    let count = unsafe { GetClassNameW(hwnd, &mut class) };

    count > 0
        && [b"Archyt".as_slice(), b"Nacre".as_slice()]
            .iter()
            .any(|prefix| {
                class
                    .iter()
                    .zip(*prefix)
                    .all(|(&wide, &ascii)| wide == u16::from(ascii))
            })
}

/// Hide a window owned by this component without activating any other window explicitly.
pub fn hide(hwnd: HWND) {
    // SAFETY: hwnd is a borrowed HWND of an ARCHYT window owned by the UI thread.
    unsafe {
        let _ = ShowWindow(hwnd, SW_HIDE);
    }
}

pub fn timers(hwnd: HWND, ids: &[usize]) {
    // SAFETY: these ids belong to the supplied ARCHYT window on the current UI thread.
    unsafe {
        for &id in ids {
            let _ = KillTimer(Some(hwnd), id);
        }
    }
}

pub fn arm(hwnd: HWND, id: usize, interval_ms: u32) {
    // SAFETY: this ARCHYT window handles its own timers through WM_TIMER.
    unsafe {
        let _ = SetTimer(Some(hwnd), id, interval_ms, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    thread_local! {
        static ORDER: Cell<u32> = const { Cell::new(0) };
    }

    fn record(digit: u32) {
        ORDER.with(|order| order.set(order.get() * 10 + digit));
    }

    #[test]
    fn registry_pauses_in_order_resumes_in_reverse_and_ignores_duplicates() {
        register("first", || record(1), || record(4));
        register("first", || record(9), || record(9));
        set_active(true);
        set_active(true);
        register("late", || record(2), || record(3));
        set_active(false);
        set_active(false);
        assert_eq!(ORDER.with(Cell::get), 1234);
    }
}
