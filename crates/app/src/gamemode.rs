pub(crate) mod diagnostics;
mod hotkey;
pub(crate) mod rules;
pub use hotkey::{hotkey_conflict, owns_hotkey, select_hotkey};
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
    waiting: Option<&'static str>,
    retry: Option<RetryTimer>,
    rules: nacre_core::gamemode::rules::Rules,
}

struct RetryTimer(HWND);

impl RetryTimer {
    fn sync(slot: &mut Option<Self>, hwnd: HWND, waiting: bool) {
        if !waiting {
            *slot = None;
        } else if slot.is_none() {
            // SAFETY: The main window owns this dedicated timer on the UI thread.
            if unsafe { SetTimer(Some(hwnd), RETRY_TIMER, SAMPLE_MS, None) } != 0 {
                *slot = Some(Self(hwnd));
            }
        }
    }
}
impl Drop for RetryTimer {
    fn drop(&mut self) {
        // SAFETY: This guard owns the successful registration and is dropped on the same thread.
        unsafe {
            let _ = KillTimer(Some(self.0), RETRY_TIMER);
        }
    }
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
        diagnostics::line(|| format!("paused={name}"));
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
            waiting: None,
            retry: None,
            rules: rules::load().unwrap_or_default(),
        });
    });
    hotkey::initialize(hwnd);
    crate::mainwin::update_game_tip();
    evaluate();
}

pub const WM_TOGGLE: u32 = WM_APP + 242;
pub const RETRY_TIMER: usize = TIMER + 1;

pub fn request_toggle() {
    if let Some(hwnd) = crate::mainwin::handle() {
        // SAFETY: Post only an integer command to our main window after the tile callback returns.
        unsafe {
            let _ = PostMessageW(
                Some(hwnd),
                WM_TOGGLE,
                Default::default(),
                Default::default(),
            );
        }
    }
}

pub fn status_text() -> String {
    CONTROLLER.with(|slot| {
        let controller = slot.borrow();
        let Some(c) = controller.as_ref() else {
            return crate::prefs::tr("Nonaktif (lihat Pengaturan)").into();
        };
        if let Some(reason) = c.waiting {
            return format!(
                "{} · {}",
                crate::prefs::tr("Menunggu"),
                crate::prefs::tr(reason)
            );
        }
        crate::prefs::tr(if is_active() { "Aktif" } else { "Nonaktif" }).into()
    })
}

