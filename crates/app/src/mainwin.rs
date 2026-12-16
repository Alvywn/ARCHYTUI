use crate::{paths, single_instance};
use nacre_platform::shell::taskbar;
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::*;

pub const WM_TRAY: u32 = WM_APP + 1;
const ID_TOGGLE_TASKBAR: usize = 1;
pub const ID_QUIT: usize = 2;
const WM_POWERBROADCAST: u32 = 0x0218;
const TIMER_EXIT: usize = 1;
const TIMER_MONITOR_RECONCILE: usize = 2;
const WM_MONITOR_RECONCILE: u32 = WM_APP + 241;


static MONITOR_PENDING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static PREFS_PENDING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static TRAY_MENU_OPEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn game_busy() -> bool {
    TRAY_MENU_OPEN.load(Ordering::Relaxed)
}

pub fn resume_after_game() {
    if let Some(hwnd) = handle() {
        if MONITOR_PENDING.swap(false, Ordering::Relaxed) {
            debounce_monitor_reconcile(hwnd);
        }
    }
    if PREFS_PENDING.swap(false, Ordering::Relaxed) {
        crate::prefs::broadcast();
    }
}

static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);
static MAIN_HWND: AtomicIsize = AtomicIsize::new(0);

pub fn handle() -> Option<HWND> {
    let raw = MAIN_HWND.load(Ordering::Relaxed);
    (raw != 0).then_some(HWND(raw as *mut _))
}


pub fn request_close() {
    if let Some(hwnd) = handle() {
        // SAFETY: The destination is the live main HWND if it still exists. WM_CLOSE carries no pointers.
        unsafe { let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)); }
    }
}

pub fn create() -> windows::core::Result<HWND> {
    unsafe {
        let hi = GetModuleHandleW(None)?.into();
        let class = w!("NacreMain");
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: hi,
            lpszClassName: class,
            ..Default::default()
        });
        TASKBAR_CREATED.store(
            RegisterWindowMessageW(w!("TaskbarCreated")),
            Ordering::Relaxed,
        );
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class,
            w!("ARCHYT"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(hi),
            None,
        )?;
        MAIN_HWND.store(hwnd.0 as isize, Ordering::Relaxed);
        Ok(hwnd)
    }
}

pub fn notify_monitor_change() {
    let raw = MAIN_HWND.load(Ordering::Relaxed);
    if raw == 0 {
        return;
    }
    // SAFETY: MAIN_HWND is set by create() and cleared when its window is destroyed.
    unsafe {
        let _ = PostMessageW(
            Some(HWND(raw as *mut _)),
            WM_MONITOR_RECONCILE,
            WPARAM(0),
            LPARAM(0),
        );
    }
}

fn debounce_monitor_reconcile(hwnd: HWND) {

    if crate::gamemode::is_active() {
        MONITOR_PENDING.store(true, Ordering::Relaxed);
        return;
    }
    // SAFETY: hwnd is the live main window currently handling a Windows message.
    unsafe {
        let _ = SetTimer(Some(hwnd), TIMER_MONITOR_RECONCILE, 750, None);
    }
}

fn reconcile_monitors() {
    let monitors = nacre_platform::monitor::enumerate();
    if monitors.is_empty() {
        nacre_platform::log::line("monitor", "enumerasi kosong; lewati pemulihan posisi");
        return;
    }
    let moved = nacre_platform::monitor::recover_offscreen_windows();
    crate::widgets::monitor_configuration_changed();
    crate::desktop_tiles::reconcile();
    crate::stage::monitor_configuration_changed();
    crate::mission::close();
    crate::hotcorners::raise();
    crate::dock::request_appbar_resync();
    if taskbar::is_hidden() {
        taskbar::reassert();
    }
    nacre_platform::log::line(
        "monitor",
        &format!(
            "konfigurasi stabil: {} layar, {} jendela dipulihkan",
            monitors.len(),
            moved
        ),
    );
}

pub fn set_exit_timer(hwnd: HWND, seconds: u32) {
    unsafe {
        SetTimer(Some(hwnd), TIMER_EXIT, seconds * 1000, None);
    }
}

fn tray_icon() -> HICON {
    unsafe {
        let hi = GetModuleHandleW(None).map(|h| HINSTANCE(h.0)).ok();
        let (cx, cy) = (GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON));
        match LoadImageW(hi, PCWSTR(1 as *const u16), IMAGE_ICON, cx, cy, LR_SHARED) {
            Ok(h) if !h.is_invalid() => HICON(h.0),
            _ => LoadIconW(None, IDI_APPLICATION).unwrap_or_default(),
        }
    }
}

