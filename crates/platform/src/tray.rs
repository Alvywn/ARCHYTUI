use crate::wins::{enumerate, focus, names};
use crate::launch;
use nacre_core::monitor::{has_visible_area, MonitorRect};
use nacre_core::tray::WindowCandidate;
use std::collections::{HashMap, HashSet};
use windows::core::{w, BOOL, HSTRING, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, RECT, WAIT_OBJECT_0};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::System::Registry::{
    RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, KEY_READ, RRF_RT_REG_SZ,
};
use windows::Win32::System::Threading::{
    OpenProcess, TerminateProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindow, GetWindowLongW, GetWindowRect,
    GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, PostMessageW, GWL_EXSTYLE,
    GWL_STYLE, GW_OWNER, WS_EX_TOOLWINDOW, WS_VISIBLE, WM_CLOSE,
};

#[derive(Clone, Debug)]
pub struct TrayApp {
    pub name: String,
    pub exe: String,
    pub tooltip: String,
    pub pids: Vec<u32>,
    pub hwnd: Option<isize>,
}

const NOISE_EXES: &[&str] = &[
    "svchost.exe",
    "conhost.exe",
    "runtimebroker.exe",
    "dllhost.exe",
    "sihost.exe",
    "taskhostw.exe",
    "explorer.exe",
    "dwm.exe",
    "csrss.exe",
    "lsass.exe",
    "services.exe",
    "smss.exe",
    "wininit.exe",
    "winlogon.exe",
    "fontdrvhost.exe",
    "audiodg.exe",
    "wmiprvse.exe",
    "searchindexer.exe",
    "searchprotocolhost.exe",
    "searchfilterhost.exe",
    "searchhost.exe",
    "startmenuexperiencehost.exe",
    "textinputhost.exe",
    "shellexperiencehost.exe",
    "applicationframehost.exe",
    "backgroundtaskhost.exe",
    "systemsettingsbroker.exe",
    "smartscreen.exe",
    "ctfmon.exe",
    "msedgewebview2.exe",
    "widgets.exe",
    "widgetservice.exe",
    "gamebar.exe",
    "gamebarftserver.exe",
    "archytguard.exe",
    "archyt-guard.exe",
    "archyt.exe",
];

pub fn expand_known_guid(raw: &str) -> String {
    let table = [
        ("{6D809377-6AF0-444B-8957-A3773F02200E}", "ProgramFiles", r"C:\Program Files"),
        ("{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}", "ProgramFiles(x86)", r"C:\Program Files (x86)"),
        ("{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}", "SystemRoot", r"C:\Windows\System32"),
        ("{D65231B0-B2F1-4857-A4CE-A8E7C6EA7D27}", "SystemRoot", r"C:\Windows\SysWOW64"),
        ("{F38BF404-1D43-42F2-9305-67DE0B28FC23}", "SystemRoot", r"C:\Windows"),
    ];
    for (guid, env_key, fallback) in table {
        if raw.get(..guid.len()).is_some_and(|p| p.eq_ignore_ascii_case(guid)) {
            let rest = &raw[guid.len()..];
            let base = if fallback.ends_with("System32") {
                std::env::var(env_key).map(|r| format!(r"{r}\System32")).unwrap_or_else(|_| fallback.to_string())
            } else if fallback.ends_with("SysWOW64") {
                std::env::var(env_key).map(|r| format!(r"{r}\SysWOW64")).unwrap_or_else(|_| fallback.to_string())
            } else {
                std::env::var(env_key).unwrap_or_else(|_| fallback.to_string())
            };
            return format!("{base}{rest}");
        }
    }
    raw.to_string()
}

fn read_reg_sz(key: HKEY, name: windows::core::PCWSTR) -> Option<String> {
    let mut buf = [0u16; 520];
    let mut bytes = (buf.len() * 2) as u32;
    unsafe {
        RegGetValueW(key, None, name, RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut bytes)).ok().ok()?;
    }
    let len = (bytes as usize / 2).saturating_sub(1);
    let end = buf[..len.min(buf.len())].iter().position(|c| *c == 0).unwrap_or(len.min(buf.len()));
    let s = String::from_utf16_lossy(&buf[..end]).trim().to_string();
    (!s.is_empty()).then_some(s)
}

