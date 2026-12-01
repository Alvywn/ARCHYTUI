use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{GlobalFree, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::DataExchange::{
    AddClipboardFormatListener, CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW,
    RemoveClipboardFormatListener, SetClipboardData,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::UI::WindowsAndMessaging::*;

const CF_UNICODETEXT: u32 = 13;
const KEEP_SECS: i64 = 8 * 3600;
const MAX_ITEMS: usize = 100;
const MAX_CHARS: usize = 4000;
const MAX_UTF16_UNITS: usize = 200_000;

fn max_utf16_units(byte_len: usize) -> usize {
    (byte_len / 2).min(MAX_UTF16_UNITS)
}

fn decode_bounded_utf16(buf: &[u16]) -> String {
    let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..n])
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub at: i64,
    pub text: String,
}

static HISTORY: Mutex<Vec<Entry>> = Mutex::new(Vec::new());
static ENABLED: AtomicBool = AtomicBool::new(true);
static HWND_LISTENER: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

fn now_secs() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

pub fn push(history: &mut Vec<Entry>, text: &str, now: i64) {
    let t = text.trim_end_matches(['\r', '\n', '\0']);
    if t.trim().is_empty() {
        return;
    }
    let t: String = t.chars().take(MAX_CHARS).collect();
    history.retain(|e| e.text != t && now - e.at <= KEEP_SECS);
    history.insert(0, Entry { at: now, text: t });
    history.truncate(MAX_ITEMS);
}

pub fn history() -> Vec<Entry> {
    let now = now_secs();
    let mut g = HISTORY.lock().unwrap();
    g.retain(|e| now - e.at <= KEEP_SECS);
    g.clone()
}

pub fn clear() {
    HISTORY.lock().unwrap().clear();
}

pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
    if !on {
        clear();
    }
}

pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

fn opted_out(exclude: bool, can_include: Option<&[u8]>) -> bool {
    exclude || can_include.is_some_and(|b| b.len() < 4 || b[..4] == [0; 4])
}

unsafe fn read_text(hwnd: HWND) -> Option<String> {
    for _ in 0..6 {
        if OpenClipboard(Some(hwnd)).is_ok() {
            let r = (|| {
                let has = |name| {
                    let f = RegisterClipboardFormatW(name);
                    (f != 0 && IsClipboardFormatAvailable(f).is_ok()).then_some(f)
                };
                let can = has(w!("CanIncludeInClipboardHistory")).map(|f| {
                    let Ok(h) = GetClipboardData(f) else { return Vec::new() };
                    let g = windows::Win32::Foundation::HGLOBAL(h.0);
                    let p = GlobalLock(g) as *const u8;
                    if p.is_null() {
                        return Vec::new();
                    }
                    let v = std::slice::from_raw_parts(p, GlobalSize(g).min(4)).to_vec();
                    let _ = GlobalUnlock(g);
                    v
                });
                if opted_out(has(w!("ExcludeClipboardContentFromMonitorProcessing")).is_some(), can.as_deref()) {
                    return None;
                }
                if IsClipboardFormatAvailable(CF_UNICODETEXT).is_err() {
                    return None;
                }
                let h = GetClipboardData(CF_UNICODETEXT).ok()?;
                let g = windows::Win32::Foundation::HGLOBAL(h.0);
                let max_u16 = max_utf16_units(GlobalSize(g));
                let p = GlobalLock(g) as *const u16;
                if p.is_null() {
                    return None;
                }
                // SAFETY: `p` is a non-null pointer to a locked `HGLOBAL` returned by
                // `GetClipboardData(CF_UNICODETEXT)`. `max_u16 <= GlobalSize(g) / 2`, so `p`
                // covers at least `max_u16` readable `u16` units until `GlobalUnlock(g)` below.
                let raw = std::slice::from_raw_parts(p, max_u16);
                let s = decode_bounded_utf16(raw);
                let _ = GlobalUnlock(g);
                Some(s)
            })();
            let _ = CloseClipboard();
            return r;
        }
        std::thread::sleep(std::time::Duration::from_millis(12));
    }
    None
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_CLIPBOARDUPDATE {
        if ENABLED.load(Ordering::Relaxed) {
            if let Some(t) = read_text(hwnd) {
                push(&mut HISTORY.lock().unwrap(), &t, now_secs());
            }
        }
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}

pub fn init() -> windows_core::Result<()> {
    unsafe {
        let hi = GetModuleHandleW(None)?.into();
        let class = w!("ArchytClipboard");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi, lpszClassName: class, ..Default::default() });
        let hwnd = CreateWindowExW(WINDOW_EX_STYLE(0), class, w!("archyt-clip"), WS_POPUP, 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(hi), None)?;
        AddClipboardFormatListener(hwnd)?;
        HWND_LISTENER.store(hwnd.0 as isize, Ordering::Relaxed);
    }
    Ok(())
}

pub fn shutdown() {
    let h = HWND_LISTENER.swap(0, Ordering::Relaxed);
    if h != 0 {
        unsafe {
            let _ = RemoveClipboardFormatListener(HWND(h as *mut _));
        }
    }
}

