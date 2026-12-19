use crate::icons::{self, Bitmap};
use nacre_core::tiles::{AppTarget, Trust, ICON_SIZES_PX};
use std::os::windows::fs::MetadataExt;
use std::path::Path;
use windows::core::HSTRING;
use windows::Win32::Foundation::{HWND, SIZE};
use windows::Win32::Graphics::Gdi::{
    DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, DIB_RGB_COLORS, HBITMAP, HGDIOBJ,
};
use windows::Win32::Storage::FileSystem::{GetDriveTypeW, FILE_ATTRIBUTE_REPARSE_POINT};
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FOLDERID_AppsFolder, FileOpenDialog, IFileOpenDialog, IShellItemImageFactory,
    SHCreateItemFromParsingName, SHCreateItemInKnownFolder, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM,
    FOS_NODEREFERENCELINKS, FOS_PATHMUSTEXIST, KF_FLAG_DEFAULT, SIGDN_FILESYSPATH,
    SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY, SIIGBF_INCACHEONLY,
};
use windows_core::PCWSTR;

const APPS_FOLDER: &str = "shell:AppsFolder\\";
const DRIVE_FIXED: u32 = 3;

pub fn pick_file(owner: HWND, title: &str, filter: &str) -> Option<String> {
    let title = HSTRING::from(title);
    let filter = HSTRING::from(filter);
    let spec = COMDLG_FILTERSPEC {
        pszName: PCWSTR(filter.as_ptr()),
        pszSpec: windows::core::w!("*.exe;*.lnk"),
    };
    // SAFETY: Called in the UI COM apartment. Strings and filter storage outlive
    // each COM call. The returned task-allocator string is copied before freeing.
    unsafe {
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let options = dialog.GetOptions().ok()?;
        dialog
            .SetOptions(
                options
                    | FOS_FILEMUSTEXIST
                    | FOS_FORCEFILESYSTEM
                    | FOS_PATHMUSTEXIST
                    | FOS_NODEREFERENCELINKS,
            )
            .ok()?;
        dialog.SetTitle(&title).ok()?;
        dialog.SetFileTypes(&[spec]).ok()?;
        dialog.Show(Some(owner)).ok()?;
        let path = dialog
            .GetResult()
            .ok()?
            .GetDisplayName(SIGDN_FILESYSPATH)
            .ok()?;
        let copied = path.to_string().ok();
        CoTaskMemFree(Some(path.0.cast()));
        copied
    }
}

fn local_icon_file(path: &str) -> bool {
    let Some(root) = path.get(..3) else {
        return false;
    };
    let root = HSTRING::from(root);
    // SAFETY: The validated absolute drive prefix is a live null-terminated string.
    if unsafe { GetDriveTypeW(&root) } != DRIVE_FIXED {
        return false;
    }
    // Check ancestors first. Don't walk through directory reparse points as part of icon preview.
    let path = Path::new(path);
    let mut parents: Vec<_> = path.ancestors().collect();
    parents.reverse();
    parents.into_iter().all(|part| {
        std::fs::symlink_metadata(part)
            .is_ok_and(|meta| meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0)
    })
}

struct IconBitmap(HBITMAP);

impl Drop for IconBitmap {
    fn drop(&mut self) {
        // SAFETY: GetImage returned a bitmap owned by this wrapper. It is never selected into a DC.
        unsafe {
            let _ = DeleteObject(HGDIOBJ(self.0 .0));
        }
    }
}