fn notify_icon_registry() -> HashMap<String, String> {
    let mut out = HashMap::new();
    unsafe {
        let mut root = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, w!("Control Panel\\NotifyIconSettings"), Some(0), KEY_READ, &mut root).is_err() {
            return out;
        }
        let mut idx = 0u32;
        loop {
            let mut sub_name = [0u16; 128];
            let mut sub_len = sub_name.len() as u32;
            if RegEnumKeyExW(root, idx, Some(PWSTR(sub_name.as_mut_ptr())), &mut sub_len, None, None, None, None).is_err() {
                break;
            }
            idx += 1;
            let sub = String::from_utf16_lossy(&sub_name[..sub_len as usize]);
            let mut child = HKEY::default();
            if RegOpenKeyExW(root, &HSTRING::from(sub.as_str()), Some(0), KEY_READ, &mut child).is_ok() {
                if let Some(raw_exe) = read_reg_sz(child, w!("ExecutablePath")) {
                    let expanded = expand_known_guid(&raw_exe);
                    let tip = read_reg_sz(child, w!("InitialTooltip")).unwrap_or_default();
                    let entry = out.entry(expanded.to_lowercase()).or_insert_with(String::new);
                    if entry.is_empty() && !tip.is_empty() {
                        *entry = tip.lines().next().unwrap_or("").trim().to_string();
                    }
                }
                let _ = RegCloseKey(child);
            }
        }
        let _ = RegCloseKey(root);
    }
    out
}

fn pid_windows() -> HashMap<u32, isize> {
    struct Ctx {
        map: HashMap<u32, isize>,
    }
    unsafe extern "system" fn cb(hwnd: HWND, lp: LPARAM) -> BOOL {
        let ctx = &mut *(lp.0 as *mut Ctx);
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid != 0 {
            ctx.map.entry(pid).or_insert(hwnd.0 as isize);
        }
        BOOL(1)
    }
    let mut ctx = Ctx { map: HashMap::new() };
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut ctx as *mut Ctx as isize));
    }
    ctx.map
}

pub fn running() -> Vec<TrayApp> {
    let own_pid = std::process::id();
    let reg = notify_icon_registry();
    let visible_wins = enumerate::list(own_pid);
    let mut visible_exes: HashSet<String> = HashSet::new();
    let mut visible_hwnd_by_exe: HashMap<String, isize> = HashMap::new();
    for w in &visible_wins {
        let k = w.path.to_lowercase();
        visible_exes.insert(k.clone());
        visible_hwnd_by_exe.entry(k).or_insert(w.hwnd);
    }
    let hwnds = pid_windows();
    let sys_root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string()).to_lowercase();

    let mut by_exe: HashMap<String, TrayApp> = HashMap::new();
    for pid in enumerate::all_pids() {
        if pid == own_pid {
            continue;
        }
        let Some(exe) = enumerate::exe_path_of_pid(pid) else { continue };
        let lower = exe.to_lowercase();
        let file = lower.rsplit('\\').next().unwrap_or("");
        if NOISE_EXES.contains(&file) {
            continue;
        }
        let in_reg = reg.get(&lower);
        let in_windows_dir = lower.starts_with(&sys_root);
        let has_any_win = hwnds.contains_key(&pid);
        let is_bg_user_app = !in_windows_dir && has_any_win && !visible_exes.contains(&lower);

        if in_reg.is_none() && !is_bg_user_app {
            continue;
        }
        let entry = by_exe.entry(lower.clone()).or_insert_with(|| {
            let tip = in_reg.cloned().unwrap_or_default();
            let friendly = names::friendly(&exe);
            let stem = nacre_core::dock::items::name_from_path(&exe);
            let name = if !friendly.is_empty() {
                friendly
            } else if !tip.is_empty() {
                tip.clone()
            } else {
                stem
            };
            let hwnd = visible_hwnd_by_exe.get(&lower).copied().or_else(|| hwnds.get(&pid).copied());
            TrayApp { name, exe: exe.clone(), tooltip: tip, pids: Vec::new(), hwnd }
        });
        if !entry.pids.contains(&pid) {
            entry.pids.push(pid);
        }
        if entry.hwnd.is_none() {
            entry.hwnd = hwnds.get(&pid).copied();
        }
    }

    let mut list: Vec<TrayApp> = by_exe.into_values().collect();
    list.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    list
}

