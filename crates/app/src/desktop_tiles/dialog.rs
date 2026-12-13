use crate::prefs;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

const INPUT: i32 = 100;

enum Field<'a> {
    List {
        title: &'static str,
        names: Vec<&'a str>,
    },
    Text(&'a str, &'static str, usize, bool),
}

enum Answer {
    Index(usize),
    Name(String),
}

struct State<'a> {
    field: Field<'a>,
    answer: Option<Answer>,
}

pub fn choose(owner: HWND, title: &'static str, names: Vec<&str>) -> Option<usize> {
    match run(owner, Field::List { title, names })? {
        Answer::Index(index) => Some(index),
        Answer::Name(_) => None,
    }
}

pub fn rename(owner: HWND, name: &str) -> Option<String> {
    text(
        owner,
        "Nama ubin",
        name,
        nacre_core::tiles::MAX_NAME_CHARS,
        false,
    )
}

pub fn text(
    owner: HWND,
    title: &'static str,
    value: &str,
    limit: usize,
    allow_empty: bool,
) -> Option<String> {
    match run(owner, Field::Text(value, title, limit, allow_empty))? {
        Answer::Name(name) => Some(name),
        Answer::Index(_) => None,
    }
}

#[repr(C, align(4))]
struct Template {
    header: DLGTEMPLATE,
    trailing: [u16; 3],
}

fn run(owner: HWND, field: Field<'_>) -> Option<Answer> {
    let height = if matches!(field, Field::List { .. }) {
        205
    } else {
        62
    };
    let mut state = State {
        field,
        answer: None,
    };
    let template = Template {
        header: DLGTEMPLATE {
            style: WS_POPUP.0
                | WS_CAPTION.0
                | WS_SYSMENU.0
                | DS_CENTER as u32
                | DS_MODALFRAME as u32,
            cx: 245,
            cy: height,
            ..Default::default()
        },
        trailing: [0; 3],
    };
    // SAFETY: The template is DWORD-aligned and includes the three zero words
    // required for menu, class and title. State and template outlive the modal invocation.
    let result = unsafe {
        let module: HINSTANCE = GetModuleHandleW(None).ok()?.into();
        DialogBoxIndirectParamW(
            Some(module),
            &template.header,
            Some(owner),
            Some(proc),
            LPARAM((&mut state as *mut State<'_>) as isize),
        )
    };
    (result == 1).then_some(state.answer).flatten()
}

fn translated(text: &'static str) -> HSTRING {
    HSTRING::from(prefs::tr(text))
}

fn initialize(hwnd: HWND, state: &State<'_>) -> Option<()> {
    let (class, title, text, style, ex) = match &state.field {
        Field::List { title, .. } => (
            w!("LISTBOX"),
            translated(title),
            HSTRING::new(),
            WS_VSCROLL | WINDOW_STYLE(LBS_NOTIFY as u32 | LBS_NOINTEGRALHEIGHT as u32),
            WS_EX_CLIENTEDGE,
        ),
        Field::Text(value, title, ..) => (
            w!("EDIT"),
            translated(title),
            HSTRING::from(*value),
            WINDOW_STYLE(ES_AUTOHSCROLL as u32),
            WS_EX_CLIENTEDGE,
        ),
    };
    // SAFETY: Standard control classes copy their title strings. Dialog HWND is live.
    // Listbox copies each string from its synchronous LB_ADDSTRING message.
    unsafe {
        SetWindowTextW(hwnd, PCWSTR(title.as_ptr())).ok()?;
        let mut bounds = RECT::default();
        GetClientRect(hwnd, &mut bounds).ok()?;
        let w = bounds.right.max(150);
        let h = bounds.bottom.max(62);
        let input_h = if matches!(state.field, Field::List { .. }) {
            h - 52
        } else {
            25
        };
        let input = CreateWindowExW(
            ex,
            class,
            PCWSTR(text.as_ptr()),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | style,
            10,
            10,
            w - 20,
            input_h,
            Some(hwnd),
            Some(HMENU(INPUT as *mut _)),
            None,
            None,
        )
        .ok()?;
        match &state.field {
            Field::List { names, .. } => {
                for name in names {
                    let value = HSTRING::from(*name);
                    if SendMessageW(
                        input,
                        LB_ADDSTRING,
                        None,
                        Some(LPARAM(value.as_ptr() as isize)),
                    )
                    .0 < 0
                    {
                        return None;
                    }
                }
                let _ = SendMessageW(input, LB_SETCURSEL, Some(WPARAM(0)), None);
            }
            Field::Text(_, _, limit, _) => {
                const EM_SETLIMITTEXT: u32 = 0x00c5;
                let _ = SendMessageW(input, EM_SETLIMITTEXT, Some(WPARAM(limit * 2)), None);
            }
        }
        for (id, left, label, button) in [
            (1, w - 170, translated("OK"), BS_DEFPUSHBUTTON),
            (2, w - 87, translated("Batal"), BS_PUSHBUTTON),
        ] {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("BUTTON"),
                PCWSTR(label.as_ptr()),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(button as u32),
                left,
                h - 34,
                77,
                24,
                Some(hwnd),
                Some(HMENU(id as *mut _)),
                None,
                None,
            )
            .ok()?;
        }
    }
    Some(())
}

unsafe extern "system" fn proc(hwnd: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> isize {
    // SAFETY: DialogBoxIndirectParamW supplies the State pointer from run() while
    // that call is on the stack. Messages are handled synchronously on the UI thread.
    unsafe {
        match message {
            WM_INITDIALOG => {
                let state = lp.0 as *mut State<'_>;
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, state as isize);
                if initialize(hwnd, &*state).is_none() {
                    let _ = EndDialog(hwnd, 0);
                }
                1
            }
            WM_COMMAND => {
                let id = wp.0 & 0xffff;
                if id == 2 {
                    let _ = EndDialog(hwnd, 0);
                    return 1;
                }
                if id != 1 && !(id == INPUT as usize && wp.0 >> 16 == LBN_DBLCLK as usize) {
                    return 0;
                }
                let state = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut State<'_>;
                if state.is_null() {
                    return 0;
                }
                let Ok(input) = GetDlgItem(Some(hwnd), INPUT) else {
                    return 0;
                };
                let answer = match &(*state).field {
                    Field::List { names, .. } => {
                        let index = SendMessageW(input, LB_GETCURSEL, None, None).0;
                        usize::try_from(index)
                            .ok()
                            .filter(|&i| i < names.len())
                            .map(Answer::Index)
                    }
                    Field::Text(_, _, limit, allow_empty) => {
                        let mut buffer = vec![0u16; limit * 2 + 1];
                        let len = GetWindowTextW(input, &mut buffer).max(0) as usize;
                        let value = String::from_utf16_lossy(&buffer[..len]);
                        if *allow_empty {
                            Some(Answer::Name(value))
                        } else {
                            let name = nacre_core::tiles::sanitize_name(&value);
                            (!name.is_empty()).then_some(Answer::Name(name))
                        }
                    }
                };
                if answer.is_some() {
                    (*state).answer = answer;
                    let _ = EndDialog(hwnd, 1);
                }
                1
            }
            WM_CLOSE => {
                let _ = EndDialog(hwnd, 0);
                1
            }
            _ => 0,
        }
    }
}
