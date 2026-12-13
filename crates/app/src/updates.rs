use crate::prefs;
use nacre_platform::update::LatestRelease;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::path::PathBuf;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const TIMER_PROMPT: usize = 91;
pub const WM_CHECK_NOW: u32 = WM_APP + 91;
pub const WM_RESULT: u32 = WM_APP + 92;
pub const WM_DISMISS: u32 = WM_APP + 93;
pub const WM_PROGRESS: u32 = WM_APP + 94;
const ID_YES: usize = 1;
const ID_NO: usize = 2;
const ID_NOW: usize = 3;
const ID_LATER: usize = 4;
const ID_SKIP: usize = 5;
const ID_INSTALL: usize = 6;
const ID_CANCEL: usize = 7;
const ID_OPEN: usize = 8;
const W: i32 = 460;
const H: i32 = 390;

static OWNER: AtomicIsize = AtomicIsize::new(0);
static SAFE_MODE: AtomicBool = AtomicBool::new(false);
static DEFERRED_RESULT: AtomicBool = AtomicBool::new(false);
static BUSY: AtomicBool = AtomicBool::new(false);
static POPUP: AtomicIsize = AtomicIsize::new(0);
static MODE: AtomicUsize = AtomicUsize::new(0);
static RELEASE: Mutex<Option<LatestRelease>> = Mutex::new(None);
static SHOWN_VERSION: Mutex<Option<String>> = Mutex::new(None);
static STATUS: Mutex<String> = Mutex::new(String::new());
static CANCEL_DOWNLOAD: AtomicBool = AtomicBool::new(false);
static DOWNLOAD_ACTIVE: AtomicBool = AtomicBool::new(false);
static DOWNLOAD_STATE: AtomicUsize = AtomicUsize::new(0);
static PROGRESS_CONTROL: AtomicIsize = AtomicIsize::new(0);
static READY_INSTALLER: Mutex<Option<PathBuf>> = Mutex::new(None);
static PENDING_INSTALLER: Mutex<Option<PathBuf>> = Mutex::new(None);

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
    nacre_platform::update::cleanup_update_files();
    // SAFETY: Registering a stable process-local window class is idempotent; owner is the live main window.
    unsafe {
        let hi: HINSTANCE = GetModuleHandleW(None).map(Into::into).unwrap_or_default();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(update_proc), hInstance: hi, lpszClassName: w!("ArchytUpdateCard"), ..Default::default() });
        if !safe_mode { let _ = SetTimer(Some(owner), TIMER_PROMPT, 30_000, None); }
    }
}


pub fn game_busy() -> bool {
    BUSY.load(Ordering::Acquire) || DOWNLOAD_ACTIVE.load(Ordering::Acquire)
        || (POPUP.load(Ordering::Acquire) != 0 && matches!(MODE.load(Ordering::Acquire), 1 | 4))
        || PENDING_INSTALLER.lock().unwrap_or_else(|e| e.into_inner()).is_some()
}

pub fn pause_for_game() {
    if let Some(hwnd) = crate::mainwin::handle() {
        crate::gamemode::timers(hwnd, &[TIMER_PROMPT]);
    }
    close_popup();
}

