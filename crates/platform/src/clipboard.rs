use std::sync::atomic::{AtomicBool, Ordering};
use std::path::Path;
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
const MAX_UTF16_UNITS: usize = 200_000;
const CF_DIB: u32 = 8;
const CF_DIBV5: u32 = 17;

pub use nacre_core::clipboard::Entry;

fn max_utf16_units(byte_len: usize) -> usize {
    (byte_len / 2).min(MAX_UTF16_UNITS)
}

fn decode_bounded_utf16(buf: &[u16]) -> String {
    let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..n])
}

static HISTORY: Mutex<Vec<Entry>> = Mutex::new(Vec::new());
static SUSPENDED: AtomicBool = AtomicBool::new(false);
static ENABLED: AtomicBool = AtomicBool::new(true);
static IMAGES_ENABLED: AtomicBool = AtomicBool::new(false);
static IMAGE_HISTORY: Mutex<Vec<ImageEntry>> = Mutex::new(Vec::new());
static NEXT_IMAGE_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
static HWND_LISTENER: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

#[derive(Clone)]
pub struct ImageEntry {
    pub id: u64,
    pub at: i64,
    pub preview: crate::icons::Bitmap,
}

fn now_secs() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

pub fn push(history: &mut Vec<Entry>, text: &str, now: i64) {
    nacre_core::clipboard::push(history, text, now);
}

pub fn history() -> Vec<Entry> {
    let now = now_secs();
    let mut g = HISTORY.lock().unwrap();
    nacre_core::clipboard::prune(&mut g, now);
    g.clone()
}

pub fn clear() {
    HISTORY.lock().unwrap().clear();
    IMAGE_HISTORY.lock().unwrap().clear();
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

pub fn toggle_pin(text: &str) -> Option<bool> {
    nacre_core::clipboard::toggle_pin(&mut HISTORY.lock().unwrap(), text)
}

pub fn set_images_enabled(on: bool) {
    IMAGES_ENABLED.store(on, Ordering::Relaxed);
    if !on {
        IMAGE_HISTORY.lock().unwrap().clear();
    }
}

pub fn image_history() -> Vec<ImageEntry> {
    IMAGE_HISTORY.lock().unwrap().clone()
}

pub fn image_by_id(id: u64) -> Option<ImageEntry> {
    IMAGE_HISTORY.lock().unwrap().iter().find(|e| e.id == id).cloned()
}

pub fn image_memory_bytes() -> usize {
    IMAGE_HISTORY.lock().unwrap().iter().map(|e| e.preview.bgra.len()).sum()
}

pub fn save_pins(path: &Path) -> std::io::Result<()> {
    let bytes = nacre_core::clipboard::encode_pins(&HISTORY.lock().unwrap());
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, bytes)
}

pub fn load_pins(path: &Path) {
    let Ok(bytes) = std::fs::read(path) else { return };
    if bytes.len() > nacre_core::clipboard::MAX_ITEMS * (nacre_core::clipboard::MAX_CHARS * 4 + 16) {
        return;
    }
    let mut pins = nacre_core::clipboard::decode_pins(&bytes, now_secs());
    let mut h = HISTORY.lock().unwrap();
    for p in pins.drain(..) {
        if let Some(old) = h.iter_mut().find(|e| e.text == p.text) {
            old.pinned = true;
        } else if h.len() < nacre_core::clipboard::MAX_ITEMS {
            h.push(p);
        } else if let Some(oldest_unpinned) = h.iter().rposition(|e| !e.pinned) {
            h.remove(oldest_unpinned);
            h.push(p);
        }
    }
}

