use std::os::windows::process::CommandExt;
use std::path::Path;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED,
    COINIT_DISABLE_OLE1DDE,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VK_ESCAPE,
};
use windows::Win32::UI::Shell::{
    ApplicationActivationManager, FOLDERID_AppsFolder, IApplicationActivationManager, IShellItem,
    SHCreateItemInKnownFolder, SHGetIDListFromObject, ShellExecuteExW, ShellExecuteW, AO_NONE, KF_FLAG_DEFAULT,
    SEE_MASK_IDLIST, SHELLEXECUTEINFOW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, FindWindowW, GetForegroundWindow, GetWindowThreadProcessId, PostMessageW, ASFW_ANY,
    SC_TASKLIST, SHOW_WINDOW_CMD, SW_HIDE, SW_SHOWNORMAL, WM_SYSCOMMAND,
};

const SEE_NOASYNC: u32 = 0x0000_0100;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn off_thread(job: impl FnOnce() + Send + 'static) {
    if crate::gamemode::background_paused() { return; }
    unsafe {
        let _ = AllowSetForegroundWindow(ASFW_ANY);
    }
    let spawned = std::thread::Builder::new().name("archyt-launch".into()).spawn(move || {
        let Some(_permit) = crate::gamemode::background_section() else { return };
        let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }.is_ok();
        job();
        if com {
            unsafe { CoUninitialize() };
        }
    });
    if let Err(e) = spawned {
        crate::log::line("launch", &format!("thread gagal: {e}"));
    }
}

unsafe fn activate_aumid(aumid: &str) -> bool {
    let Ok(mgr) = CoCreateInstance::<_, IApplicationActivationManager>(&ApplicationActivationManager, None, CLSCTX_LOCAL_SERVER) else {
        return false;
    };
    mgr.ActivateApplication(&HSTRING::from(aumid), PCWSTR::null(), AO_NONE).is_ok()
}


unsafe fn exec_apps_folder_rel(rel: &str) -> bool {
    // SAFETY: The implementation owns all COM strings and shell PIDLs used by the call.
    unsafe { exec_apps_folder_rel_with_log(rel, true) }
}

unsafe fn exec_apps_folder_rel_with_log(rel: &str, log_target: bool) -> bool {
    if rel.contains('!') && activate_aumid(rel) {
        return true;
    }
    let Ok(item) = SHCreateItemInKnownFolder::<_, IShellItem>(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, &HSTRING::from(rel)) else {
        return false;
    };
    let Ok(pidl) = SHGetIDListFromObject(&item) else {
        return false;
    };
    let mut sei = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_IDLIST | SEE_NOASYNC,
        lpVerb: PCWSTR::null(),
        lpIDList: pidl as *mut _,
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    let ok = ShellExecuteExW(&mut sei);
    CoTaskMemFree(Some(pidl as *const _));
    if let Err(e) = &ok {
        if log_target {
            crate::log::line("launch", &format!("AppsFolder gagal '{rel}': {e}"));
        } else {
            crate::log::line("tiles", "shell could not open the installed app");
        }
    }
    ok.is_ok()
}


unsafe fn exec_file_verb(file: &str, params: &str, show_cmd: i32, runas: bool) {
    // SAFETY: The implementation keeps the file, parameter and directory buffers live.
    unsafe { exec_file_verb_with_log(file, params, show_cmd, runas, true); }
}

unsafe fn exec_file_verb_with_log(file: &str, params: &str, show_cmd: i32, runas: bool, log_target: bool) {
    let file_w = HSTRING::from(file);
    let params_w = HSTRING::from(params);
    let dir_str = Path::new(file)
        .parent()
        .filter(|p| !p.as_os_str().is_empty() && p.is_dir())
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    let dir_w = HSTRING::from(dir_str.as_str());
    let mut sei = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_NOASYNC,
        lpVerb: if runas { w!("runas") } else { PCWSTR::null() },
        lpFile: PCWSTR(file_w.as_ptr()),
        lpParameters: if params.is_empty() { PCWSTR::null() } else { PCWSTR(params_w.as_ptr()) },
        lpDirectory: if dir_str.is_empty() { PCWSTR::null() } else { PCWSTR(dir_w.as_ptr()) },
        nShow: show_cmd,
        ..Default::default()
    };
    if let Err(e) = ShellExecuteExW(&mut sei) {
        if log_target {
            crate::log::line("launch", &format!("ShellExecuteExW gagal '{file}' (runas={runas}): {e}"));
        } else {
            crate::log::line("tiles", "shell could not open the selected file");
        }
        if !runas {
            ShellExecuteW(
                None,
                w!("open"),
                &file_w,
                if params.is_empty() { PCWSTR::null() } else { PCWSTR(params_w.as_ptr()) },
                if dir_str.is_empty() { PCWSTR::null() } else { PCWSTR(dir_w.as_ptr()) },
                SHOW_WINDOW_CMD(show_cmd),
            );
        }
    }
}