pub fn resume_after_game() {
    if let Some(hwnd) = crate::mainwin::handle() {
        crate::gamemode::arm(hwnd, TIMER_PROMPT, 1_000);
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
    if crate::gamemode::is_active() { return; }
    if DEFERRED_RESULT.swap(false, Ordering::AcqRel) { on_result(); }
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
    if crate::gamemode::is_active() || SAFE_MODE.load(Ordering::Acquire) { return; }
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
enum ModeCard { Consent, Release, Download, Ready, Error }

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() }

fn show_window(mode: ModeCard) {
    if crate::gamemode::is_active() { return; }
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
    MODE.store(match mode { ModeCard::Consent => 1, ModeCard::Release => 2, ModeCard::Download => 3, ModeCard::Ready => 4, ModeCard::Error => 5 }, Ordering::Release);
    // SAFETY: Owner is the live main window and coordinates are bounded screen dimensions.
    unsafe {
        let height = if matches!(mode, ModeCard::Download | ModeCard::Ready | ModeCard::Error) { H } else { 340 };
        let (x, y) = ((GetSystemMetrics(SM_CXSCREEN) - W) / 2, (GetSystemMetrics(SM_CYSCREEN) - height) / 2);
        let title = wide(if matches!(mode, ModeCard::Consent) { "ARCHYT" } else { "ARCHYT Update" });
        let hwnd = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST, w!("ArchytUpdateCard"), PCWSTR(title.as_ptr()), WS_POPUP | WS_CAPTION | WS_SYSMENU, x, y, W, height, Some(HWND(owner as *mut _)), None, Some(GetModuleHandleW(None).unwrap_or_default().into()), None);
        let Ok(hwnd) = hwnd else { return };
        POPUP.store(hwnd.0 as isize, Ordering::Release);
        let message = match mode {
            ModeCard::Consent => prefs::tr("Izinkan ARCHYT memeriksa rilis stabil GitHub sekali sehari? Hanya versi aplikasi yang dikirim ke api.github.com. Tanpa persetujuan, tidak ada permintaan.").to_string(),
            ModeCard::Release => RELEASE.lock().ok().and_then(|x| x.as_ref().map(|r| format!("{} {}\n\n{}", prefs::tr("Versi baru tersedia:"), r.version, r.notes))).unwrap_or_default(),
            ModeCard::Download => prefs::tr("Mengunduh dan memverifikasi setup. Instalasi tidak akan dimulai sebelum pemeriksaan berhasil dan Anda mengonfirmasi.").to_string(),
            ModeCard::Ready => prefs::tr("Paket pembaruan telah diverifikasi. ARCHYT akan ditutup dan installer dibuka setelah Anda memilih Pasang.").to_string(),
            ModeCard::Error => STATUS.lock().map(|s| s.clone()).unwrap_or_else(|_| prefs::tr("Pembaruan gagal diverifikasi.").to_string()),
        };
        let body_height = if matches!(mode, ModeCard::Download | ModeCard::Ready | ModeCard::Error) { 160 } else { 190 };
        create_child(hwnd, "STATIC", &message, WINDOW_STYLE(0x80), (22, 24, W-44, body_height), 10);
        if matches!(mode, ModeCard::Download) {
            let status = wide(&format!("{} 0%", prefs::tr("Mengunduh")));
            let control = CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), PCWSTR(status.as_ptr()), WS_CHILD | WS_VISIBLE | WINDOW_STYLE(0x80), 22, 207, W-44, 26, Some(hwnd), Some(HMENU(11 as *mut _)), None, None);
            if let Ok(control) = control { PROGRESS_CONTROL.store(control.0 as isize, Ordering::Release); }
        }
        match mode {
            ModeCard::Consent => {
                create_child(hwnd, "BUTTON", prefs::tr("Ya"), WINDOW_STYLE(BS_PUSHBUTTON as u32), (190, 240, 110, 32), ID_YES);
                create_child(hwnd, "BUTTON", prefs::tr("Tidak"), WINDOW_STYLE(BS_PUSHBUTTON as u32), (310, 240, 110, 32), ID_NO);
            }
            ModeCard::Release => {
                let label = if nacre_platform::update::is_installed_instance() { prefs::tr("Perbarui sekarang") } else { prefs::tr("Buka halaman rilis") };
                create_child(hwnd, "BUTTON", label, WINDOW_STYLE(BS_PUSHBUTTON as u32), (18, 275, 140, 32), ID_NOW);
                create_child(hwnd, "BUTTON", prefs::tr("Nanti"), WINDOW_STYLE(BS_PUSHBUTTON as u32), (170, 275, 110, 32), ID_LATER);
                create_child(hwnd, "BUTTON", prefs::tr("Lewati versi ini"), WINDOW_STYLE(BS_PUSHBUTTON as u32), (292, 275, 145, 32), ID_SKIP);
            }
            ModeCard::Download => create_child(hwnd, "BUTTON", prefs::tr("Batal"), WINDOW_STYLE(BS_PUSHBUTTON as u32), (300, 300, 130, 32), ID_CANCEL),
            ModeCard::Ready => {
                create_child(hwnd, "BUTTON", prefs::tr("Pasang"), WINDOW_STYLE(BS_PUSHBUTTON as u32), (110, 300, 110, 32), ID_INSTALL);
                create_child(hwnd, "BUTTON", prefs::tr("Batal"), WINDOW_STYLE(BS_PUSHBUTTON as u32), (240, 300, 110, 32), ID_LATER);
            }
            ModeCard::Error => {
                create_child(hwnd, "BUTTON", prefs::tr("Buka halaman rilis"), WINDOW_STYLE(BS_PUSHBUTTON as u32), (70, 300, 170, 32), ID_OPEN);
                create_child(hwnd, "BUTTON", prefs::tr("Tutup"), WINDOW_STYLE(BS_PUSHBUTTON as u32), (260, 300, 110, 32), ID_LATER);
            }
        }
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        nacre_platform::input::begin_dismiss((x,y,x+W,y+height), hwnd.0 as isize, owner, WM_DISMISS);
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
    PROGRESS_CONTROL.store(0, Ordering::Release);
    nacre_platform::input::end_dismiss(raw);
    // SAFETY: The handle is the popup created and stored by show_window.
    unsafe { let _ = DestroyWindow(HWND(raw as *mut _)); }
}