/// For local shortcuts use only cached artwork, without resolving their targets.
pub fn load_icon(target: &AppTarget, px: u32) -> Option<Bitmap> {
    if target.trust() != Trust::Trusted || target.is_unc() || !ICON_SIZES_PX.contains(&px) {
        return None;
    }
    let path = target.value();
    let package = path
        .get(..APPS_FOLDER.len())
        .is_some_and(|p| p.eq_ignore_ascii_case(APPS_FOLDER));
    let extension = Path::new(path).extension().and_then(|ext| ext.to_str()).unwrap_or("");
    let shortcut = extension.eq_ignore_ascii_case("lnk");
    if !package && (!(shortcut || extension.eq_ignore_ascii_case("exe")) || !local_icon_file(path)) {
        return None;
    }
    if crate::gamemode::background_paused() {
        return None;
    }
    // SAFETY: The callback runs in a COM-initialized worker. Target was validated
    // by the core. The bitmap has a unique owner and GDI outputs have bounded capacity.
    unsafe {
        let factory: IShellItemImageFactory = if package {
            SHCreateItemInKnownFolder(
                &FOLDERID_AppsFolder,
                KF_FLAG_DEFAULT,
                &HSTRING::from(&path[APPS_FOLDER.len()..]),
            )
            .ok()?
        } else {
            SHCreateItemFromParsingName(&HSTRING::from(path), None).ok()?
        };
        let mut flags = SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK;
        if shortcut || (package && crate::apps::cached_display_name(path).is_none()) {
            flags |= SIIGBF_INCACHEONLY;
        }
        let handle = IconBitmap(
            factory
                .GetImage(
                    SIZE {
                        cx: px as i32,
                        cy: px as i32,
                    },
                    flags,
                )
                .ok()?,
        );
        let mut bitmap = BITMAP::default();
        let got = GetObjectW(
            HGDIOBJ(handle.0 .0),
            std::mem::size_of::<BITMAP>() as i32,
            Some((&mut bitmap as *mut BITMAP).cast()),
        );
        if got == 0 || !(1..=512).contains(&bitmap.bmWidth) || !(1..=512).contains(&bitmap.bmHeight)
        {
            return None;
        }
        let (w, h) = (bitmap.bmWidth as u32, bitmap.bmHeight as u32);
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: bitmap.bmWidth,
                biHeight: -bitmap.bmHeight,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bgra = vec![0; (w * h * 4) as usize];
        let dc = GetDC(None);
        if dc.0.is_null() {
            return None;
        }
        let copied = GetDIBits(
            dc,
            handle.0,
            0,
            h,
            Some(bgra.as_mut_ptr().cast()),
            &mut info,
            DIB_RGB_COLORS,
        );
        let _ = ReleaseDC(None, dc);
        if copied != h as i32 {
            return None;
        }
        if bgra.as_chunks::<4>().0.iter().all(|pixel| pixel[3] == 0) {
            return None;
        }
        Some(icons::fit(Bitmap { w, h, bgra }, px))
    }
}

use nacre_core::monitor::MonitorRect;
use windows::Win32::Foundation::{HINSTANCE, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CombineRgn, CreateRectRgn, GetSysColorBrush, SetWindowRgn, COLOR_WINDOW, RGN_ERROR, RGN_OR,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::*;

pub struct OwnedWindow(HWND);

impl OwnedWindow {
    pub fn create(
        class: PCWSTR,
        title: PCWSTR,
        proc: WNDPROC,
        ex: WINDOW_EX_STYLE,
        style: WINDOW_STYLE,
        bounds: MonitorRect,
        owner: Option<HWND>,
    ) -> windows_core::Result<Self> {
        // SAFETY: Class names and WndProc are static. The title survives the synchronous
        // creation. No user data pointer is transferred through this call.
        unsafe {
            let module: HINSTANCE = GetModuleHandleW(None)?.into();
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: proc,
                hInstance: module,
                lpszClassName: class,

                hCursor: LoadCursorW(None, IDC_ARROW)?,
                hbrBackground: if ex.0 & WS_EX_NOREDIRECTIONBITMAP.0 == 0 {
                    GetSysColorBrush(COLOR_WINDOW)
                } else {
                    Default::default()
                },
                ..Default::default()
            });
            CreateWindowExW(
                ex,
                class,
                title,
                style,
                bounds.left,
                bounds.top,
                bounds.right.saturating_sub(bounds.left),
                bounds.bottom.saturating_sub(bounds.top),
                owner,
                None,
                Some(module),
                None,
            )
            .map(Self)
        }
    }

    pub fn hwnd(&self) -> HWND {
        self.0
    }

    pub fn show(&self, visible: bool) {
        // SAFETY: This wrapper owns the live HWND on the UI thread.
        unsafe {
            let _ = ShowWindow(self.0, if visible { SW_SHOWNOACTIVATE } else { SW_HIDE });
        }
    }

    pub fn dpi(&self) -> u32 {
        // SAFETY: GetDpiForWindow borrows this wrapper's HWND.
        let dpi = unsafe { GetDpiForWindow(self.0) };
        if dpi == 0 {
            96
        } else {
            dpi
        }
    }

    pub fn place_desktop(&self, r: MonitorRect) -> windows_core::Result<()> {
        // SAFETY: Only the caller's own HWND is positioned. HWND_BOTTOM and
        // SWP_NOACTIVATE keep it in the normal, non-activating desktop band.
        unsafe {
            SetWindowPos(
                self.0,
                Some(HWND_BOTTOM),
                r.left,
                r.top,
                r.right.saturating_sub(r.left),
                r.bottom.saturating_sub(r.top),
                SWP_NOACTIVATE | SWP_NOOWNERZORDER,
            )
        }
    }

    /// Rectangles are window-relative pixels. Transfer the combined region only on success.
    pub fn clip_to(&self, rectangles: &[MonitorRect]) -> bool {
        // SAFETY: Region handles are locally owned except after SetWindowRgn succeeds.
        unsafe {
            let region = CreateRectRgn(0, 0, 0, 0);
            if region.0.is_null() {
                return false;
            }
            for rect in rectangles {
                let part = CreateRectRgn(rect.left, rect.top, rect.right, rect.bottom);
                if part.0.is_null() {
                    let _ = DeleteObject(HGDIOBJ(region.0));
                    return false;
                }
                let result = CombineRgn(Some(region), Some(region), Some(part), RGN_OR);
                let _ = DeleteObject(HGDIOBJ(part.0));
                if result == RGN_ERROR {
                    let _ = DeleteObject(HGDIOBJ(region.0));
                    return false;
                }
            }
            if SetWindowRgn(self.0, Some(region), true) == 0 {
                let _ = DeleteObject(HGDIOBJ(region.0));
                return false;
            }
        }
        true
    }
}

