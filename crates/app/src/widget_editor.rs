use nacre_core::widget_data;
use std::ffi::c_void;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::*;

const ID_EDIT: usize = 10;
const ID_SAVE: usize = 11;
const ID_CANCEL: usize = 12;
const EM_SETLIMITTEXT: u32 = 0x00C5;

#[derive(Clone, Copy)]
enum Kind {
    Notes,
    Events,
}

struct State {
    edit: HWND,
    kind: Kind,
    dpi: f32,
    initial: String,
}

fn data_path(kind: Kind) -> PathBuf {
    crate::paths::config_dir().join(match kind {
        Kind::Notes => "notes.txt",
        Kind::Events => "events.txt",
    })
}

fn initial_text(kind: Kind) -> Result<String, String> {
    let path = data_path(kind);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(String::new()),
        Err(error) => return Err(error.to_string()),
    };
    if text.len() > widget_data::MAX_NOTE_BYTES {
        return Err("file melewati batas 64 KiB".into());
    }
    match kind {
        Kind::Notes => widget_data::validate_note(&text).map_err(|error| error.to_string())?,
        Kind::Events => {
            widget_data::parse_events(&text).map_err(|error| error.to_string())?;
        }
    }
    Ok(text)
}

fn save_atomic(path: &std::path::Path, text: &str) -> std::io::Result<()> {
    fs::create_dir_all(path.parent().unwrap_or_else(|| std::path::Path::new(".")))?;
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let temp = path.with_file_name(format!(
        "{}.{}-{nonce}.tmp",
        path.file_name().and_then(|n| n.to_str()).unwrap_or("notes"),
        std::process::id()
    ));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    drop(file);
    if let Err(error) = fs::rename(&temp, path) {
        let _ = fs::remove_file(temp);
        return Err(error);
    }
    Ok(())
}

fn read_edit(edit: HWND) -> Option<String> {
    // SAFETY: edit is the live EDIT child HWND retained by the window state.
    let length = unsafe { GetWindowTextLengthW(edit) };
    if length < 0 || length as usize > widget_data::MAX_NOTE_BYTES {
        return None;
    }
    let mut buffer = vec![0u16; length as usize + 1];
    // SAFETY: buffer is writable and sized to the reported text length plus terminator.
    let got = unsafe { GetWindowTextW(edit, &mut buffer) };
    if got < 0 {
        return None;
    }
    String::from_utf16(&buffer[..got as usize]).ok()
}

pub fn open(owner: HWND, events: bool) {
    // SAFETY: this function runs on the UI thread and owner is the widget HWND received from its callback.
    unsafe {
        let instance: HINSTANCE = match GetModuleHandleW(None) {
            Ok(h) => h.into(),
            Err(_) => return,
        };
        let class = w!("ArchytLocalWidgetEditor");
        let _ = RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: instance,
            lpszClassName: class,
            hCursor: LoadCursorW(None, IDC_IBEAM).unwrap_or_default(),
            ..Default::default()
        });
        let dpi = GetDpiForWindow(owner).max(96) as f32 / 96.0;
        let kind = if events { Kind::Events } else { Kind::Notes };
        let initial = match initial_text(kind) {
            Ok(text) => text,
            Err(error) => {
                let message = HSTRING::from(
                    crate::prefs::tr("File lokal rusak atau tidak valid: {error}")
                        .replace("{error}", &error),
                );
                // SAFETY: the temporary string buffers stay live through this synchronous notification.
                let _ = MessageBoxW(
                    Some(owner),
                    PCWSTR(message.as_ptr()),
                    w!("ARCHYT"),
                    MB_OK | MB_ICONWARNING,
                );
                return;
            }
        };
        let title = HSTRING::from(crate::prefs::tr(if events {
            "Acara lokal"
        } else {
            "Catatan tempel"
        }));
        let state = Box::new(State {
            edit: HWND::default(),
            kind,
            dpi,
            initial,
        });
        let raw = Box::into_raw(state);
        let window = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            class,
            PCWSTR(title.as_ptr()),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            (500.0 * dpi) as i32,
            (430.0 * dpi) as i32,
            Some(owner),
            None,
            Some(instance),
            Some(raw.cast::<c_void>()),
        );
        let Ok(window) = window else {
            drop(Box::from_raw(raw));
            return;
        };
        let _ = SetForegroundWindow(window);
    }
}

