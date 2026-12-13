use nacre_core::gamemode::GameHotkey;
use std::cell::{Cell, RefCell};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT,
};

struct Registration {
    hwnd: HWND,
    choice: GameHotkey,
    id: i32,
}
impl Registration {
    fn acquire(hwnd: HWND, choice: GameHotkey) -> Option<Self> {
        // The presets exclude the shortcuts reserved by Spotlight, Mission and macshortcuts.
        let (id, mods) = match choice {
            GameHotkey::CtrlShiftG => (0x474f, MOD_CONTROL | MOD_SHIFT),
            GameHotkey::CtrlAltG => (0x4750, MOD_CONTROL | MOD_ALT),
            GameHotkey::Off => return None,
        };
        // SAFETY: The main HWND belongs to this thread. Windows arbitrates conflicts atomically.
        unsafe { RegisterHotKey(Some(hwnd), id, mods | MOD_NOREPEAT, u32::from(b'G')) }.ok()?;
        Some(Self { hwnd, choice, id })
    }
}
impl Drop for Registration {
    fn drop(&mut self) {
        // SAFETY: This guard owns this successful registration and its unique window/id pair.
        unsafe {
            let _ = UnregisterHotKey(Some(self.hwnd), self.id);
        }
    }
}
thread_local! {
    static KEY:RefCell<Option<Registration>>=const{RefCell::new(None)};
    static CONFLICT:Cell<bool>=const{Cell::new(false)};
}
pub fn hotkey_conflict() -> bool {
    CONFLICT.get()
}
pub fn owns_hotkey(id: usize) -> bool {
    KEY.with(|k| k.borrow().as_ref().is_some_and(|r| r.id as usize == id))
}
fn apply(hwnd: HWND, choice: GameHotkey) -> bool {
    if choice == GameHotkey::Off {
        shutdown();
        return true;
    }
    if KEY.with(|k| k.borrow().as_ref().is_some_and(|r| r.choice == choice)) {
        CONFLICT.set(false);
        return true;
    }
    let next = Registration::acquire(hwnd, choice);
    CONFLICT.set(next.is_none());
    if next.is_none() {
        return false;
    }
    KEY.with(|k| *k.borrow_mut() = next);
    true
}
pub(super) fn initialize(hwnd: HWND) {
    apply(hwnd, crate::prefs::get().game_hotkey);
}
pub fn select_hotkey(choice: GameHotkey) {
    if super::enabled() {
        let Some(hwnd) = crate::mainwin::handle() else {
            return;
        };
        if !apply(hwnd, choice) {
            crate::mainwin::update_game_tip();
            return;
        }
    }
    crate::prefs::update(|s| s.game_hotkey = choice);
    crate::mainwin::update_game_tip();
}
pub(super) fn shutdown() {
    KEY.with(|k| k.borrow_mut().take());
    CONFLICT.set(false);
}