impl Drop for OwnedWindow {
    fn drop(&mut self) {
        // SAFETY: This is the unique owner of an HWND created on the UI thread.
        unsafe {
            let _ = DestroyWindow(self.0);
        }
    }
}

pub type IconKey = (String, u32);

pub struct IconWorker {
    pub request: std::sync::mpsc::Sender<(IconKey, AppTarget)>,
    pub reply: std::sync::mpsc::Receiver<(IconKey, Option<Bitmap>)>,
}

impl IconWorker {
    pub fn spawn(owner: HWND, message: u32) -> std::io::Result<Self> {
        use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
        let (request, work) = std::sync::mpsc::channel::<(IconKey, AppTarget)>();
        let (done, reply) = std::sync::mpsc::channel();
        let owner = owner.0 as isize;
        std::thread::Builder::new()
            .name("archyt-tile-icons".into())
            .spawn(move || {
                // SAFETY: A successful COM initialization is balanced on this same worker.
                let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
                while let Ok((key, app)) = work.recv() {
                    let bitmap = if com {
                        crate::gamemode::background_section()
                            .and_then(|_lease| load_icon(&app, key.1))
                    } else {
                        None
                    };
                    if done.send((key, bitmap)).is_err() {
                        break;
                    }
                    // SAFETY: The opaque owner HWND receives a notification with no pointer payload.
                    unsafe {
                        let _ = PostMessageW(
                            Some(HWND(owner as *mut _)),
                            message,
                            WPARAM(0),
                            LPARAM(0),
                        );
                    }
                }
                if com {
                    // SAFETY: Balances the initialization above.
                    unsafe {
                        CoUninitialize();
                    }
                }
            })?;
        Ok(Self { request, reply })
    }
}

/// Consume the WM_DROPFILES handle on the receiving window's thread.
///
/// # Safety
/// The caller must own the HDROP delivered by WM_DROPFILES to this HWND.
pub unsafe fn dropped_apps(
    window: HWND,
    drop: windows::Win32::UI::Shell::HDROP,
    limit: usize,
) -> (Option<windows::Win32::Foundation::POINT>, Vec<AppTarget>) {
    use windows::Win32::Graphics::Gdi::ClientToScreen;
    use windows::Win32::UI::Shell::{DragFinish, DragQueryFileW, DragQueryPoint, HDROP};
    struct DropFiles(HDROP);
    impl Drop for DropFiles {
        fn drop(&mut self) {
            // SAFETY: WM_DROPFILES transferred this handle to the receiver.
            unsafe {
                DragFinish(self.0);
            }
        }
    }
    let files = DropFiles(drop);
    // SAFETY: The message-owned handle stays alive during every query. Win32
    // writes at most the provided buffer length, including the terminator.
    unsafe {
        let mut point = windows::Win32::Foundation::POINT::default();
        let screen = (DragQueryPoint(files.0, &mut point).as_bool()
            && ClientToScreen(window, &mut point).as_bool())
        .then_some(point);
        let count = DragQueryFileW(files.0, u32::MAX, None);
        let mut apps = Vec::new();
        for index in 0..count.min(nacre_core::tiles::MAX_TILES as u32) {
            if apps.len() >= limit {
                break;
            }
            let len = DragQueryFileW(files.0, index, None) as usize;
            if len == 0 || len > 2 * nacre_core::tiles::MAX_PATH_CHARS {
                continue;
            }
            let mut text = vec![0u16; len + 1];
            if DragQueryFileW(files.0, index, Some(&mut text)) as usize != len {
                continue;
            }
            if let Ok(path) = String::from_utf16(&text[..len]) {
                if let Some(app) = AppTarget::from_local_file(&path) {
                    apps.push(app);
                }
            }
        }
        (screen, apps)
    }
}