// SAFETY: Win32 invokes this callback on the editor's owning UI thread with the standard message parameters.
unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_NCCREATE {
        // SAFETY: WM_NCCREATE supplies a valid CREATESTRUCTW pointer in lparam.
        let create = &*(lp.0 as *const CREATESTRUCTW);
        let state = create.lpCreateParams as *mut State;
        let _ = SetWindowLongPtrW(hwnd, GWLP_USERDATA, state as isize);
        return DefWindowProcW(hwnd, msg, wp, lp);
    }
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut State;
    match msg {
        WM_CREATE if !ptr.is_null() => {
            // SAFETY: ptr is the State pointer installed during WM_NCCREATE and lives until WM_NCDESTROY.
            let state = &mut *ptr;
            let d = state.dpi;
            let mut rect = RECT::default();
            let _ = GetClientRect(hwnd, &mut rect);
            let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
            let edit = CreateWindowExW(
                WS_EX_CLIENTEDGE,
                w!("EDIT"),
                w!(""),
                WINDOW_STYLE(
                    WS_CHILD.0
                        | WS_VISIBLE.0
                        | WS_TABSTOP.0
                        | ES_MULTILINE as u32
                        | ES_AUTOVSCROLL as u32
                        | ES_WANTRETURN as u32
                        | WS_VSCROLL.0,
                ),
                (16.0 * d) as i32,
                (16.0 * d) as i32,
                width - (32.0 * d) as i32,
                height - (78.0 * d) as i32,
                Some(hwnd),
                Some(HMENU(ID_EDIT as *mut c_void)),
                None,
                None,
            );
            let Ok(edit) = edit else {
                let body = HSTRING::from(crate::prefs::tr("Editor lokal tidak dapat dibuka."));
                // SAFETY: the message buffer is live for the synchronous call and hwnd is the new editor window.
                let _ = MessageBoxW(Some(hwnd), PCWSTR(body.as_ptr()), w!("ARCHYT"), MB_OK | MB_ICONERROR);
                let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
                return LRESULT(0);
            };
            state.edit = edit;
            let content = HSTRING::from(state.initial.clone());
            let _ = SetWindowTextW(edit, PCWSTR(content.as_ptr()));
            let limit = widget_data::MAX_NOTE_BYTES.min(u32::MAX as usize);
            let _ = SendMessageW(edit, EM_SETLIMITTEXT, Some(WPARAM(limit)), Some(LPARAM(0)));
            let save = HSTRING::from(crate::prefs::tr("Simpan"));
            let cancel = HSTRING::from(crate::prefs::tr("Batal"));
            let button_w = (104.0 * d) as i32;
            let button_h = (30.0 * d) as i32;
            let y = height - button_h - (12.0 * d) as i32;
            let _ = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("BUTTON"),
                PCWSTR(save.as_ptr()),
                WINDOW_STYLE(WS_CHILD.0 | WS_VISIBLE.0 | WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32),
                width - 2 * button_w - (28.0 * d) as i32,
                y,
                button_w,
                button_h,
                Some(hwnd),
                Some(HMENU(ID_SAVE as *mut c_void)),
                None,
                None,
            );
            let _ = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("BUTTON"),
                PCWSTR(cancel.as_ptr()),
                WINDOW_STYLE(WS_CHILD.0 | WS_VISIBLE.0 | WS_TABSTOP.0 | BS_PUSHBUTTON as u32),
                width - button_w - (16.0 * d) as i32,
                y,
                button_w,
                button_h,
                Some(hwnd),
                Some(HMENU(ID_CANCEL as *mut c_void)),
                None,
                None,
            );
            LRESULT(0)
        }
        WM_COMMAND if !ptr.is_null() => {
            // SAFETY: ptr remains owned by this HWND until its WM_NCDESTROY message.
            let state = &*ptr;
            match wp.0 & 0xffff {
                ID_SAVE => {
                    if let Some(text) = read_edit(state.edit) {
                        let valid = match state.kind {
                            Kind::Notes => widget_data::validate_note(&text).map(|_| text.clone()),
                            Kind::Events => widget_data::parse_events(&text)
                                .and_then(|events| widget_data::encode_events(&events)),
                        };
                        if let Ok(text) = valid {
                            if let Err(error) = save_atomic(&data_path(state.kind), &text) {
                                let body = HSTRING::from(
                                    crate::prefs::tr("Gagal menyimpan: {error}")
                                        .replace("{error}", &error.to_string()),
                                );
                                // SAFETY: the message buffer stays live through the synchronous call and hwnd is the live editor.
                                let _ = MessageBoxW(
                                    Some(hwnd),
                                    PCWSTR(body.as_ptr()),
                                    w!("ARCHYT"),
                                    MB_OK | MB_ICONERROR,
                                );
                            } else {
                                crate::widgets::refresh_local_files();
                                let _ = DestroyWindow(hwnd);
                            }
                        } else {
                            let body = HSTRING::from(crate::prefs::tr(
                                "Isi tidak valid atau melewati batas 64 KiB; file tidak diubah.",
                            ));
                            // SAFETY: the message buffer stays live through the synchronous call and hwnd is the live editor.
                            let _ = MessageBoxW(
                                Some(hwnd),
                                PCWSTR(body.as_ptr()),
                                w!("ARCHYT"),
                                MB_OK | MB_ICONWARNING,
                            );
                        }
                    }
                }
                ID_CANCEL => {
                    let _ = DestroyWindow(hwnd);
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_NCDESTROY => {
            let result = DefWindowProcW(hwnd, msg, wp, lp);
            // SAFETY: ptr was allocated by Box::into_raw for this HWND and is freed exactly once here.
            if !ptr.is_null() {
                let _ = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                drop(Box::from_raw(ptr));
            }
            result
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