fn release_page() {
    let Some(release) = RELEASE.lock().ok().and_then(|r| r.clone()) else { return };
    if nacre_core::update::valid_release_url(&release.url, nacre_core::update::GITHUB_OWNER, nacre_core::update::GITHUB_REPO) {
        nacre_platform::launch::open(&release.url);
    }
}

fn download_and_verify(release: LatestRelease, cancelled: &AtomicBool, owner: isize) -> Result<PathBuf, String> {
    let asset_name = release.setup_asset.as_deref().ok_or("Rilis tidak menyertakan installer")?;
    let candidate_names = [asset_name.to_string()];
    let expected_name = nacre_core::update::choose_setup_asset(&candidate_names, &release.version).ok_or("Nama installer rilis tidak cocok dengan versinya")?;
    if expected_name != asset_name { return Err("Nama installer rilis tidak cocok dengan versinya".into()); }
    let installer_size = release.setup_size.filter(|s| nacre_core::update::installer_size_allowed(*s)).ok_or("Ukuran installer rilis tidak valid")?;
    let installer_url = release.setup_url.as_deref().filter(|u| nacre_core::update::allowed_release_url(u)).ok_or("URL installer tidak diizinkan")?;
    let sums_url = release.checksums_url.as_deref().filter(|u| nacre_core::update::allowed_release_url(u)).ok_or("Rilis tidak menyertakan manifest checksum")?;
    let signature_url = release.signature_url.as_deref().filter(|u| nacre_core::update::allowed_release_url(u)).ok_or("Rilis tidak menyertakan signature manifest")?;
    let directory = nacre_platform::update::update_directory()?;
    let installer_part = directory.join(format!("{asset_name}.part"));
    let installer_final = directory.join(asset_name);
    let sums_part = directory.join("SHA256SUMS.txt.part");
    let signature_part = directory.join("SHA256SUMS.txt.sig.part");
    for path in [&installer_part, &installer_final, &sums_part, &signature_part] { let _ = std::fs::remove_file(path); }
    let result = (|| {
        let progress = |done: u64, total: Option<u64>| {
            if owner != 0 {
                // SAFETY: owner is the process main window captured when the update UI was initialized; only scalar progress is sent.
                unsafe { let _ = PostMessageW(Some(HWND(owner as *mut _)), WM_PROGRESS, WPARAM(done as usize), LPARAM(total.unwrap_or(0) as isize)); }
            }
        };
        nacre_platform::update::download_asset(installer_url, &installer_part, nacre_core::update::MAX_INSTALLER_BYTES, cancelled, progress)?;
        let actual_size = std::fs::metadata(&installer_part).map_err(|_| "Installer hasil unduhan tidak tersedia")?.len();
        if actual_size != installer_size { return Err("Ukuran installer berbeda dari metadata rilis".into()); }
        nacre_platform::update::download_asset(sums_url, &sums_part, nacre_core::update::MAX_CHECKSUMS_BYTES as u64, cancelled, |_, _| {})?;
        nacre_platform::update::download_asset(signature_url, &signature_part, 256, cancelled, |_, _| {})?;
        let sums = std::fs::read(&sums_part).map_err(|_| "Manifest checksum tidak dapat dibaca")?;
        let signature_text = std::fs::read(&signature_part).map_err(|_| "Signature manifest tidak dapat dibaca")?;
        let signature = nacre_core::update::parse_signature_hex(&signature_text).ok_or("Format signature manifest tidak valid")?;
        if !nacre_platform::update::verify_release_signature(&sums, &signature) { return Err("Signature manifest tidak valid; installer diblokir".into()); }
        let expected = nacre_core::update::expected_checksum(&sums, asset_name).ok_or("Hash installer tidak tercantum dengan tepat di manifest")?;
        let actual = nacre_platform::update::sha256_file(&installer_part).ok_or("Hash installer tidak dapat dihitung")?;
        if !nacre_core::update::hash_matches(&expected, &actual) { return Err("Hash installer tidak cocok; installer diblokir".into()); }
        std::fs::rename(&installer_part, &installer_final).map_err(|_| "Installer terverifikasi tidak dapat disimpan")?;
        Ok(installer_final.clone())
    })();
    let _ = std::fs::remove_file(&installer_part);
    let _ = std::fs::remove_file(&sums_part);
    let _ = std::fs::remove_file(&signature_part);
    if result.is_err() { let _ = std::fs::remove_file(&installer_final); }
    result
}