pub fn copy_text(text: &str) -> bool {
    unsafe {
        let hwnd = HWND(HWND_LISTENER.load(Ordering::Relaxed) as *mut _);
        for _ in 0..6 {
            if OpenClipboard(Some(hwnd)).is_ok() {
                let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
                let ok = (|| {
                    let _ = EmptyClipboard();
                    let h = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2).ok()?;
                    let p = GlobalLock(h) as *mut u16;
                    if p.is_null() {
                        // SAFETY: `h` was allocated by `GlobalAlloc` above and was not transferred
                        // to the clipboard; `GlobalLock` failed so freeing `h` is required to avoid leaking.
                        let _ = GlobalFree(Some(h));
                        return None;
                    }
                    // SAFETY: `h` was allocated for `wide.len() * 2` bytes, `p` is non-null and
                    // locked, and `wide` is a freshly allocated Vec that does not overlap `p`.
                    std::ptr::copy_nonoverlapping(wide.as_ptr(), p, wide.len());
                    let _ = GlobalUnlock(h);
                    if SetClipboardData(CF_UNICODETEXT, Some(windows::Win32::Foundation::HANDLE(h.0))).is_err() {
                        // SAFETY: `SetClipboardData` failed, so the system did not take ownership
                        // of `h` and `h` has already been unlocked; freeing `h` prevents a leak.
                        let _ = GlobalFree(Some(h));
                        return None;
                    }
                    Some(())
                })()
                .is_some();
                let _ = CloseClipboard();
                return ok;
            }
            std::thread::sleep(std::time::Duration::from_millis(12));
        }
        false
    }
}

#[allow(dead_code)]
fn _unused(_: PCWSTR) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn penanda_sensitif_diabaikan() {
        assert!(!opted_out(false, None), "tanpa penanda: simpan");
        assert!(opted_out(true, None));
        assert!(opted_out(false, Some(&0u32.to_le_bytes())), "CanIncludeInClipboardHistory=0");
        assert!(!opted_out(false, Some(&1u32.to_le_bytes())), "CanIncludeInClipboardHistory=1");
        assert!(opted_out(false, Some(&[1, 0])), "data rusak dianggap jangan");
        assert!(opted_out(true, Some(&1u32.to_le_bytes())), "Exclude menang");
    }

    unsafe fn put(text: &str, can_include: Option<u32>) {
        assert!(OpenClipboard(None).is_ok());
        let _ = EmptyClipboard();
        let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        let h = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2).unwrap();
        std::ptr::copy_nonoverlapping(wide.as_ptr(), GlobalLock(h) as *mut u16, wide.len());
        let _ = GlobalUnlock(h);
        SetClipboardData(CF_UNICODETEXT, Some(windows::Win32::Foundation::HANDLE(h.0))).unwrap();
        if let Some(v) = can_include {
            let h = GlobalAlloc(GMEM_MOVEABLE, 4).unwrap();
            std::ptr::copy_nonoverlapping(v.to_le_bytes().as_ptr(), GlobalLock(h) as *mut u8, 4);
            let _ = GlobalUnlock(h);
            SetClipboardData(RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory")), Some(windows::Win32::Foundation::HANDLE(h.0))).unwrap();
        }
        let _ = CloseClipboard();
    }

    #[test]
    #[ignore = "menimpa papan klip sistem; jalankan manual: cargo test -p nacre-platform clipboard -- --ignored"]
    fn papan_klip_asli_menghormati_can_include() {
        unsafe {
            let lama = read_text(HWND::default());
            put("rahasia-uji", Some(0));
            assert_eq!(read_text(HWND::default()), None);
            put("boleh-uji", Some(1));
            assert_eq!(read_text(HWND::default()).as_deref(), Some("boleh-uji"));
            put(lama.as_deref().unwrap_or(""), None);
        }
    }

    #[test]
    fn push_dedups_trims_old_and_caps() {
        let mut h = Vec::new();
        push(&mut h, "a", 1000);
        push(&mut h, "b\r\n", 1001);
        push(&mut h, "a", 1002);
        assert_eq!(h.iter().map(|e| e.text.as_str()).collect::<Vec<_>>(), vec!["a", "b"]);
        push(&mut h, "   ", 1003);
        assert_eq!(h.len(), 2, "kosong diabaikan");
        push(&mut h, "baru", 1000 + KEEP_SECS + 10);
        assert_eq!(h.len(), 1, "yang lebih tua dari 8 jam dibuang");
        for i in 0..150 {
            push(&mut h, &format!("x{i}"), 5_000_000 + i);
        }
        assert_eq!(h.len(), MAX_ITEMS);
        let long = "z".repeat(10_000);
        push(&mut h, &long, 6_000_000);
        assert_eq!(h[0].text.chars().count(), MAX_CHARS);
    }

    #[test]
    fn utf16_length_bounds_handle_missing_null_and_odd_sizes() {
        assert_eq!(max_utf16_units(0), 0);
        assert_eq!(max_utf16_units(1), 0);
        assert_eq!(max_utf16_units(5), 2);
        assert_eq!(max_utf16_units(1_000_000), MAX_UTF16_UNITS);
        assert_eq!(decode_bounded_utf16(&[b'A' as u16, b'B' as u16, 0, b'C' as u16]), "AB");
        assert_eq!(decode_bounded_utf16(&[b'A' as u16, b'B' as u16]), "AB");
        assert_eq!(decode_bounded_utf16(&[]), "");
    }
}