fn tray_data(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: WM_TRAY,
        hIcon: tray_icon(),
        ..Default::default()
    };
    let tip=if crate::gamemode::enabled() {
        let mut tip=format!("ARCHYT · {} · {}",crate::prefs::tr("Mode Game"),crate::gamemode::status_text());
        if crate::gamemode::hotkey_conflict(){tip.push_str(" · ");tip.push_str(crate::prefs::tr("Hotkey sedang dipakai. Pilih kombinasi lain."));}
        tip
    } else {"ARCHYT".into()};
    for (i, c) in tip.encode_utf16().take(nid.szTip.len()-1).enumerate() {
        nid.szTip[i] = c;
    }
    nid
}

pub fn add_tray(hwnd: HWND) {
    let nid = tray_data(hwnd);
    unsafe {
        let _ = Shell_NotifyIconW(NIM_ADD, &nid);
    }
}

pub fn update_game_tip() {
    if let Some(hwnd)=handle() {
        let mut nid=tray_data(hwnd);
        nid.uFlags=NIF_TIP;
        // SAFETY: Update only the tooltip for our tray icon using a live stack structure.
        unsafe {let _=Shell_NotifyIconW(NIM_MODIFY,&nid);}
    }
}

fn remove_tray(hwnd: HWND) {
    let nid = tray_data(hwnd);
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}

pub static TAKEOVER_ALLOWED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

pub fn apply_autostart() {
    use nacre_platform::startup;
    let want = crate::prefs::get().autostart;
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let cur = startup::current();
    let ok = match (want, &cur) {
        (true, Some(c)) if *c == startup::command_for(&exe) => return,
        (false, None) => return,
        _ => startup::set(want, &exe),
    };
    nacre_platform::log::line("startup", &format!("autostart={want} hasil={ok:?}"));
}

pub fn set_taskbar_hidden(on: bool) {
    if on {
        if let Err(e) = taskbar::hide(&paths::marker(), &paths::guard_exe()) {
            nacre_platform::log::line("taskbar", &format!("hide gagal: {e}"));
        }
    } else {
        taskbar::restore();
    }
    crate::dock::request_appbar_resync();
}