fn start_download() {
    if !nacre_platform::update::is_installed_instance() { release_page(); return; }
    let Some(release) = RELEASE.lock().ok().and_then(|r| r.clone()) else { return };
    if DOWNLOAD_ACTIVE.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire).is_err() { return; }
    CANCEL_DOWNLOAD.store(false, Ordering::Release);
    DOWNLOAD_STATE.store(1, Ordering::Release);
    *READY_INSTALLER.lock().unwrap_or_else(|e| e.into_inner()) = None;
    set_status(prefs::tr("Mengunduh pembaruan…").to_string());
    show_window(ModeCard::Download);
    let owner = OWNER.load(Ordering::Acquire);
    std::thread::spawn(move || {
        // SAFETY: The worker owns MTA initialization for all WinRT HTTP operations on this thread.
        let initialized = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED).is_ok() };
        let result = if initialized { download_and_verify(release, &CANCEL_DOWNLOAD, owner) } else { Err("Inisialisasi jaringan gagal".into()) };
        if initialized {
            // SAFETY: Balances the successful CoInitializeEx call on this worker thread.
            unsafe { windows::Win32::System::Com::CoUninitialize(); }
        }
        match result {
            Ok(path) if !CANCEL_DOWNLOAD.load(Ordering::Acquire) => {
                *READY_INSTALLER.lock().unwrap_or_else(|e| e.into_inner()) = Some(path);
                DOWNLOAD_STATE.store(2, Ordering::Release);
                set_status(prefs::tr("Installer terverifikasi; menunggu konfirmasi").to_string());
            }
            Err(error) if error == "Dibatalkan" || CANCEL_DOWNLOAD.load(Ordering::Acquire) => {
                DOWNLOAD_STATE.store(4, Ordering::Release);
                set_status(prefs::tr("Unduhan dibatalkan").to_string());
            }
            Err(error) => {
                set_status(prefs::tr("Pembaruan gagal diverifikasi; installer diblokir. Buka halaman rilis untuk memperbarui secara manual.").to_string());
                nacre_platform::log::line("update", &format!("unduhan/verifikasi gagal: {error}; installer diblokir"));
                DOWNLOAD_STATE.store(3, Ordering::Release);
            }
            Ok(path) => {
                let _ = std::fs::remove_file(path);
                DOWNLOAD_STATE.store(4, Ordering::Release);
                set_status(prefs::tr("Unduhan dibatalkan").to_string());
            }
        }
        DOWNLOAD_ACTIVE.store(false, Ordering::Release);
        if owner != 0 {
            // SAFETY: owner is the live main window captured by init; no pointer payload is transferred.
            unsafe { let _ = PostMessageW(Some(HWND(owner as *mut _)), WM_RESULT, WPARAM(0), LPARAM(0)); }
        }
    });
}