struct CandidateCtx {
    pids: HashSet<u32>,
    monitors: Vec<MonitorRect>,
    windows: Vec<WindowCandidate>,
}

unsafe extern "system" fn candidate_window(hwnd: HWND, lp: LPARAM) -> BOOL {
    // SAFETY: `lp` points to `CandidateCtx`, which lives through this synchronous EnumWindows call.
    let ctx = &mut *(lp.0 as *mut CandidateCtx);
    let mut pid = 0u32;
    // SAFETY: `hwnd` is supplied by EnumWindows and is valid for this callback.
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == 0 || !ctx.pids.contains(&pid) {
        return BOOL(1);
    }
    let mut class_buf = [0u16; 128];
    let mut title_buf = [0u16; 512];
    // SAFETY: The output buffers are writable and sized for the documented Win32 calls.
    let class_len = GetClassNameW(hwnd, &mut class_buf);
    // SAFETY: The output buffers are writable and sized for the documented Win32 calls.
    let title_len = GetWindowTextW(hwnd, &mut title_buf);
    let class = String::from_utf16_lossy(&class_buf[..class_len.max(0) as usize]);
    let title = String::from_utf16_lossy(&title_buf[..title_len.max(0) as usize]);
    // SAFETY: `hwnd` is a top-level HWND supplied by EnumWindows.
    let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
    // SAFETY: `hwnd` is a top-level HWND supplied by EnumWindows.
    let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
    // SAFETY: `hwnd` is a top-level HWND supplied by EnumWindows.
    let visible = IsWindowVisible(hwnd).as_bool();
    // SAFETY: `hwnd` is a top-level HWND supplied by EnumWindows.
    let minimized = IsIconic(hwnd).as_bool();
    // SAFETY: `hwnd` is a top-level HWND supplied by EnumWindows.
    let owner = GetWindow(hwnd, GW_OWNER).map(|h| h.0 as isize).unwrap_or(0);
    let mut rect = RECT::default();
    // SAFETY: `rect` is a writable output buffer and `hwnd` came from EnumWindows.
    let rect_ok = GetWindowRect(hwnd, &mut rect).is_ok();
    let mut cloaked = 0u32;
    // SAFETY: `cloaked` is the correctly sized output buffer for DWMWA_CLOAKED.
    let cloak_query_ok = DwmGetWindowAttribute(
        hwnd,
        DWMWA_CLOAKED,
        &mut cloaked as *mut u32 as *mut _,
        std::mem::size_of::<u32>() as u32,
    )
    .is_ok();
    let offscreen = if minimized || !rect_ok || ctx.monitors.is_empty() {
        false
    } else {
        let window_rect = MonitorRect { left: rect.left, top: rect.top, right: rect.right, bottom: rect.bottom };
        !has_visible_area(window_rect, &ctx.monitors, 80)
    };
    let candidate = WindowCandidate {
        hwnd: hwnd.0 as isize,
        pid,
        class_name: class,
        title,
        width: if rect_ok { rect.right.saturating_sub(rect.left) } else { 0 },
        height: if rect_ok { rect.bottom.saturating_sub(rect.top) } else { 0 },
        owner,
        top_level: true,
        tool_window: ex_style & WS_EX_TOOLWINDOW.0 != 0,
        message_only: false,
        visible: visible && style & WS_VISIBLE.0 != 0,
        minimized,
        cloaked: cloak_query_ok && cloaked != 0,
        offscreen,
    };
    if crate::log::tray_diagnostics_enabled() {
        crate::log::tray_line(&format!(
            "window pid={pid} hwnd={:#x} class={:?} title={:?} rect={} style={:#x} exstyle={:#x} visible={} WS_VISIBLE={} WS_EX_TOOLWINDOW={} owner={:#x} cloaked={} offscreen={} minimized={}",
            hwnd.0 as isize,
            candidate.class_name,
            candidate.title,
            if rect_ok { format!("{},{},{},{}", rect.left, rect.top, rect.right, rect.bottom) } else { "unknown".into() },
            style,
            ex_style,
            visible,
            style & WS_VISIBLE.0 != 0,
            candidate.tool_window,
            owner,
            candidate.cloaked,
            offscreen,
            minimized,
        ));
    }
    ctx.windows.push(candidate);
    BOOL(1)
}