pub fn try_skip_uac_task(exe: &str) -> bool {
    let Some(stem) = Path::new(exe).file_stem().and_then(|s| s.to_str()).filter(|s| !s.is_empty()) else {
        return false;
    };
    let task = format!("{stem}SkipUac");
    let query_ok = std::process::Command::new("schtasks.exe")
        .args(["/query", "/tn", &task])
        .creation_flags(CREATE_NO_WINDOW)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if !query_ok {
        return false;
    }
    std::process::Command::new("schtasks.exe")
        .args(["/run", "/tn", &task])
        .creation_flags(CREATE_NO_WINDOW)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

pub fn try_stop_skip_uac_task(exe: &str) -> bool {
    let Some(stem) = Path::new(exe).file_stem().and_then(|s| s.to_str()).filter(|s| !s.is_empty()) else {
        return false;
    };
    let mut stopped = false;
    for suffix in ["SkipUacBg", "SkipUac"] {
        let task = format!("{stem}{suffix}");
        let ok = std::process::Command::new("schtasks.exe")
            .args(["/end", "/tn", &task])
            .creation_flags(CREATE_NO_WINDOW)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        stopped |= ok;
    }
    stopped
}

unsafe fn open_real_exe(exe: &str) {
    if try_skip_uac_task(exe) {
        return;
    }
    let pids = crate::wins::enumerate::running_pids_of_exe(exe);
    let any_elevated = pids.iter().any(|&p| crate::wins::enumerate::is_pid_elevated(p));
    if any_elevated {
        let wins = crate::wins::enumerate::list(std::process::id());
        let lower = exe.to_lowercase();
        if let Some(w) = wins.iter().find(|w| w.path.to_lowercase() == lower) {
            let _ = crate::wins::focus::force_foreground(w.hwnd);
            return;
        }
        exec_file_verb(exe, "", SW_SHOWNORMAL.0, true);
        return;
    }
    exec_file_verb(exe, "", SW_SHOWNORMAL.0, false);
}

pub fn open(path: &str) {
    let path = path.split('?').next().unwrap_or(path).trim().to_string();
    if path.is_empty() {
        return;
    }
    let lower = path.to_ascii_lowercase();
    if lower.ends_with("\\taskmgr.exe") || lower == "taskmgr.exe" {
        open_taskmgr();
        return;
    }
    if lower.ends_with("\\systemsettings.exe") {
        off_thread(|| unsafe {
            exec_file_verb("ms-settings:", "", SW_SHOWNORMAL.0, false);
        });
        return;
    }
    off_thread(move || unsafe {
        let lower = path.to_ascii_lowercase();
        if let Some(idx) = lower.find("shell:appsfolder\\") {
            let rel = &path[idx + "shell:appsfolder\\".len()..];
            let expanded = crate::tray::expand_known_guid(rel);
            if expanded != rel && Path::new(&expanded).is_file() {
                if expanded.to_ascii_lowercase().ends_with("\\taskmgr.exe") {
                    open_taskmgr();
                } else {
                    open_real_exe(&expanded);
                }
                return;
            }
            if exec_apps_folder_rel(rel) {
                return;
            }
        }
        if lower.ends_with(".exe") && Path::new(&path).is_file() {
            open_real_exe(&path);
        } else {
            exec_file_verb(&path, "", SW_SHOWNORMAL.0, false);
        }
    });
}


/// Open the confirmed tile's exact target through the Shell, with no arguments,
/// elevated verb, task-name lookup, or target path in the diagnostic log.
pub fn open_tile(target: &nacre_core::tiles::AppTarget) {
    if target.trust() != nacre_core::tiles::Trust::Trusted {
        return;
    }
    let path = target.value().to_string();
    off_thread(move || {
        const APPS: &str = "shell:AppsFolder\\";
        let apps_folder = path.get(..APPS.len()).is_some_and(|prefix| prefix.eq_ignore_ascii_case(APPS));
        // SAFETY: The worker initialized COM. The target is validated core data,
        // and the Shell helpers retain their buffers and release any PIDL they acquire.
        unsafe {
            if apps_folder && exec_apps_folder_rel_with_log(&path[APPS.len()..], false) {
                return;
            }
            exec_file_verb_with_log(&path, "", SW_SHOWNORMAL.0, false, false);
        }
    });
}

/// Opens a URL only after the core allowlist accepts its scheme and syntax.
pub fn open_validated_url(url: &str) -> bool {
    if nacre_core::monitor::validate_action_url(url).is_none() {
        return false;
    }
    let url = url.to_string();
    off_thread(move || unsafe {
        exec_file_verb(&url, "", SW_SHOWNORMAL.0, false);
    });
    true
}

fn open_taskmgr() {
    unsafe {
        if let Ok(hwnd) = FindWindowW(w!("TaskManagerWindow"), None) {
            if !hwnd.0.is_null() {
                if !crate::wins::focus::force_foreground(hwnd.0 as isize) {
                    crate::keys::chord(&[crate::keys::CTRL, crate::keys::SHIFT, 0x1B]);
                }
                return;
            }
        }
    }
    let exe = system_tool("taskmgr.exe");
    off_thread(move || unsafe {
        exec_file_verb(&exe, "", SW_SHOWNORMAL.0, false);
    });
}

pub fn is_start_open() -> bool {
    let mut pid = 0u32;
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() {
            return false;
        }
        GetWindowThreadProcessId(fg, Some(&mut pid));
    }
    let Some(path) = crate::wins::enumerate::exe_path_of_pid(pid) else { return false };
    let file = path.rsplit('\\').next().unwrap_or("").to_lowercase();
    file == "startmenuexperiencehost.exe" || file == "searchhost.exe"
}