fn show_menu(hwnd: HWND) {
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let check = if taskbar::is_hidden() {
            MF_CHECKED
        } else {
            MF_UNCHECKED
        };
        let _ = AppendMenuW(
            menu,
            MF_STRING | check,
            ID_TOGGLE_TASKBAR,
            w!("Sembunyikan taskbar (uji)"),
        );

        if crate::gamemode::automatic_enabled() {
            let label = windows::core::HSTRING::from(if crate::prefs::get().lang == nacre_core::i18n::Lang::En {
                "Resume automatic Game Mode"
            } else {
                "Lanjutkan deteksi otomatis Mode Game"
            });
            let _ = AppendMenuW(menu, MF_STRING, 0x474D, PCWSTR(label.as_ptr()));
        }
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, ID_QUIT, w!("Keluar dari ARCHYT"));
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        TRAY_MENU_OPEN.store(true, Ordering::Relaxed);
        let _ = TrackPopupMenu(
            menu,
            TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
            pt.x,
            pt.y,
            Some(0),
            hwnd,
            None,
        );
        TRAY_MENU_OPEN.store(false, Ordering::Relaxed);
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let _dispatch = crate::perf::dispatch("NacreMain", msg);
    let tc = TASKBAR_CREATED.load(Ordering::Relaxed);
    if tc != 0 && msg == tc {

        if crate::gamemode::is_active() {
            add_tray(hwnd);
            MONITOR_PENDING.store(true, Ordering::Relaxed);
            return LRESULT(0);
        }
        add_tray(hwnd);
        taskbar::reassert();
        crate::dock::request_appbar_resync();
        nacre_platform::log::line("shell", "TaskbarCreated");
        return LRESULT(0);
    }

    if crate::gamemode::is_active() && matches!(msg,
        crate::prefs::WM_PREFS | crate::updates::WM_CHECK_NOW
        | crate::updates::WM_DISMISS | crate::updates::WM_PROGRESS
    ) {
        if msg == crate::prefs::WM_PREFS { PREFS_PENDING.store(true, Ordering::Relaxed); }
        return LRESULT(0);
    }
    match msg {
        WM_SETTINGCHANGE | WM_THEMECHANGED => {
            crate::prefs::refresh_material(crate::gamemode::is_active());
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_POWERBROADCAST => {
            crate::gamemode::reset_observations();
            if matches!(wp.0, 7 | 18) && crate::desktop_tiles::has_hosts() { debounce_monitor_reconcile(hwnd); }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        crate::gamemode::WM_TOGGLE => {crate::gamemode::toggle();LRESULT(0)}
        WM_HOTKEY if crate::gamemode::owns_hotkey(wp.0) => {crate::gamemode::toggle();LRESULT(0)}
        WM_TIMER if crate::smart_watch::on_timer(wp.0) => LRESULT(0),
        WM_TIMER if wp.0 == crate::perf::TIMER && crate::perf::enabled() => {
            crate::perf::heartbeat();
            LRESULT(0)
        }
        WM_TIMER if crate::gamemode::timer_live(wp.0) => {
            crate::gamemode::evaluate();
            LRESULT(0)
        }
        WM_DISPLAYCHANGE | WM_DPICHANGED => {
            debounce_monitor_reconcile(hwnd);
            // SAFETY: hwnd and the message parameters are from this window's system message dispatch.
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_MONITOR_RECONCILE => {
            debounce_monitor_reconcile(hwnd);
            LRESULT(0)
        }
        WM_TIMER if wp.0 == TIMER_MONITOR_RECONCILE => {
            // SAFETY: hwnd is the live main window and this timer id belongs to it.
            let _ = KillTimer(Some(hwnd), TIMER_MONITOR_RECONCILE);
            if crate::gamemode::is_active() {
                MONITOR_PENDING.store(true, Ordering::Relaxed);
            } else {
                reconcile_monitors();
            }
            LRESULT(0)
        }
        WM_TIMER if crate::tray_open::owns_timer(wp.0) => {
            crate::tray_open::on_timer(hwnd, wp.0);
            LRESULT(0)
        }
        WM_TIMER if wp.0 == crate::updates::TIMER_PROMPT => {
            crate::updates::on_timer();
            LRESULT(0)
        }
        crate::updates::WM_CHECK_NOW => { crate::updates::start_check(true); LRESULT(0) }
        crate::updates::WM_RESULT => { crate::updates::on_result(); LRESULT(0) }
        crate::updates::WM_DISMISS => { crate::updates::dismiss(); LRESULT(0) }
        crate::updates::WM_PROGRESS => { crate::updates::on_progress(wp.0, lp.0.max(0) as usize); LRESULT(0) }
        crate::prefs::WM_PREFS => {
            crate::prefs::refresh_material(crate::gamemode::is_active());
            crate::desktop_tiles::sync_preferences();
            apply_autostart();
            if TAKEOVER_ALLOWED.load(Ordering::Relaxed) {
                let p = crate::prefs::get();
                let want = p.takeover && p.dock_enabled;
                if want != taskbar::is_hidden() {
                    nacre_platform::log::line(
                        "taskbar",
                        &format!("pengaturan mode penuh → {want}"),
                    );
                    set_taskbar_hidden(want);
                }
            }
            LRESULT(0)
        }
        WM_TRAY => {
            let event = lp.0 as u32 & 0xFFFF;
            if event == WM_LBUTTONUP && crate::gamemode::enabled() {
                crate::gamemode::toggle();
            } else if !crate::gamemode::is_active() && matches!(event, WM_RBUTTONUP | WM_CONTEXTMENU) {
                show_menu(hwnd);
            }
            LRESULT(0)
        }
        nacre_platform::recovery::WM_MANUAL_RECOVERY => {
            if crate::gamemode::is_active() { crate::gamemode::toggle(); }
            crate::recovery::restore_runtime();
            LRESULT(0)
        }
        WM_COMMAND => {
            if crate::gamemode::is_active() { return LRESULT(0); }
            match wp.0 & 0xFFFF {
                0x474D => crate::gamemode::use_auto(),
                ID_TOGGLE_TASKBAR => set_taskbar_hidden(!taskbar::is_hidden()),
                ID_QUIT => {
                    let _ = DestroyWindow(hwnd);
                }
                _ => {}
            }
            LRESULT(0)
        }

        single_instance::WM_WAKE => {
            if crate::gamemode::is_active() {
                crate::gamemode::toggle();
            }
            nacre_platform::log::line("instance", "peluncuran kedua terdeteksi");
            LRESULT(0)
        }
        WM_TIMER if wp.0 == TIMER_EXIT => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_ENDSESSION => {
            if wp.0 != 0 {
                nacre_platform::desktopicons::set_visible(true);
                taskbar::restore();
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            crate::gamemode::shutdown();
            MAIN_HWND.store(0, Ordering::Relaxed);
            crate::fx::restore_all();
            taskbar::restore();
            remove_tray(hwnd);
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