fn window_candidates(pids: &[u32]) -> Vec<WindowCandidate> {
    if pids.is_empty() {
        return Vec::new();
    }
    let monitors = crate::monitor::enumerate().into_iter().map(|monitor| monitor.rect).collect();
    let mut ctx = CandidateCtx { pids: pids.iter().copied().collect(), monitors, windows: Vec::new() };
    // SAFETY: The callback only reads HWND metadata and writes `ctx`; EnumWindows runs synchronously.
    unsafe {
        let _ = EnumWindows(Some(candidate_window), LPARAM(&mut ctx as *mut CandidateCtx as isize));
    }
    ctx.windows
}

pub struct WindowChoice {
    pub candidate: WindowCandidate,
    pub pids: Vec<u32>,
    pub source: &'static str,
}

/// Searches the tray app's own PIDs first, then its descendants only if no eligible window exists.
pub fn choose_app_window(app: &TrayApp) -> Option<WindowChoice> {
    let direct = window_candidates(&app.pids);
    let direct_selected = nacre_core::tray::select_window_for_pids(&direct, &app.pids).cloned();
    if crate::log::tray_diagnostics_enabled() {
        log_candidate_search(app, &direct, direct_selected.as_ref(), &app.pids, "target_pid");
    }
    if !nacre_core::tray::should_search_descendants(&direct) {
        if let Some(candidate) = direct_selected {
            return Some(WindowChoice { candidate, pids: app.pids.clone(), source: "target_pid" });
        }
    }

    let descendants = enumerate::descendant_pids(&app.pids);
    let child_windows = window_candidates(&descendants);
    let selected = nacre_core::tray::select_window_for_pids(&child_windows, &descendants).cloned();
    if crate::log::tray_diagnostics_enabled() {
        log_candidate_search(app, &child_windows, selected.as_ref(), &descendants, "descendant_pid");
    }
    selected.map(|candidate| WindowChoice { candidate, pids: descendants, source: "descendant_pid" })
}

fn log_candidate_search(
    app: &TrayApp,
    windows: &[WindowCandidate],
    selected: Option<&WindowCandidate>,
    pids: &[u32],
    source: &str,
) {
    crate::log::tray_line(&format!(
        "open exe={:?} target_pids={:?} search_pids={pids:?} source={source} selected={} selected_pid={} reason={}",
        app.exe,
        app.pids,
        selected.map(|window| format!("{:#x}", window.hwnd)).unwrap_or_else(|| "none".into()),
        selected.map(|window| window.pid.to_string()).unwrap_or_else(|| "none".into()),
        if selected.is_some() { "highest_core_score_then_pid_hwnd" } else { "no_eligible_window" },
    ));
    for candidate in windows {
        crate::log::tray_line(&format!(
            "candidate hwnd={:#x} pid={} class={:?} title={:?} size={}x{} visible={} minimized={} owner={:#x} tool={} cloaked={} offscreen={} selected={}",
            candidate.hwnd,
            candidate.pid,
            candidate.class_name,
            candidate.title,
            candidate.width,
            candidate.height,
            candidate.visible,
            candidate.minimized,
            candidate.owner,
            candidate.tool_window,
            candidate.cloaked,
            candidate.offscreen,
            selected.is_some_and(|window| candidate.hwnd == window.hwnd),
        ));
    }
}

pub fn activate_window(hwnd: isize) -> bool {
    focus::activate(hwnd, 0)
}

pub fn app_window_snapshot(pids: &[u32]) -> Option<WindowCandidate> {
    let windows = window_candidates(pids);
    nacre_core::tray::select_window(&windows).cloned()
}

pub fn has_visible_app_window(pids: &[u32]) -> bool {
    let windows = window_candidates(pids);
    let visible: Vec<WindowCandidate> = windows
        .into_iter()
        .filter(|window| window.visible && !window.minimized && !window.cloaked && !window.offscreen)
        .collect();
    nacre_core::tray::select_window(&visible).is_some()
}