pub fn toggle() {
    CONTROLLER.with(|controller| {
        if let Some(controller) = controller.borrow_mut().as_mut() {
            controller.override_mode =
                nacre_core::gamemode::manual_toggle(is_active(), controller.waiting.is_some());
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

pub fn timer_live(id: usize) -> bool {
    CONTROLLER.with(|slot| {
        slot.borrow().as_ref().is_some_and(|c| match id {
            TIMER => c.automatic,
            RETRY_TIMER => c.retry.is_some(),
            _ => false,
        })
    })
}

pub fn reset_observations() {
    CONTROLLER.with(|controller| {
        if let Some(controller) = controller.borrow_mut().as_mut() {
            controller.mode.reset_observations();
        }
    });
}

pub fn evaluate() {
    let before = (is_active(), wait_reason());
    let mut identity = None;
    let desired = CONTROLLER.with(|controller| {
        let mut controller = controller.borrow_mut();
        let controller = controller.as_mut()?;
        let (notification, foreground_fullscreen) = if controller.override_mode == Override::Auto {
            nacre_platform::gamemode::probe()
        } else {
            (NotificationState::Unknown, false)
        };

        if controller.override_mode == Override::Auto && !controller.rules.items().is_empty() {
            identity = nacre_platform::gamemode::foreground_identity();
        }
        let window_match = identity.as_ref().is_some_and(|(class, title)| {
            controller
                .rules
                .items()
                .iter()
                .any(|r| r.matches(class, title, false))
        });
        controller.waiting = None;
        if !is_active()
            && (controller.override_mode == Override::ForceOn
                || foreground_fullscreen
                || window_match)
        {
            if let Some(reason) = pause_blocker() {
                controller.waiting = Some(reason);
                controller.mode.reset_observations();
                return None;
            }
        }
        Some(controller.mode.evaluate(Input {
            notification,
            foreground_fullscreen,
            window_match,
            override_mode: controller.override_mode,
            now: controller.start.elapsed(),
        }))
    });
    match desired {
        Some(decision) if decision.state == State::Active && !is_active() => {
            if nacre_platform::gamemode::try_pause_background() {
                diagnostics::transition(decision, identity.as_ref());
                rules::cancel_pending();
                set_active(true);
            } else {
                CONTROLLER.with(|slot| {
                    if let Some(controller) = slot.borrow_mut().as_mut() {
                        controller.mode = GameMode::default();
                        controller.waiting = Some("Pekerjaan latar");
                    }
                });
            }
        }
        Some(decision) if decision.state == State::Inactive && is_active() => {
            diagnostics::transition(decision, identity.as_ref());
            nacre_platform::gamemode::resume_background();
            set_active(false);
        }
        _ => {}
    }
    CONTROLLER.with(|slot| {
        if let Some(c) = slot.borrow_mut().as_mut() {
            let need = !is_active() && c.waiting.is_some() && !c.automatic;
            RetryTimer::sync(&mut c.retry, c.hwnd, need);
        }
    });
    let waiting = wait_reason();
    if before.1 != waiting {
        if let Some(reason) = waiting {
            diagnostics::line(|| format!("waiting={reason}"));
        } else {
            diagnostics::line(|| "waiting cleared".into());
        }
    }
    if before != (is_active(), waiting) {
        crate::mainwin::update_game_tip();
        crate::controlcenter::update_game_status();
    }
}

fn wait_reason() -> Option<&'static str> {
    CONTROLLER.with(|slot| slot.borrow().as_ref().and_then(|c| c.waiting))
}

fn pause_blocker() -> Option<&'static str> {
    // SAFETY: GetCapture reads the UI thread's capture state and takes no parameters.
    let captured = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetCapture() };

    // SAFETY: Both calls query window metadata, using no process handle.
    let archyt_active = unsafe {
        let foreground = GetForegroundWindow();
        let mut pid = 0;
        GetWindowThreadProcessId(foreground, Some(&mut pid));
        pid == std::process::id()
    };
    if !captured.0.is_null() {
        Some("Interaksi mouse")
    } else if crate::stage::game_busy() || crate::fx::game_busy() {
        Some("Transisi jendela")
    } else if crate::updates::game_busy() {
        Some("Pembaruan")
    } else if crate::notch::game_busy() {
        Some("Visor sibuk")
    } else if archyt_active
        || crate::mainwin::game_busy()
        || crate::widgets::game_busy()
        || crate::controlcenter::game_busy()
        || has_visible_dialog()
    {
        Some("Interaksi ARCHYT")
    } else {
        None
    }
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
            diagnostics::line(|| format!("paused={}", component.name));
        }
    } else {
        for component in components.into_iter().rev() {
            (component.resume)();
            diagnostics::line(|| format!("resumed={}", component.name));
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
    rules::cancel_pending();
    hotkey::shutdown();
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
    fn retry_timer_is_released_on_cancel_and_owner_drop() {
        // SAFETY: Create a message-only test window on this thread, destroyed after all timers.
        let hwnd = unsafe {
            CreateWindowExW(
                Default::default(),
                w!("STATIC"),
                w!(""),
                Default::default(),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                None,
                None,
            )
        }
        .unwrap();
        let mut timer = None;
        for _ in 0..2 {
            RetryTimer::sync(&mut timer, hwnd, true);
            assert!(timer.is_some());
            RetryTimer::sync(&mut timer, hwnd, false);
            // SAFETY: Verify the dedicated timer was already removed from the owned test HWND.
            assert!(unsafe { KillTimer(Some(hwnd), RETRY_TIMER) }.is_err());
        }
        RetryTimer::sync(&mut timer, hwnd, true);
        drop(timer);
        // SAFETY: The registration guard is gone, and this thread still owns the test HWND.
        unsafe {
            assert!(KillTimer(Some(hwnd), RETRY_TIMER).is_err());
            DestroyWindow(hwnd).unwrap();
        }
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