pub fn on_progress(done: usize, total: usize) {
    let raw = PROGRESS_CONTROL.load(Ordering::Acquire);
    if raw == 0 { return; }
    let label = if total > 0 {
        let percent = done.saturating_mul(100).checked_div(total).unwrap_or_default().min(100);
        format!("{} {percent}%", prefs::tr("Mengunduh"))
    } else {
        format!("{} {:.1} MB", prefs::tr("Diunduh"), done as f64 / (1024.0 * 1024.0))
    };
    let text = wide(&label);
    // SAFETY: PROGRESS_CONTROL is a live child HWND retained only while its parent popup exists; text is nul-terminated UTF-16.
    unsafe { let _ = SetWindowTextW(HWND(raw as *mut _), PCWSTR(text.as_ptr())); }
}

pub fn launch_pending_installer() {
    let Some(path) = PENDING_INSTALLER.lock().ok().and_then(|mut p| p.take()) else { return };
    let Ok(directory) = nacre_platform::update::update_directory() else { return };
    let Ok(path) = path.canonicalize() else { return };
    let valid = path.starts_with(&directory)
        && path.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("ARCHYT-Setup-") && n.ends_with(".exe"));
    if !valid || !path.is_file() { nacre_platform::log::line("update", "jalur installer terverifikasi tidak valid"); return; }
    if std::process::Command::new(&path).spawn().is_err() {
        nacre_platform::log::line("update", "installer terverifikasi tidak dapat dijalankan");
    }
}

pub fn shutdown() { CANCEL_DOWNLOAD.store(true, Ordering::Release); }

// SAFETY: The callback only uses the HWND and scalar message parameters supplied by Win32.
unsafe extern "system" fn update_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let mode = MODE.load(Ordering::Acquire);
            match wp.0 & 0xffff {
                ID_YES => { prefs::update(|s| { s.update_check=true; s.update_prompted=true; }); close_popup(); start_check(false); }
                ID_NO => { prefs::update(|s| { s.update_check=false; s.update_prompted=true; }); close_popup(); }
                ID_NOW => {
                    close_popup();
                    if nacre_platform::update::is_installed_instance() { start_download(); } else { release_page(); }
                }
                ID_INSTALL if mode == 4 => {
                    if let Some(path) = READY_INSTALLER.lock().unwrap_or_else(|e| e.into_inner()).take() {
                        *PENDING_INSTALLER.lock().unwrap_or_else(|e| e.into_inner()) = Some(path);
                        close_popup();
                        // SAFETY: OWNER points to the live main window; WM_CLOSE initiates its regular shutdown path.
                        unsafe { let _ = PostMessageW(Some(HWND(OWNER.load(Ordering::Acquire) as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0)); }
                    } else { close_popup(); }
                    DOWNLOAD_STATE.store(0, Ordering::Release);
                }
                ID_CANCEL if mode == 3 => {
                    CANCEL_DOWNLOAD.store(true, Ordering::Release);
                    close_popup();
                }
                ID_OPEN => { release_page(); close_popup(); }
                ID_LATER => close_popup(),
                ID_SKIP => {
                    if mode == 2 { if let Some(r) = RELEASE.lock().ok().and_then(|x| x.clone()) { prefs::update(|s| s.update_skip_version = nacre_core::settings::ShortText::new(&r.version)); } }
                    close_popup();
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            if MODE.load(Ordering::Acquire) == 3 { CANCEL_DOWNLOAD.store(true, Ordering::Release); }
            dismiss();
            LRESULT(0)
        }
        WM_DESTROY => LRESULT(0),
        _ => DefWindowProcW(hwnd,msg,wp,lp),
    }
}

pub fn on_result() {
    if crate::gamemode::is_active() {
        DEFERRED_RESULT.store(true, Ordering::Release);
        return;
    }
    if DOWNLOAD_ACTIVE.load(Ordering::Acquire) { return; }
    match DOWNLOAD_STATE.swap(0, Ordering::AcqRel) {
        2 => { show_window(ModeCard::Ready); prefs::broadcast(); return; }
        3 => { show_window(ModeCard::Error); prefs::broadcast(); return; }
        4 => { prefs::broadcast(); return; }
        _ => {}
    }
    if let Some(release) = RELEASE.lock().ok().and_then(|x| x.clone()) {
        if nacre_core::update::should_notify(&release.version, env!("CARGO_PKG_VERSION"), prefs::get().update_skip_version.as_str()) { show_window(ModeCard::Release); }
    }
    prefs::broadcast();
}