pub fn launch_app(app: &TrayApp) {
    launch::open(&app.exe);
}

pub fn quit(app: &TrayApp) {
    let pid_list = app.pids.clone();
    let exe = app.exe.clone();
    let _ = std::thread::Builder::new().name("archyt-tray-quit".into()).spawn(move || {
        let Some(_permit) = crate::gamemode::background_section() else { return };
        struct Ctx {
            pids: HashSet<u32>,
        }
        unsafe extern "system" fn close_cb(hwnd: HWND, lp: LPARAM) -> BOOL {
            // SAFETY: `lp` points to stack-allocated `Ctx` valid for the synchronous `EnumWindows` call.
            let ctx = &*(lp.0 as *mut Ctx);
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if ctx.pids.contains(&pid) {
                let _ = PostMessageW(
                    Some(hwnd),
                    WM_CLOSE,
                    windows::Win32::Foundation::WPARAM(0),
                    windows::Win32::Foundation::LPARAM(0),
                );
            }
            BOOL(1)
        }
        let mut ctx = Ctx { pids: pid_list.iter().copied().collect() };
        // SAFETY: `close_cb` only reads `ctx` during `EnumWindows` and posts `WM_CLOSE`.
        unsafe {
            let _ = EnumWindows(Some(close_cb), LPARAM(&mut ctx as *mut Ctx as isize));
        }

        let mut handles = Vec::new();
        let mut elevated_pids = Vec::new();
        for &pid in &pid_list {
            // SAFETY: Opening a process handle for synchronize+terminate; all opened handles are
            // closed below in every path.
            unsafe {
                if let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, false, pid) {
                    handles.push(h);
                } else if enumerate::is_pid_elevated(pid) {
                    elevated_pids.push(pid);
                }
            }
        }

        // Give each non-elevated process up to 1.8 s to handle WM_CLOSE and save state cleanly.
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(1800);
        for h in handles {
            let rem = deadline
                .saturating_duration_since(std::time::Instant::now())
                .as_millis()
                .min(u32::MAX as u128) as u32;
            // SAFETY: `h` was returned by `OpenProcess` with `PROCESS_SYNCHRONIZE | PROCESS_TERMINATE`
            // and is closed immediately after waiting / terminating.
            unsafe {
                let res = WaitForSingleObject(h, rem);
                if res != WAIT_OBJECT_0 {
                    let _ = TerminateProcess(h, 0);
                }
                let _ = CloseHandle(h);
            }
        }

        if !elevated_pids.is_empty() {
            if launch::try_stop_skip_uac_task(&exe) {
                std::thread::sleep(std::time::Duration::from_millis(160));
            }
            let alive: Vec<u32> = elevated_pids.into_iter().filter(|&p| enumerate::exe_path_of_pid(p).is_some()).collect();
            if !alive.is_empty() {
                focus::close_elevated_pids(alive, true);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::expand_known_guid;

    #[test]
    fn expand_known_guid_handles_non_ascii_at_byte_38_without_panicking() {
        // 37 ASCII bytes + 2-byte UTF-8 ('é' = C3 A9) => byte 38 splits 'é'
        let accented = format!("{}\u{00E9}\\app.exe", "a".repeat(37));
        assert_eq!(expand_known_guid(&accented), accented);

        // 37 ASCII bytes + 3-byte CJK ('日') => byte 38 splits '日'
        let cjk = format!("{}日本語\\steam.exe", "C:\\Users\\".to_string() + &"x".repeat(28));
        assert_eq!(expand_known_guid(&cjk), cjk);

        // 36 ASCII bytes + 4-byte emoji ('🔥') => byte 38 splits '🔥'
        let emoji = format!("{}🔥\\tool.exe", "a".repeat(36));
        assert_eq!(expand_known_guid(&emoji), emoji);

        // Valid GUID prefix (case-insensitive) still expands
        let expanded = expand_known_guid("{f38bf404-1d43-42f2-9305-67de0b28fc23}\\notepad.exe");
        assert!(expanded.ends_with("\\notepad.exe"));
        assert!(!expanded.starts_with('{'));
    }
}
