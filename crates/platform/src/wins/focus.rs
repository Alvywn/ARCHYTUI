use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Shell::{ShellExecuteExW, SHELLEXECUTEINFOW};
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, FlashWindow, GetAncestor, GetForegroundWindow, IsIconic, IsWindow, IsWindowVisible,
    PostMessageW, SetForegroundWindow, ShowWindow, SwitchToThisWindow, GA_ROOTOWNER, SC_CLOSE, SW_HIDE, SW_MINIMIZE,
    SW_RESTORE, SW_SHOW, WM_CLOSE, WM_SYSCOMMAND,
};

fn h(x: isize) -> HWND {
    HWND(x as *mut _)
}

pub fn is_alive(hwnd: isize) -> bool {
    unsafe { IsWindow(Some(h(hwnd))).as_bool() }
}

pub fn title(hwnd: isize) -> String {
    let mut buf = [0u16; 256];
    let n = unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowTextW(h(hwnd), &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

pub fn is_minimized(hwnd: isize) -> bool {
    unsafe { IsIconic(h(hwnd)).as_bool() }
}

pub fn foreground() -> isize {
    unsafe { GetForegroundWindow().0 as isize }
}

pub fn activate(target: isize, dock: isize) -> bool {
    unsafe {
        let hwnd = h(target);
        if !IsWindow(Some(hwnd)).as_bool() {
            return false;
        }

        let mut fg = GetForegroundWindow();
        if fg.0 as isize == dock {
            if let Some(last) = super::tracker::last_focused_except(dock, is_alive) {
                fg = h(last);
            }
        }
        let is_front = fg == hwnd || GetAncestor(fg, GA_ROOTOWNER) == hwnd;
        if is_front && IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_MINIMIZE);
            return IsIconic(hwnd).as_bool();
        }

        if !IsWindowVisible(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_SHOW);
        }
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
            if IsIconic(hwnd).as_bool() {
                SwitchToThisWindow(hwnd, true);
            }
        }
        if SetForegroundWindow(hwnd).as_bool() && GetForegroundWindow() == hwnd {
            return true;
        }
        let _ = BringWindowToTop(hwnd);
        if GetForegroundWindow() == hwnd || (SetForegroundWindow(hwnd).as_bool() && GetForegroundWindow() == hwnd) {
            return true;
        }
        SwitchToThisWindow(hwnd, true);
        if GetForegroundWindow() == hwnd {
            return true;
        }
        let _ = FlashWindow(hwnd, true);
        false
    }
}

pub fn close_elevated_pids(pids: Vec<u32>, force: bool) {
    if pids.is_empty() {
        return;
    }
    let _ = std::thread::Builder::new().name("archyt-close".into()).spawn(move || unsafe {
        let Some(_permit) = crate::gamemode::background_section() else { return };
        let mut args = String::new();
        if force {
            args.push_str("/F ");
        }
        for pid in pids {
            if !args.is_empty() && !args.ends_with(' ') {
                args.push(' ');
            }
            args.push_str(&format!("/PID {pid}"));
        }
        let exe = std::env::var_os("SystemRoot")
            .map(|r| std::path::Path::new(&r).join("System32").join("taskkill.exe").to_string_lossy().to_string())
            .unwrap_or_else(|| "taskkill.exe".to_string());
        let file_w = HSTRING::from(&exe);
        let params_w = HSTRING::from(&args);
        let mut sei = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: 0x0000_0100,
            lpVerb: w!("runas"),
            lpFile: PCWSTR(file_w.as_ptr()),
            lpParameters: PCWSTR(params_w.as_ptr()),
            nShow: SW_HIDE.0,
            ..Default::default()
        };
        if let Err(e) = ShellExecuteExW(&mut sei) {
            crate::log::line("close", &format!("taskkill gagal ({args}): {e}"));
        }
    });
}

pub fn request_close(hwnd: isize) {
    unsafe {
        let hw = h(hwnd);
        if !IsWindow(Some(hw)).as_bool() {
            return;
        }
        let r1 = PostMessageW(Some(hw), WM_SYSCOMMAND, WPARAM(SC_CLOSE as usize), LPARAM(0));
        let r2 = PostMessageW(Some(hw), WM_CLOSE, WPARAM(0), LPARAM(0));
        if r1.is_err() && r2.is_err() {
            let (pid, elevated) = super::enumerate::is_hwnd_elevated(hwnd);
            if elevated && pid != 0 {
                crate::log::line("close", &format!("WM_CLOSE ditolak UIPI hwnd={hwnd} pid={pid}, menutup proses admin"));
                let _ = std::thread::Builder::new().name("archyt-close-uipi".into()).spawn(move || {
                    let Some(_permit) = crate::gamemode::background_section() else { return };
                    if let Some(exe) = super::enumerate::exe_path_of_pid(pid) {
                        if crate::launch::try_stop_skip_uac_task(&exe) {
                            std::thread::sleep(std::time::Duration::from_millis(150));
                            if !is_alive(hwnd) {
                                return;
                            }
                        }
                    }
                    close_elevated_pids(vec![pid], false);
                });
            }
        }
    }
}

pub fn force_foreground(target: isize) -> bool {
    use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows::Win32::UI::Input::KeyboardAndMouse::{keybd_event, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VK_MENU};
    use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;
    unsafe {
        let hwnd = h(target);
        if !IsWindow(Some(hwnd)).as_bool() {
            return false;
        }
        if !IsWindowVisible(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_SHOW);
        }
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
            if IsIconic(hwnd).as_bool() {
                SwitchToThisWindow(hwnd, true);
            }
        }
        if GetForegroundWindow() == hwnd {
            return true;
        }
        let fg = GetForegroundWindow();
        let (me, other) = (GetCurrentThreadId(), GetWindowThreadProcessId(fg, None));
        let attached = other != 0 && other != me && AttachThreadInput(me, other, true).as_bool();
        let _ = BringWindowToTop(hwnd);
        let mut ok = SetForegroundWindow(hwnd).as_bool() && GetForegroundWindow() == hwnd;
        if attached {
            let _ = AttachThreadInput(me, other, false);
        }
        if !ok {
            keybd_event(VK_MENU.0 as u8, 0, KEYBD_EVENT_FLAGS(0), 0);
            keybd_event(VK_MENU.0 as u8, 0, KEYEVENTF_KEYUP, 0);
            let _ = BringWindowToTop(hwnd);
            ok = SetForegroundWindow(hwnd).as_bool() && GetForegroundWindow() == hwnd;
        }
        if !ok {
            SwitchToThisWindow(hwnd, true);
            ok = GetForegroundWindow() == hwnd;
        }
        if !ok {
            let _ = FlashWindow(hwnd, true);
        }
        ok
    }
}
