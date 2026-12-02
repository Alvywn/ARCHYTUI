use crate::prefs;
use nacre_platform::update::LatestRelease;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicUsize, Ordering};
use std::sync::Mutex;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const TIMER_PROMPT: usize = 91;
pub const WM_CHECK_NOW: u32 = WM_APP + 91;
pub const WM_RESULT: u32 = WM_APP + 92;
pub const WM_DISMISS: u32 = WM_APP + 93;
const ID_YES: usize = 1;
const ID_NO: usize = 2;
const ID_NOW: usize = 3;
const ID_LATER: usize = 4;
const ID_SKIP: usize = 5;
const W: i32 = 460;
const H: i32 = 330;

static OWNER: AtomicIsize = AtomicIsize::new(0);
static SAFE_MODE: AtomicBool = AtomicBool::new(false);
static BUSY: AtomicBool = AtomicBool::new(false);
static POPUP: AtomicIsize = AtomicIsize::new(0);
static MODE: AtomicUsize = AtomicUsize::new(0);
static RELEASE: Mutex<Option<LatestRelease>> = Mutex::new(None);
static SHOWN_VERSION: Mutex<Option<String>> = Mutex::new(None);
static STATUS: Mutex<String> = Mutex::new(String::new());

fn now() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }

pub fn status_text() -> String {
    STATUS.lock().map(|s| if s.is_empty() { prefs::get().update_last_status.as_str().to_string() } else { s.clone() }).unwrap_or_default()
}

fn set_status(value: String) {
    *STATUS.lock().unwrap_or_else(|e| e.into_inner()) = value.clone();
    prefs::update(|s| s.update_last_status = nacre_core::settings::ShortText::new(&value));
}

pub fn init(owner: HWND, safe_mode: bool) {
    OWNER.store(owner.0 as isize, Ordering::Release);
    SAFE_MODE.store(safe_mode, Ordering::Release);
    // SAFETY: Registering a stable process-local window class is idempotent; owner is the live main window.
    unsafe {
        let hi: HINSTANCE = GetModuleHandleW(None).map(Into::into).unwrap_or_default();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(update_proc), hInstance: hi, lpszClassName: w!("ArchytUpdateCard"), ..Default::default() });
        if !safe_mode { let _ = SetTimer(Some(owner), TIMER_PROMPT, 30_000, None); }
    }
}

pub fn manual_check() {
    let owner = OWNER.load(Ordering::Acquire);
    if owner != 0 && !SAFE_MODE.load(Ordering::Acquire) {
        // SAFETY: OWNER stores the live main window set by init; message carries no borrowed data.
        unsafe { let _ = PostMessageW(Some(HWND(owner as *mut _)), WM_CHECK_NOW, WPARAM(0), LPARAM(0)); }
    }
}

pub fn dismiss() {
    if MODE.load(Ordering::Acquire) == 1 {
        prefs::update(|s| { s.update_check = false; s.update_prompted = true; });
    }
    close_popup();
}

pub fn on_timer() {
    let owner = OWNER.load(Ordering::Acquire);
    if owner != 0 {
        // SAFETY: timer is attached to the current main window set in init.
        unsafe { let _ = KillTimer(Some(HWND(owner as *mut _)), TIMER_PROMPT); }
    }
    let p = prefs::get();
    if !p.update_prompted {
        if p.update_check {
            prefs::update(|s| s.update_prompted = true);
            start_check(false);
            return;
        }
        show_window(ModeCard::Consent);
        if POPUP.load(Ordering::Acquire) != 0 { prefs::update(|s| { s.update_prompted = true; s.update_check = false; }); }
    } else if nacre_core::update::should_check(now(), p.update_last_check, p.update_check, SAFE_MODE.load(Ordering::Acquire), false) {
        start_check(false);
    }
}