pub fn forget_saved_pins(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

fn opted_out(exclude: bool, can_include: Option<&[u8]>) -> bool {
    exclude || can_include.is_some_and(|b| b.len() < 4 || b[..4] == [0; 4])
}

/// # Safety
/// The caller must have the clipboard open for this thread.
unsafe fn opted_out_open() -> bool {
    let exclude = RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing"));
    if exclude != 0 && IsClipboardFormatAvailable(exclude).is_ok() {
        return true;
    }
    let format = RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory"));
    if format == 0 || IsClipboardFormatAvailable(format).is_err() {
        return false;
    }
    let Ok(handle) = GetClipboardData(format) else { return true };
    let global = windows::Win32::Foundation::HGLOBAL(handle.0);
    // SAFETY: the clipboard is open and owns this HGLOBAL; GlobalLock returns a readable view
    // whose length is bounded by GlobalSize and immediately unlocked below.
    let ptr = unsafe { GlobalLock(global) as *const u8 };
    if ptr.is_null() {
        return true;
    }
    let len = unsafe { GlobalSize(global).min(4) };
    // SAFETY: ptr is locked and len is no greater than the clipboard allocation size.
    let value = unsafe { std::slice::from_raw_parts(ptr, len) };
    let blocked = opted_out(false, Some(value));
    // SAFETY: global was successfully locked above and remains valid until CloseClipboard.
    let _ = unsafe { GlobalUnlock(global) };
    blocked
}

fn bitmap_file_from_dib(dib: &[u8]) -> Option<Vec<u8>> {
    if dib.len() < 40 {
        return None;
    }
    let u32_at = |i: usize| -> Option<u32> { Some(u32::from_le_bytes(dib.get(i..i + 4)?.try_into().ok()?)) };
    let i32_at = |i: usize| -> Option<i32> { Some(i32::from_le_bytes(dib.get(i..i + 4)?.try_into().ok()?)) };
    let u16_at = |i: usize| -> Option<u16> { Some(u16::from_le_bytes(dib.get(i..i + 2)?.try_into().ok()?)) };
    let header = u32_at(0)? as usize;
    let (w, h, planes, bits, compression, colors) = (
        i32_at(4)?, i32_at(8)?, u16_at(12)?, u16_at(14)?, u32_at(16)?, u32_at(32)?,
    );
    let supported_compression = compression == 0 || (compression == 3 && bits == 32 && header >= 108);
    if !(40..=124).contains(&header)
        || w <= 0
        || h == 0
        || h.unsigned_abs() > 16_384
        || w > 16_384
        || planes != 1
        || !matches!(bits, 24 | 32)
        || !supported_compression
        || colors != 0
        || header > dib.len()
    {
        return None;
    }
    let row_bits = usize::try_from(w).ok()?.checked_mul(bits as usize)?;
    let stride = row_bits.checked_add(31)?.checked_div(32)?.checked_mul(4)?;
    let pixels = stride.checked_mul(h.unsigned_abs() as usize)?;
    let offset = header;
    if offset.checked_add(pixels)? > dib.len() {
        return None;
    }
    let file_size = 14usize.checked_add(dib.len())?;
    let file_size_u32 = u32::try_from(file_size).ok()?;
    let mut bmp = Vec::with_capacity(file_size);
    bmp.extend_from_slice(b"BM");
    bmp.extend_from_slice(&file_size_u32.to_le_bytes());
    bmp.extend_from_slice(&[0; 4]);
    bmp.extend_from_slice(&u32::try_from(14 + offset).ok()?.to_le_bytes());
    bmp.extend_from_slice(dib);
    Some(bmp)
}

/// # Safety
/// `hwnd` must be a valid window handle used by the clipboard listener.
unsafe fn read_image(hwnd: HWND) -> Option<crate::icons::Bitmap> {
    for _ in 0..6 {
        if OpenClipboard(Some(hwnd)).is_ok() {
            let bitmap = (|| {
                if unsafe { opted_out_open() } {
                    return None;
                }
                let format = if IsClipboardFormatAvailable(CF_DIBV5).is_ok() { CF_DIBV5 } else { CF_DIB };
                if IsClipboardFormatAvailable(format).is_err() {
                    return None;
                }
                let handle = GetClipboardData(format).ok()?;
                let global = windows::Win32::Foundation::HGLOBAL(handle.0);
                let size = GlobalSize(global);
                if !nacre_core::clipboard::image_fits_limits(size, IMAGE_HISTORY.lock().unwrap().len()) {
                    return None;
                }
                // SAFETY: global is a clipboard-owned DIB HGLOBAL while the clipboard is open.
                let ptr = unsafe { GlobalLock(global) as *const u8 };
                if ptr.is_null() {
                    return None;
                }
                // SAFETY: the locked DIB spans exactly GlobalSize(global) bytes.
                let raw = unsafe { std::slice::from_raw_parts(ptr, size) }.to_vec();
                // SAFETY: global was locked above; release it before closing the clipboard.
                let _ = unsafe { GlobalUnlock(global) };
                let bmp = bitmap_file_from_dib(&raw)?;
                crate::wic::decode_square(&bmp, nacre_core::clipboard::PREVIEW_EDGE as u32)
            })();
            let _ = CloseClipboard();
            return bitmap;
        }
        std::thread::sleep(std::time::Duration::from_millis(12));
    }
    None
}

fn push_image(preview: crate::icons::Bitmap, at: i64) {
    let mut images = IMAGE_HISTORY.lock().unwrap();
    if images.len() >= nacre_core::clipboard::MAX_IMAGE_ITEMS {
        images.pop();
    }
    images.insert(0, ImageEntry {
        id: NEXT_IMAGE_ID.fetch_add(1, Ordering::Relaxed),
        at,
        preview,
    });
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
        if SUSPENDED.load(Ordering::Acquire) { return LRESULT(0); }
        if ENABLED.load(Ordering::Relaxed) {
            if let Some(t) = read_text(hwnd) {
                push(&mut HISTORY.lock().unwrap(), &t, now_secs());
            }
            if IMAGES_ENABLED.load(Ordering::Relaxed) {
                if let Some(preview) = read_image(hwnd) {
                    push_image(preview, now_secs());
                }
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


pub fn set_suspended(suspended: bool) {
    if SUSPENDED.swap(suspended, Ordering::AcqRel) == suspended { return; }
    let raw = HWND_LISTENER.load(Ordering::Relaxed);
    if raw == 0 { return; }
    // SAFETY: The HWND is the clipboard listener created on the calling UI thread.
    unsafe {
        let hwnd = HWND(raw as *mut _);
        if suspended {
            let _ = RemoveClipboardFormatListener(hwnd);
        } else {
            let _ = AddClipboardFormatListener(hwnd);
        }
    }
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
    use nacre_core::clipboard::{KEEP_SECS, MAX_CHARS, MAX_ITEMS};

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

    #[test]
    fn dib_conversion_accepts_bounded_24_bit_bitmap_and_rejects_bad_header() {
        let mut dib = vec![0u8; 44];
        dib[0..4].copy_from_slice(&40u32.to_le_bytes());
        dib[4..8].copy_from_slice(&1i32.to_le_bytes());
        dib[8..12].copy_from_slice(&1i32.to_le_bytes());
        dib[12..14].copy_from_slice(&1u16.to_le_bytes());
        dib[14..16].copy_from_slice(&24u16.to_le_bytes());
        dib[40..44].copy_from_slice(&[3, 2, 1, 0]);
        let bmp = bitmap_file_from_dib(&dib).unwrap();
        assert_eq!(&bmp[..2], b"BM");
        assert_eq!(u32::from_le_bytes(bmp[10..14].try_into().unwrap()), 54);
        dib[4..8].copy_from_slice(&(-1i32).to_le_bytes());
        assert!(bitmap_file_from_dib(&dib).is_none());
    }
}