fn tap(vk: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY) {
    let key = |flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
    };
    let seq = [key(Default::default()), key(KEYEVENTF_KEYUP)];
    unsafe {
        SendInput(&seq, std::mem::size_of::<INPUT>() as i32);
    }
}

pub fn toggle_start(was_open_at_press: bool) {
    if is_start_open() {
        tap(VK_ESCAPE);
    } else if !was_open_at_press {
        unsafe {
            if let Ok(tray) = FindWindowW(w!("Shell_TrayWnd"), None) {
                let _ = PostMessageW(Some(tray), WM_SYSCOMMAND, WPARAM(SC_TASKLIST as usize), LPARAM(0));
            }
        }
    }
}

pub fn run(file: &str, params: &str) {
    let lower_stem = file.rsplit(['\\', '/']).next().unwrap_or(file).to_ascii_lowercase();
    if lower_stem == "taskmgr.exe" && params.is_empty() {
        open_taskmgr();
        return;
    }
    let headless = matches!(lower_stem.as_str(), "rundll32.exe" | "shutdown.exe" | "cmd.exe" | "powershell.exe");
    let show_cmd = if headless { SW_HIDE.0 } else { SW_SHOWNORMAL.0 };
    let file = system_tool(file);
    let params = params.to_string();
    off_thread(move || unsafe {
        exec_file_verb(&file, &params, show_cmd, false);
    });
}

pub fn run_elevated_hidden(file: &str, params: &str) {
    let file = system_tool(file);
    let params = params.to_string();
    off_thread(move || unsafe {
        exec_file_verb(&file, &params, SW_HIDE.0, true);
    });
}

fn system_tool(file: &str) -> String {
    if file.contains(['\\', '/', ':']) {
        return file.to_string();
    }
    if let Some(root) = std::env::var_os("SystemRoot") {
        let p = Path::new(&root).join("System32").join(file);
        if p.is_file() {
            return p.to_string_lossy().to_string();
        }
    }
    file.to_string()
}

#[cfg(test)]
mod tests {
    use super::system_tool;

    #[test]
    fn bare_tools_resolve_to_system32() {
        let p = system_tool("rundll32.exe");
        assert!(p.to_lowercase().ends_with("system32\\rundll32.exe"), "{p}");
        assert_eq!(system_tool("C:\\x\\y.exe"), "C:\\x\\y.exe");
        assert_eq!(system_tool("tidak-ada-xyz.exe"), "tidak-ada-xyz.exe");
    }
}