pub fn start_check(manual: bool) {
    if SAFE_MODE.load(Ordering::Acquire) { return; }
    let p = prefs::get();
    if !nacre_core::update::should_check(now(), p.update_last_check, p.update_check, false, manual) { return; }
    if BUSY.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire).is_err() { return; }
    let stamp = now();
    let checking = prefs::tr("Memeriksa pembaruan…").to_string();
    *STATUS.lock().unwrap_or_else(|e| e.into_inner()) = checking.clone();
    *RELEASE.lock().unwrap_or_else(|e| e.into_inner()) = None;
    prefs::update(|s| { s.update_last_check = stamp; s.update_last_status = nacre_core::settings::ShortText::new(&checking); });
    let owner = OWNER.load(Ordering::Acquire);
    std::thread::spawn(move || {
        // SAFETY: This worker uses WinRT HTTP/JSON APIs and owns its MTA initialization for its lifetime.
        let initialized = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED).is_ok() };
        let result = initialized.then(nacre_platform::update::latest_release).flatten();
        if initialized {
            // SAFETY: Balances the successful CoInitializeEx call on this worker thread.
            unsafe { windows::Win32::System::Com::CoUninitialize(); }
        }
        if let Some(release) = result {
            let current = nacre_core::update::Version::parse(env!("CARGO_PKG_VERSION"));
            let newest = nacre_core::update::Version::parse(&release.version);
            if let (Some(current), Some(newest)) = (current, newest) {
                if newest.is_newer_than(&current) {
                    set_status(format!("{} {}", prefs::tr("Pembaruan tersedia"), release.version));
                    *RELEASE.lock().unwrap_or_else(|e| e.into_inner()) = Some(release);
                } else {
                    set_status(format!("{} {}", prefs::tr("Versi terbaru"), env!("CARGO_PKG_VERSION")));
                }
            } else {
                set_status(prefs::tr("Versi rilis tidak valid").to_string());
            }
        } else {
            set_status(prefs::tr("Pemeriksaan gagal; coba lagi nanti").to_string());
            nacre_platform::log::line("update", "pemeriksaan GitHub gagal; menunggu jadwal berikutnya");
        }
        BUSY.store(false, Ordering::Release);
        if owner != 0 {
            // SAFETY: owner was captured from the live main window; no pointer payload is transferred.
            unsafe { let _ = PostMessageW(Some(HWND(owner as *mut _)), WM_RESULT, WPARAM(0), LPARAM(0)); }
        }
    });
}

#[derive(Clone, Copy)]
enum ModeCard { Consent, Release }

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() }

fn show_window(mode: ModeCard) {
    if POPUP.load(Ordering::Acquire) != 0 { return; }
    let owner = OWNER.load(Ordering::Acquire);
    if owner == 0 { return; }
    if matches!(mode, ModeCard::Release) {
        let Some(r) = RELEASE.lock().ok().and_then(|x| x.clone()) else { return };
        let p = prefs::get();
        if !nacre_core::update::should_notify(&r.version, env!("CARGO_PKG_VERSION"), p.update_skip_version.as_str()) { return; }
        let mut shown = SHOWN_VERSION.lock().unwrap_or_else(|e| e.into_inner());
        if shown.as_deref() == Some(&r.version) { return; }
        *shown = Some(r.version.clone());
    }
    MODE.store(if matches!(mode, ModeCard::Consent) { 1 } else { 2 }, Ordering::Release);
    // SAFETY: Owner is the live main window and coordinates are bounded screen dimensions.
    unsafe {
        let (x, y) = ((GetSystemMetrics(SM_CXSCREEN) - W) / 2, (GetSystemMetrics(SM_CYSCREEN) - H) / 2);
        let title = wide(if matches!(mode, ModeCard::Consent) { "ARCHYT" } else { "ARCHYT Update" });
        let hwnd = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST, w!("ArchytUpdateCard"), PCWSTR(title.as_ptr()), WS_POPUP | WS_CAPTION | WS_SYSMENU, x, y, W, H, Some(HWND(owner as *mut _)), None, Some(GetModuleHandleW(None).unwrap_or_default().into()), None);
        let Ok(hwnd) = hwnd else { return };
        POPUP.store(hwnd.0 as isize, Ordering::Release);
        let message = match mode {
            ModeCard::Consent => prefs::tr("Izinkan ARCHYT memeriksa rilis stabil GitHub sekali sehari? Hanya versi aplikasi yang dikirim ke api.github.com. Tanpa persetujuan, tidak ada permintaan.").to_string(),
            ModeCard::Release => RELEASE.lock().ok().and_then(|x| x.as_ref().map(|r| format!("{} {}\n\n{}", prefs::tr("Versi baru tersedia:"), r.version, r.notes))).unwrap_or_default(),
        };
        create_child(hwnd, "STATIC", &message, WINDOW_STYLE(0x80), (22, 24, W-44, 190), 10);
        match mode {
            ModeCard::Consent => {
                create_child(hwnd, "BUTTON", prefs::tr("Ya"), WINDOW_STYLE(BS_PUSHBUTTON as u32), (190, 240, 110, 32), ID_YES);
                create_child(hwnd, "BUTTON", prefs::tr("Tidak"), WINDOW_STYLE(BS_PUSHBUTTON as u32), (310, 240, 110, 32), ID_NO);
            }
            ModeCard::Release => {
                create_child(hwnd, "BUTTON", prefs::tr("Perbarui sekarang"), WINDOW_STYLE(BS_PUSHBUTTON as u32), (18, 240, 140, 32), ID_NOW);
                create_child(hwnd, "BUTTON", prefs::tr("Nanti"), WINDOW_STYLE(BS_PUSHBUTTON as u32), (170, 240, 110, 32), ID_LATER);
                create_child(hwnd, "BUTTON", prefs::tr("Lewati versi ini"), WINDOW_STYLE(BS_PUSHBUTTON as u32), (292, 240, 145, 32), ID_SKIP);
            }
        }
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        nacre_platform::input::begin_dismiss((x,y,x+W,y+H), hwnd.0 as isize, owner, WM_DISMISS);
    }
}

