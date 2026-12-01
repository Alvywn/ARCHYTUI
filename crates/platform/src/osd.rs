use serde::Deserialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use windows::core::{w, BOOL, PCSTR};
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CAPITAL, VK_NUMLOCK, VK_SCROLL};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowA, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible, ShowWindow, SW_HIDE,
};
use wmi::{COMLibrary, WMIConnection};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Touchpad(bool),
    Backlight(u8),
}

#[derive(Deserialize, Debug)]
#[serde(rename = "IP3_WMIEvent")]
#[serde(rename_all = "PascalCase")]
struct Ip3WmiEvent {
    event_detail: Vec<u8>,
}

pub fn hide_native() {
    unsafe {
        if let Ok(h) = FindWindowA(PCSTR(c"NativeHWNDHost".as_ptr() as *const u8), PCSTR::null()) {
            if IsWindowVisible(h).as_bool() {
                let _ = ShowWindow(h, SW_HIDE);
            }
        }
    }
}

pub fn suppress_oem_osd() {
    unsafe extern "system" fn cb(hwnd: HWND, _: LPARAM) -> BOOL {
        if !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }
        let mut buf = [0u16; 32];
        let n = GetWindowTextW(hwnd, &mut buf);
        if n <= 0 {
            return BOOL(1);
        }
        let title = String::from_utf16_lossy(&buf[..n as usize]);
        if title.eq_ignore_ascii_case("OSD") {
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid != 0 && pid != std::process::id() {
                if let Some(exe) = crate::wins::enumerate::exe_path_of_pid(pid) {
                    if exe.rsplit('\\').next().unwrap_or("").eq_ignore_ascii_case("osd.exe") {
                        let _ = ShowWindow(hwnd, SW_HIDE);
                    }
                }
            }
        }
        BOOL(1)
    }
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(0));
    }
}

pub fn lock_states() -> (bool, bool, bool) {
    unsafe {
        let caps = GetKeyState(VK_CAPITAL.0 as i32) & 1 != 0;
        let num = GetKeyState(VK_NUMLOCK.0 as i32) & 1 != 0;
        let scroll = GetKeyState(VK_SCROLL.0 as i32) & 1 != 0;
        (caps, num, scroll)
    }
}

pub fn touchpad_enabled() -> Option<bool> {
    let mut v = 0u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\PrecisionTouchPad\\Status"),
            w!("Enabled"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut v as *mut u32 as *mut _),
            Some(&mut size),
        )
        .ok()
        .ok()?;
    }
    Some(v != 0)
}

fn decode_ip3(d: &[u8]) -> Option<Event> {
    if d.first().copied() != Some(1) {
        return None;
    }
    if d.len() >= 3 && d[1] == 2 {
        return match d[2] {
            0x11 => Some(Event::Touchpad(false)),
            0x22 => Some(Event::Touchpad(true)),
            _ => None,
        };
    }
    if d.len() >= 3 && d[1] == 3 && d[2] <= 2 {
        return Some(Event::Backlight(d[2]));
    }
    if d.len() >= 2 {
        return match d[1] {
            0x11 => Some(Event::Backlight(0)),
            0x12 => Some(Event::Backlight(1)),
            0x13 => Some(Event::Backlight(2)),
            _ => None,
        };
    }
    None
}

static STOP_WMI: AtomicBool = AtomicBool::new(false);

pub fn stop_wmi() {
    STOP_WMI.store(true, Ordering::Release);
}

pub fn watch_wmi(on_event: impl Fn(Event) + Send + 'static) {
    STOP_WMI.store(false, Ordering::Release);
    let _ = std::thread::Builder::new().name("archyt-osd-wmi".into()).spawn(move || {
        let Ok(com) = COMLibrary::new() else { return };
        while !STOP_WMI.load(Ordering::Acquire) {
            if let Ok(con) = WMIConnection::with_namespace_path("root\\WMI", com) {
                if let Ok(events) = con.raw_notification::<Ip3WmiEvent>("SELECT * FROM IP3_WMIEvent") {
                    for ev in events {
                        if STOP_WMI.load(Ordering::Acquire) {
                            return;
                        }
                        let Ok(ev) = ev else { break };
                        if let Some(parsed) = decode_ip3(&ev.event_detail) {
                            on_event(parsed);
                        }
                    }
                }
            }
            for _ in 0..30 {
                if STOP_WMI.load(Ordering::Acquire) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    });
}