unsafe fn create_child(parent: HWND, class: &str, text: &str, style: WINDOW_STYLE, rect:(i32,i32,i32,i32), id:usize) {
    let class = wide(class); let text = wide(text);
    let (x,y,w,h)=rect;
    // SAFETY: Parent is the live update popup; UTF-16 buffers remain valid for the synchronous call.
    let _ = CreateWindowExW(WINDOW_EX_STYLE(0), PCWSTR(class.as_ptr()), PCWSTR(text.as_ptr()), WS_CHILD | WS_VISIBLE | style, x,y,w,h,Some(parent),Some(HMENU(id as *mut _)),None,None);
}

fn close_popup() {
    let raw = POPUP.swap(0, Ordering::AcqRel);
    if raw == 0 { return; }
    nacre_platform::input::end_dismiss(raw);
    // SAFETY: The handle is the popup created and stored by show_window.
    unsafe { let _ = DestroyWindow(HWND(raw as *mut _)); }
}

// SAFETY: The callback only uses the HWND and scalar message parameters supplied by Win32.
unsafe extern "system" fn update_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let mode = MODE.load(Ordering::Acquire);
            match wp.0 & 0xffff {
                ID_YES => { prefs::update(|s| { s.update_check=true; s.update_prompted=true; }); close_popup(); start_check(false); }
                ID_NO => { prefs::update(|s| { s.update_check=false; s.update_prompted=true; }); close_popup(); }
                ID_NOW => {
                    let r = RELEASE.lock().ok().and_then(|x| x.clone());
                    if let Some(r) = r.filter(|r| nacre_core::update::valid_release_url(&r.url,nacre_core::update::GITHUB_OWNER,nacre_core::update::GITHUB_REPO)) { nacre_platform::launch::open(&r.url); }
                    close_popup();
                }
                ID_LATER => close_popup(),
                ID_SKIP => {
                    if mode == 2 { if let Some(r) = RELEASE.lock().ok().and_then(|x| x.clone()) { prefs::update(|s| s.update_skip_version = nacre_core::settings::ShortText::new(&r.version)); } }
                    close_popup();
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_CLOSE => { dismiss(); LRESULT(0) }
        WM_DESTROY => LRESULT(0),
        _ => DefWindowProcW(hwnd,msg,wp,lp),
    }
}

pub fn on_result() {
    if let Some(release) = RELEASE.lock().ok().and_then(|x| x.clone()) {
        if nacre_core::update::should_notify(&release.version, env!("CARGO_PKG_VERSION"), prefs::get().update_skip_version.as_str()) { show_window(ModeCard::Release); }
    }
    prefs::broadcast();
}
