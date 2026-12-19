use crate::dock::pins;
use crate::popup::Popup;
use crate::{motion, paths, prefs, settings_win, spotlight, traymenu};
use nacre_platform::apps::{self, App};
use nacre_platform::icons;
use nacre_platform::text::{measure, render, render_face, Style, ICON_FACE};
use nacre_platform::tray::{self, TrayApp};
use nacre_platform::{input, launch, sys};
use nacre_ui::gfx::Gfx;
use nacre_ui::glass::{GlassParams, Tier};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use windows::core::w;
use crate::power::Power;
use windows::UI::Color;
use windows::UI::Composition::{CompositionDrawingSurface, CompositionStretch, Compositor, ContainerVisual, SpriteVisual};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, GetKeyboardState, SendInput, ToUnicode, TrackMouseEvent, INPUT, INPUT_0,
    INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, TME_LEAVE, TRACKMOUSEEVENT, VIRTUAL_KEY, VK_BACK,
    VK_CONTROL, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_MENU, VK_RETURN, VK_RIGHT, VK_SHIFT, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_numerics::{Vector2, Vector3};

const WM_DISMISS: u32 = WM_APP + 155;
const WM_APPS_READY: u32 = WM_APP + 156;
const WM_WIN_TOGGLE: u32 = WM_APP + 157;
const WM_WIN_HIDE: u32 = WM_APP + 158;
const WM_HOOK_KEY: u32 = WM_APP + 159;
const WM_WIN_PANEL: u32 = WM_APP + 162;
const WM_CONTENT_READY: u32 = WM_APP + 160;
const WM_MOUSELEAVE_START: u32 = 0x02A3;
const COLS: usize = 4;
const ROWS: usize = 3;
const PER_PAGE: usize = COLS * ROWS;
const MAX_TRAY_ICONS: usize = 6;

static KEY_HOOK: AtomicIsize = AtomicIsize::new(0);
static KEY_CTL: AtomicIsize = AtomicIsize::new(0);
static POPUP_HWND: AtomicIsize = AtomicIsize::new(0);
static WIN_HELD: AtomicBool = AtomicBool::new(false);
static WIN_SOLO: AtomicBool = AtomicBool::new(false);
static OPEN_FLAG: AtomicBool = AtomicBool::new(false);

type Rect = (f32, f32, f32, f32);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Hit {
    Search,
    ClearSearch,
    OpenSpotlight,
    App(usize),
    Tray(usize),
    AllTray,
    Explorer,
    WinSettings,
    ArchytSettings,
    Lock,
    Power(Power),
}

struct Content {
    tray: Option<Vec<TrayApp>>,
    icons: Vec<(String, Option<icons::Bitmap>)>,
}

struct State {
    popup: Popup,
    comp: Compositor,
    gfx: Gfx,
    dpi: f32,
    anchor: (i32, i32),
    all_apps: Vec<App>,
    apps: Vec<App>,
    tray: Vec<TrayApp>,
    query: String,
    sel: Option<usize>,
    scroll_row: usize,
    hover: Option<Hit>,
    pending_power: Option<Power>,
    hits: Vec<(Rect, Hit)>,
    icons: HashMap<String, Option<CompositionDrawingSurface>>,
    content: Option<std::sync::mpsc::Receiver<Content>>,
    refresh_tray: bool,
    missing_icons: Vec<(String, String, i32)>,
    tracking: bool,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    static SHORTCUT_KEYS: Cell<u8> = const { Cell::new(0) };
    static MASK_WIN_RELEASE: Cell<bool> = const { Cell::new(false) };
    static COMP: RefCell<Option<Compositor>> = const { RefCell::new(None) };
}

pub fn cancel_win_solo() {
    WIN_SOLO.store(false, Ordering::Relaxed);
}

pub fn init(comp: &Compositor) -> windows_core::Result<()> {
    unsafe {
        let hi: HINSTANCE = GetModuleHandleW(None)?.into();
        let class = w!("ArchytStartKeyCtl");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(ctl_proc), hInstance: hi, lpszClassName: class, ..Default::default() });
        let ctl = CreateWindowExW(WINDOW_EX_STYLE(0), class, w!("archyt-start-key"), WS_POPUP, 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(hi), None)?;
        KEY_CTL.store(ctl.0 as isize, Ordering::Relaxed);
        COMP.with(|c| *c.borrow_mut() = Some(comp.clone()));
        resume_after_game();
    }
    Ok(())
}


pub fn pause_for_game() {
    with(|s| { s.content = None; });
    shutdown();
    WIN_HELD.store(false, Ordering::Relaxed);
    WIN_SOLO.store(false, Ordering::Relaxed);
    hide();
}

pub fn resume_after_game() {
    if KEY_CTL.load(Ordering::Relaxed) == 0 || KEY_HOOK.load(Ordering::Relaxed) != 0 {
        return;
    }
    // SAFETY: The static callback runs on the installer thread. Its module belongs to ARCHYT.
    unsafe {
        if let Ok(module) = GetModuleHandleW(None) {
            if let Ok(hook) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(win_key_proc), Some(module.into()), 0) {
                KEY_HOOK.store(hook.0 as isize, Ordering::Relaxed);
            }
        }
    }
}

pub fn shutdown() {
    SHORTCUT_KEYS.set(0);
    MASK_WIN_RELEASE.set(false);
    let h = KEY_HOOK.swap(0, Ordering::Relaxed);
    if h != 0 {
        unsafe {
            let _ = UnhookWindowsHookEx(HHOOK(h as *mut _));
        }
    }
}

fn send_vk(vk: u16, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(vk),
                wScan: 0,
                dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn ctrl_down() -> bool {
    unsafe { (GetKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0 }
}

unsafe fn fallback_vk_to_char(vk: u32, scan: u32) -> Option<char> {
    let mut state = [0u8; 256];
    let _ = GetKeyboardState(&mut state);
    if GetAsyncKeyState(VK_SHIFT.0 as i32) < 0 {
        state[VK_SHIFT.0 as usize] |= 0x80;
    }
    let mut out = [0u16; 4];
    let n = ToUnicode(vk, scan, Some(&state), &mut out, 0);
    if n == 1 {
        char::from_u32(out[0] as u32).filter(|c| !c.is_control())
    } else {
        None
    }
}

unsafe extern "system" fn win_key_proc(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code >= 0 {
        let k = &*(lp.0 as *const KBDLLHOOKSTRUCT);
        if k.flags.0 & LLKHF_INJECTED.0 == 0 {
            let msg = wp.0 as u32;
            let down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
            let up = msg == WM_KEYUP || msg == WM_SYSKEYUP;
            let vk = k.vkCode as u16;
            let is_win = vk == 0x5B || vk == 0x5C;
            let ctl = KEY_CTL.load(Ordering::Relaxed);

            let bit = match vk {
                0x51 => 1, // Q
                0x53 => 2, // S
                0x41 => 4, // A
                _ => 0,
            };
            if SHORTCUT_KEYS.get() & bit != 0 {
                if up {
                    SHORTCUT_KEYS.set(SHORTCUT_KEYS.get() & !bit);
                }
                return LRESULT(1);
            }
            if down && bit != 0 && ctl != 0 && WIN_HELD.load(Ordering::Relaxed)
                && GetAsyncKeyState(VK_CONTROL.0 as i32) >= 0
                && GetAsyncKeyState(VK_SHIFT.0 as i32) >= 0
                && GetAsyncKeyState(VK_MENU.0 as i32) >= 0
                && PostMessageW(Some(HWND(ctl as *mut _)), WM_WIN_PANEL, WPARAM(vk as usize), LPARAM(0)).is_ok()
            {
                WIN_SOLO.store(false, Ordering::Relaxed);
                SHORTCUT_KEYS.set(SHORTCUT_KEYS.get() | bit);
                MASK_WIN_RELEASE.set(true);
                return LRESULT(1);
            }

            if vk == VK_ESCAPE.0 && down && crate::traymenu::is_open() && !OPEN_FLAG.load(Ordering::Relaxed) {
                if ctl != 0 {
                    let _ = PostMessageW(Some(HWND(ctl as *mut _)), WM_WIN_HIDE, WPARAM(0), LPARAM(0));
                    return LRESULT(1);
                }
            }

            if OPEN_FLAG.load(Ordering::Relaxed) && down && !is_win && ctl != 0 {
                let pop = POPUP_HWND.load(Ordering::Relaxed);
                let fg = GetForegroundWindow().0 as isize;
                if pop != 0 && fg != pop {
                    let ctrl = GetAsyncKeyState(VK_CONTROL.0 as i32) < 0;
                    let alt = GetAsyncKeyState(VK_MENU.0 as i32) < 0;
                    if !alt {
                        let nav = matches!(
                            VIRTUAL_KEY(vk),
                            VK_ESCAPE | VK_BACK | VK_RETURN | VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN
                        );
                        if nav {
                            let flags = if ctrl { 1usize } else { 0usize };
                            let _ = PostMessageW(Some(HWND(ctl as *mut _)), WM_HOOK_KEY, WPARAM(vk as usize), LPARAM(flags as isize));
                            return LRESULT(1);
                        }
                        if !ctrl {
                            if let Some(ch) = fallback_vk_to_char(k.vkCode, k.scanCode) {
                                let _ = PostMessageW(Some(HWND(ctl as *mut _)), WM_HOOK_KEY, WPARAM(0), LPARAM(ch as u32 as isize));
                                return LRESULT(1);
                            }
                        }
                    }
                }
            }

            if is_win && down {
                if !WIN_HELD.swap(true, Ordering::Relaxed) {
                    let mods = GetAsyncKeyState(VK_CONTROL.0 as i32) < 0
                        || GetAsyncKeyState(VK_SHIFT.0 as i32) < 0
                        || GetAsyncKeyState(VK_MENU.0 as i32) < 0;
                    WIN_SOLO.store(!mods, Ordering::Relaxed);
                }
            } else if !is_win && down && WIN_HELD.load(Ordering::Relaxed) {
                WIN_SOLO.store(false, Ordering::Relaxed);
            } else if is_win && up {
                WIN_HELD.store(false, Ordering::Relaxed);
                let solo = WIN_SOLO.swap(false, Ordering::Relaxed);
                if (MASK_WIN_RELEASE.replace(false) || solo) && ctl != 0 {
                    let seq = [send_vk(0xE8, false), send_vk(0xE8, true), send_vk(vk, true)];
                    SendInput(&seq, std::mem::size_of::<INPUT>() as i32);
                    if !solo { return LRESULT(1); }
                    let trigger = if crate::perf::enabled() { k.time as usize } else { 0 };
                    let _ = PostMessageW(Some(HWND(ctl as *mut _)), WM_WIN_TOGGLE, WPARAM(trigger), LPARAM(0));
                    return LRESULT(1);
                }
            }
        }
    }
    CallNextHookEx(None, code, wp, lp)
}

unsafe extern "system" fn ctl_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let _dispatch = crate::perf::dispatch("ArchytStartKeyCtl", msg);
    match msg {
        WM_WIN_PANEL => {
            if !crate::gamemode::is_active() {
                match wp.0 {
                    0x41 => {
                        spotlight::close();
                        crate::menubar::toggle_quick_panel();
                    }
                    0x51 | 0x53 => spotlight::toggle(),
                    _ => {}
                }
            }
            LRESULT(0)
        }
        WM_WIN_TOGGLE => {
            if let Some(comp) = COMP.with(|c| c.borrow().clone()) {
                let (cx, by, dpi) = crate::dock::start_anchor().unwrap_or_else(|| {
                    let (sw, sh) = sys::screen_size();
                    let d = unsafe { GetDpiForSystem() }.max(96) as f32 / 96.0 * prefs::ui_scale();
                    (sw / 2, sh - (64.0 * d) as i32, d)
                });
                crate::perf::key_trigger(Some(wp.0 as u32));
                toggle(&comp, cx, by, dpi);
                crate::perf::key_trigger(None);
            }
            LRESULT(0)
        }
        WM_WIN_HIDE => {
            hide();
            crate::traymenu::hide();
            LRESULT(0)
        }
        WM_HOOK_KEY => {
            let vk = wp.0 as u16;
            if vk == 0 {
                if let Some(ch) = char::from_u32(lp.0 as u32) {
                    on_char_input(ch);
                }
            } else {
                on_key_down(vk, lp.0 != 0);
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

fn with<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    STATE.with(|c| c.try_borrow_mut().ok().and_then(|mut b| b.as_mut().map(f)))
}

pub fn is_open() -> bool {
    OPEN_FLAG.load(Ordering::Relaxed)
}

pub fn hide() {
    crate::perf::cancel_paint();
    if !OPEN_FLAG.swap(false, Ordering::Relaxed) {
        return;
    }
    with(|s| {
        input::end_dismiss(s.popup.hwnd.0 as isize);
        s.pending_power = None;
        s.query.clear();
        s.sel = None;
        s.popup.hide();
    });
    crate::dock::sync_visibility();
}

pub fn toggle(comp: &Compositor, center_x: i32, bottom_y: i32, dpi: f32) {
    if is_open() {
        hide();
        return;
    }
    show(comp, center_x, bottom_y, dpi);
}

fn merged_apps() -> Vec<App> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for p in pins::load(&paths::config_dir().join("pins.txt")) {
        let k = p.path.to_lowercase();
        if seen.insert(k) {
            out.push(App { name: p.name, path: p.path });
        }
    }
    let mut names: HashSet<_> = out.iter().map(|a| a.name.to_lowercase()).collect();
    for a in apps::snapshot() {
        let nl = a.name.to_lowercase();
        let pl = a.path.to_lowercase();
        if !seen.contains(&pl) && names.insert(nl) {
            seen.insert(pl);
            out.push(a);
        }
    }
    out
}

fn filter_apps(all: &[App], raw_q: &str) -> Vec<App> {
    let q = raw_q.trim().to_lowercase();
    if q.is_empty() {
        return all.to_vec();
    }
    let words: Vec<&str> = q.split_whitespace().collect();
    let mut scored: Vec<(u8, usize, App)> = Vec::new();
    for (idx, a) in all.iter().enumerate() {
        let nl = a.name.to_lowercase();
        if !words.iter().all(|w| nl.contains(w)) {
            continue;
        }
        let rank = if nl == q {
            0
        } else if nl.starts_with(&q) {
            1
        } else if nl.split(|c: char| !c.is_alphanumeric()).any(|part| part.starts_with(&q)) {
            2
        } else {
            3
        };
        scored.push((rank, idx, a.clone()));
    }
    scored.sort_by_key(|(r, idx, _)| (*r, *idx));
    scored.into_iter().map(|(_, _, a)| a).collect()
}

pub fn show(comp: &Compositor, center_x: i32, bottom_y: i32, dpi: f32) {
    let _sample = crate::perf::start_sample();
    crate::traymenu::hide();
    crate::controlcenter::close();
    crate::spotlight::close();
    crate::netmenu::close();
    let created = STATE.with(|c| c.borrow().is_some());
    if !created {
        let radius = 24.0 * dpi;
        let glass = prefs::apply(GlassParams::dark((460.0 * dpi, 510.0 * dpi), radius), &prefs::look(prefs::Role::Themed));
        let Ok(popup) = Popup::new_with(comp, w!("ArchytStartMenu"), Some(proc), WINDOW_EX_STYLE(0), glass, true) else { return };
        POPUP_HWND.store(popup.hwnd.0 as isize, Ordering::Relaxed);
        let tier = {
            let cond = sys::conditions();
            if !cond.transparency || cond.battery_saver || cond.remote_session { Tier::Solid } else { Tier::Full }
        };
        let _ = popup.panel.set_tier(tier);
        let Ok(gfx) = Gfx::shared(comp) else { return };
        let hw = popup.hwnd.0 as isize;
        if !apps::is_loaded() {
            apps::refresh(move || unsafe {
                let _ = PostMessageW(Some(HWND(hw as *mut _)), WM_APPS_READY, WPARAM(0), LPARAM(0));
            });
        }
        STATE.with(|c| {
            *c.borrow_mut() = Some(State {
                popup,
                comp: comp.clone(),
                gfx,
                dpi,
                anchor: (center_x, bottom_y),
                all_apps: Vec::new(),
                apps: Vec::new(),
                tray: Vec::new(),
                query: String::new(),
                sel: None,
                scroll_row: 0,
                hover: None,
                pending_power: None,
                hits: Vec::new(),
                icons: HashMap::new(),
                content: None,
                refresh_tray: false,
                missing_icons: Vec::new(),
                tracking: false,
            });
        });
    }
    with(|s| {
        s.dpi = dpi;
        s.anchor = (center_x, bottom_y);
        s.pending_power = None;
        s.query.clear();
        s.sel = None;
        s.scroll_row = 0;
        s.hover = None;
        let phase = crate::perf::mark();
        s.all_apps = merged_apps();
        s.apps = s.all_apps.clone();
        crate::perf::phase("apps", phase);
        let phase = crate::perf::mark();
        s.tray.clear();
        s.refresh_tray = true;
        crate::perf::phase("tray", phase);
        OPEN_FLAG.store(true, Ordering::Relaxed);
        s.place_and_draw(true);
    });
    crate::dock::sync_visibility();
}

fn on_char_input(ch: char) {
    if ch.is_control() {
        return;
    }
    with(|s| {
        if s.query.chars().count() >= 48 {
            return;
        }
        s.query.push(ch);
        s.rebuild_filter();
        let (w, h) = (s.popup.rect.2 as f32, s.popup.rect.3 as f32);
        s.draw_contents(w, h);
    });
}

fn delete_prev_word(query: &mut String) {
    let trimmed = query.trim_end().to_string();
    if let Some(pos) = trimmed.rfind(char::is_whitespace) {
        let ch_len = trimmed[pos..].chars().next().map_or(0, char::len_utf8);
        query.truncate(pos + ch_len);
    } else {
        query.clear();
    }
}

fn on_key_down(vk: u16, ctrl: bool) {
    if vk == VK_ESCAPE.0 {
        let cleared = with(|s| {
            if !s.query.is_empty() {
                s.query.clear();
                s.rebuild_filter();
                let (w, h) = (s.popup.rect.2 as f32, s.popup.rect.3 as f32);
                s.draw_contents(w, h);
                true
            } else {
                false
            }
        })
        .unwrap_or(false);
        if !cleared {
            hide();
        }
        return;
    }
    if vk == VK_BACK.0 {
        with(|s| {
            if s.query.is_empty() {
                return;
            }
            if ctrl {
                delete_prev_word(&mut s.query);
            } else {
                s.query.pop();
            }
            s.rebuild_filter();
            let (w, h) = (s.popup.rect.2 as f32, s.popup.rect.3 as f32);
            s.draw_contents(w, h);
        });
        return;
    }
    if vk == VK_RETURN.0 {
        let action = with(|s| {
            let idx = s.sel.unwrap_or(0);
            if let Some(app) = s.apps.get(idx) {
                Some(Ok(app.path.clone()))
            } else if !s.query.trim().is_empty() {
                Some(Err(()))
            } else {
                None
            }
        })
        .flatten();
        match action {
            Some(Ok(path)) => {
                hide();
                launch::open(&path);
            }
            Some(Err(())) => {
                hide();
                spotlight::toggle();
            }
            None => {}
        }
        return;
    }
    if vk == VK_LEFT.0 || vk == VK_RIGHT.0 || vk == VK_UP.0 || vk == VK_DOWN.0 {
        with(|s| {
            if s.apps.is_empty() {
                return;
            }
            let len = s.apps.len();
            let cur = s.sel.unwrap_or(0).min(len - 1);
            let next = match VIRTUAL_KEY(vk) {
                VK_LEFT => cur.saturating_sub(1),
                VK_RIGHT => (cur + 1).min(len - 1),
                VK_UP => cur.saturating_sub(COLS),
                VK_DOWN => (cur + COLS).min(len - 1),
                _ => cur,
            };
            s.sel = Some(next);
            let target_row = next / COLS;
            if target_row < s.scroll_row {
                s.scroll_row = target_row;
            } else if target_row >= s.scroll_row + ROWS {
                s.scroll_row = target_row + 1 - ROWS;
            }
            let (w, h) = (s.popup.rect.2 as f32, s.popup.rect.3 as f32);
            s.draw_contents(w, h);
        });
    }
}

fn recolor(b: &icons::Bitmap, rgb: [u8; 3]) -> Vec<u8> {
    let mut out = b.bgra.clone();
    for px in out.chunks_exact_mut(4) {
        let a = px[3] as u32;
        px[0] = (rgb[2] as u32 * a / 255) as u8;
        px[1] = (rgb[1] as u32 * a / 255) as u8;
        px[2] = (rgb[0] as u32 * a / 255) as u8;
    }
    out
}

fn fit_text(text: &str, style: &Style, max_w: f32) -> String {
    if measure(text, style).0 as f32 <= max_w {
        return text.to_string();
    }
    let mut chars: Vec<char> = text.chars().collect();
    while chars.len() > 1 {
        chars.pop();
        let cand = format!("{}\u{2026}", chars.iter().collect::<String>().trim_end());
        if measure(&cand, style).0 as f32 <= max_w {
            return cand;
        }
    }
    text.chars().take(1).collect()
}

impl State {
    fn rebuild_filter(&mut self) {
        self.apps = filter_apps(&self.all_apps, &self.query);
        self.scroll_row = 0;
        self.sel = if !self.query.trim().is_empty() && !self.apps.is_empty() { Some(0) } else { None };
    }

    fn rr(&self, parent: &ContainerVisual, r: Rect, radius: f32, c: Color) -> Option<SpriteVisual> {
        let go = || -> windows_core::Result<SpriteVisual> {
            let v = self.comp.CreateSpriteVisual()?;
            v.SetBrush(&self.comp.CreateColorBrushWithColor(c)?)?;
            v.SetSize(Vector2 { X: r.2, Y: r.3 })?;
            v.SetOffset(Vector3 { X: r.0.round(), Y: r.1.round(), Z: 0.0 })?;
            if radius > 0.5 {
                let g = self.comp.CreateRoundedRectangleGeometry()?;
                g.SetSize(Vector2 { X: r.2, Y: r.3 })?;
                g.SetCornerRadius(Vector2 { X: radius, Y: radius })?;
                let clip = self.comp.CreateGeometricClip()?;
                clip.SetGeometry(&g)?;
                v.SetClip(&clip)?;
            }
            parent.Children()?.InsertAtTop(&v)?;
            Ok(v)
        };
        go().ok()
    }

    fn put(&self, parent: &ContainerVisual, surf: &CompositionDrawingSurface, x: f32, y: f32, w: f32, h: f32, op: f32, stretch: CompositionStretch) {
        let _ = (|| -> windows_core::Result<()> {
            let b = self.comp.CreateSurfaceBrushWithSurface(surf)?;
            b.SetStretch(stretch)?;
            let v = self.comp.CreateSpriteVisual()?;
            v.SetBrush(&b)?;
            v.SetSize(Vector2 { X: w, Y: h })?;
            v.SetOffset(Vector3 { X: x.round(), Y: y.round(), Z: 0.0 })?;
            v.SetOpacity(op)?;
            parent.Children()?.InsertAtTop(&v)?;
            Ok(())
        })();
    }

    fn text(&self, parent: &ContainerVisual, s: &str, px: f32, weight: i32, rgb: [u8; 3], x: f32, y: f32, align: u8, op: f32, max_w: Option<f32>) -> f32 {
        if s.is_empty() {
            return 0.0;
        }
        let st = Style { px: px.round().max(9.0) as i32, weight };
        let shown = match max_w {
            Some(mw) => fit_text(s, &st, mw),
            None => s.to_string(),
        };
        let (tw, th) = measure(&shown, &st);
        let Some(bmp) = render(&shown, &st, tw + 2, th) else { return 0.0 };
        let Ok(surf) = self.gfx.surface_from_bgra(bmp.w, bmp.h, &recolor(&bmp, rgb)) else { return 0.0 };
        let dx = match align {
            1 => x - bmp.w as f32 / 2.0,
            2 => x - bmp.w as f32,
            _ => x,
        };
        self.put(parent, &surf, dx, y, bmp.w as f32, bmp.h as f32, op, CompositionStretch::None);
        tw as f32
    }

    fn glyph(&self, parent: &ContainerVisual, g: &str, px: f32, rgb: [u8; 3], cx: f32, cy: f32, op: f32) {
        let ipx = px.round().max(9.0) as i32;
        let box_px = (px * 1.6).round() as i32;
        let Some(bmp) = render_face(g, &Style { px: ipx, weight: 400 }, ICON_FACE, box_px, box_px) else { return };
        let Ok(surf) = self.gfx.surface_from_bgra(bmp.w, bmp.h, &recolor(&bmp, rgb)) else { return };
        self.put(parent, &surf, cx - bmp.w as f32 / 2.0, cy - bmp.h as f32 / 2.0, bmp.w as f32, bmp.h as f32, op, CompositionStretch::None);
    }

    fn icon_surf(&mut self, path: &str, px: i32) -> Option<CompositionDrawingSurface> {
        let key = format!("{px}|{}", path.to_lowercase());
        if let Some(v) = self.icons.get(&key) {
            return v.clone();
        }
        self.missing_icons.push((key, path.to_owned(), px));
        None
    }

    fn request_content(&mut self) {
        if self.content.is_some() || (!self.refresh_tray && self.missing_icons.is_empty()) {
            return;
        }
        let tray = self.refresh_tray;
        let requests = std::mem::take(&mut self.missing_icons);
        let hwnd = self.popup.hwnd.0 as isize;
        let (tx, rx) = std::sync::mpsc::channel();
        let worker = std::thread::Builder::new().name("archyt-start-content".into()).spawn(move || {
            let content = nacre_platform::gamemode::background_section().map(|_active| {
                use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
                // SAFETY: initialize the new worker's COM apartment and balance success on this thread.
                let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
                let tray = tray.then(tray::running);
                let icons = requests.into_iter().map(|(key, path, px)| {
                    let bitmap = icons::load(&path, px).map(|b| icons::fit(b, px as u32));
                    (key, bitmap)
                }).collect();
                if com {
                    // SAFETY: paired with this worker's successful CoInitializeEx.
                    unsafe { CoUninitialize() };
                }
                Content { tray, icons }
            });
            if tx.send(content.unwrap_or(Content { tray: None, icons: Vec::new() })).is_ok() {
                // SAFETY: the message carries no pointers or transferred ownership.
                unsafe { let _ = PostMessageW(Some(HWND(hwnd as *mut _)), WM_CONTENT_READY, WPARAM(0), LPARAM(0)); }
            }
        });
        if worker.is_ok() {
            self.refresh_tray = false;
            self.content = Some(rx);
        }
    }

    fn receive_content(&mut self) {
        let Some(result) = self.content.as_ref().map(|rx| rx.try_recv()) else { return };
        if matches!(result, Err(std::sync::mpsc::TryRecvError::Empty)) { return; }
        self.content = None;
        if let Ok(result) = result {
            if let Some(tray) = result.tray {
                if !self.refresh_tray { self.tray = tray; }
            }
            if self.icons.len() + result.icons.len() > 260 { self.icons.clear(); }
            for (key, bitmap) in result.icons {
                let surface = bitmap.and_then(|b| self.gfx.surface_from_bgra(b.w, b.h, &b.bgra).ok());
                self.icons.insert(key, surface);
            }
            if self.popup.is_visible() && !crate::gamemode::is_active() {
                self.draw_contents(self.popup.rect.2 as f32, self.popup.rect.3 as f32);
            }
        }
    }

    fn place_and_draw(&mut self, animate: bool) {
        let phase = crate::perf::mark();
        let d = self.dpi;
        let radius = 24.0 * d;
        let look = prefs::look(prefs::Role::Themed);
        let _ = self.popup.panel.set_params(prefs::apply(GlassParams::dark((10.0, 10.0), radius), &look));
        let _ = self.popup.panel.set_radius(radius);

        let w = (464.0 * d).round();
        let h = (516.0 * d).round();
        let (sw, sh) = sys::screen_size();
        let (wi, hi) = (w as i32, h as i32);
        let px = (self.anchor.0 - wi / 2).clamp(10, (sw - wi - 10).max(10));
        let py = (self.anchor.1 - hi - (10.0 * d) as i32).clamp(10, (sh - hi - 10).max(10));
        let _ = self.popup.set_rect(px, py, wi, hi);
        self.draw_contents(w, h);
        if animate {
            crate::perf::phase("layout", phase);
            let show = crate::perf::mark();
            self.popup.show_active();
            crate::perf::phase("show", show);
            crate::perf::visible(self.popup.hwnd);
            crate::topmost::request_raise();
            let pop_x = (self.anchor.0 - px).clamp(24, (wi - 24).max(24)) as f32;
            let _ = motion::pop_in(&self.comp, self.popup.root(), Vector3 { X: pop_x, Y: h, Z: 0.0 }, 0.88, 1.02, 0, 220);
        }
        input::begin_dismiss((px, py, px + wi, py + hi), self.popup.hwnd.0 as isize, self.popup.hwnd.0 as isize, WM_DISMISS);
    }

    fn draw_contents(&mut self, w: f32, h: f32) {
        self.missing_icons.clear();
        let d = self.dpi;
        let content = self.popup.content.clone();
        if let Ok(k) = content.Children() {
            let _ = k.RemoveAll();
        }
        self.hits.clear();
        let look = prefs::look(prefs::Role::Themed);
        let fg = look.fg;
        let sep_c = Color { A: if look.dark { 28 } else { 22 }, R: fg[0], G: fg[1], B: fg[2] };
        let soft_bg = |alpha: u8| Color { A: alpha, R: fg[0], G: fg[1], B: fg[2] };

        // 1. Live Search Bar (always ready for immediate typing)
        let sr: Rect = (18.0 * d, 16.0 * d, w - 36.0 * d, 38.0 * d);
        let has_q = !self.query.is_empty();
        let sr_a = if has_q || self.hover == Some(Hit::Search) { 38 } else { 28 };
        let _ = self.rr(&content, sr, 19.0 * d, soft_bg(sr_a));
        let acc = prefs::accent_c(if has_q { 235 } else { 150 });
        let _ = self.rr(&content, (sr.0 + 36.0 * d, sr.1 + sr.3 - 2.0 * d, sr.2 - 72.0 * d, 1.5 * d), 1.0 * d, acc);
        self.glyph(&content, "\u{E721}", 13.5 * d, fg, sr.0 + 20.0 * d, sr.1 + sr.3 / 2.0, if has_q { 0.95 } else { 0.75 });
        if has_q {
            let max_qw = sr.2 - 76.0 * d;
            let tw = self.text(&content, &self.query, 13.0 * d, 500, fg, sr.0 + 38.0 * d, sr.1 + 9.5 * d, 0, 1.0, Some(max_qw));
            let caret_x = (sr.0 + 40.0 * d + tw).min(sr.0 + sr.2 - 36.0 * d);
            let _ = self.rr(&content, (caret_x, sr.1 + 10.0 * d, 1.8 * d, 18.0 * d), 1.0 * d, prefs::accent_c(240));
            let clr_r: Rect = (sr.0 + sr.2 - 32.0 * d, sr.1 + 5.0 * d, 28.0 * d, 28.0 * d);
            if self.hover == Some(Hit::ClearSearch) {
                let _ = self.rr(&content, clr_r, 14.0 * d, soft_bg(42));
            }
            self.glyph(&content, "\u{E711}", 10.5 * d, fg, clr_r.0 + clr_r.2 / 2.0, clr_r.1 + clr_r.3 / 2.0, 0.8);
            self.hits.push((clr_r, Hit::ClearSearch));
        } else {
            let _ = self.rr(&content, (sr.0 + 38.0 * d, sr.1 + 10.5 * d, 1.6 * d, 17.0 * d), 0.8 * d, prefs::accent_c(200));
            self.text(&content, prefs::tr("Ketik untuk mencari aplikasi\u{2026}"), 13.0 * d, 400, fg, sr.0 + 43.0 * d, sr.1 + 10.0 * d, 0, 0.65, Some(sr.2 - 56.0 * d));
        }
        self.hits.push((sr, Hit::Search));

        // 2. Apps Section Header
        let mut y = 68.0 * d;
        let hdr = if has_q {
            format!("{} ({})", prefs::tr("Aplikasi"), self.apps.len())
        } else {
            prefs::tr("Aplikasi").to_string()
        };
        let heading=self.popup.panel.heading_parent(&content,self.apps.len().min(ROWS*COLS)+self.tray.len());
        self.text(&heading, &hdr, 12.5 * d, 700, fg, 20.0 * d, y, 0, 0.85, None);
        let total_rows = self.apps.len().div_ceil(COLS).max(1);
        let max_scroll_row = total_rows.saturating_sub(ROWS);
        self.scroll_row = self.scroll_row.min(max_scroll_row);
        if has_q {
            let sp_lbl = format!("{} \u{203A}", prefs::tr("Cari lebih lanjut di Spotlight"));
            let st_sp = Style { px: (11.0 * d).round() as i32, weight: 600 };
            let sp_w = measure(&sp_lbl, &st_sp).0 as f32 + 16.0 * d;
            let sp_r: Rect = (w - 18.0 * d - sp_w, y - 4.0 * d, sp_w, 23.0 * d);
            if self.hover == Some(Hit::OpenSpotlight) {
                let _ = self.rr(&content, sp_r, 8.0 * d, soft_bg(32));
            }
            self.text(&content, &sp_lbl, 11.0 * d, 600, fg, w - 24.0 * d, y + 0.5 * d, 2, 0.78, None);
            self.hits.push((sp_r, Hit::OpenSpotlight));
        } else if total_rows > ROWS {
            let page_txt = format!("{}/{}", self.scroll_row + 1, max_scroll_row + 1);
            self.text(&content, &page_txt, 11.0 * d, 500, fg, w - 20.0 * d, y + 1.0 * d, 2, 0.5, None);
        }
        y += 24.0 * d;

        // 3. Apps 4x3 Grid
        let gx0 = 16.0 * d;
        let cell_w = (w - 32.0 * d) / COLS as f32;
        let cell_h = 84.0 * d;
        if self.apps.is_empty() {
            self.text(&content, prefs::tr("Tidak ada aplikasi yang cocok"), 12.5 * d, 500, fg, w / 2.0, y + 96.0 * d, 1, 0.6, Some(w - 48.0 * d));
        } else {
            let start_idx = self.scroll_row * COLS;
            let end_idx = (start_idx + PER_PAGE).min(self.apps.len());
            let app_slice: Vec<(usize, App)> = (start_idx..end_idx).map(|i| (i, self.apps[i].clone())).collect();
            let ic_px = (38.0 * d).round() as i32;
            for (slot, (idx, app)) in app_slice.into_iter().enumerate() {
                let col_i = slot % COLS;
                let row_i = slot / COLS;
                let cr: Rect = (gx0 + col_i as f32 * cell_w + 3.0 * d, y + row_i as f32 * cell_h + 2.0 * d, cell_w - 6.0 * d, cell_h - 4.0 * d);
                let selected = self.sel == Some(idx);
                let hovered = self.hover == Some(Hit::App(idx));
                if selected {
                    let _ = self.rr(&content, cr, 14.0 * d, prefs::accent_c(185));
                } else if hovered {
                    let _ = self.rr(&content, cr, 14.0 * d, soft_bg(32));
                }
                let txt_fg = if selected { [255, 255, 255] } else { fg };
                let cx = cr.0 + cr.2 / 2.0;
                if let Some(surf) = self.icon_surf(&app.path, ic_px) {
                    self.put(&content, &surf, cx - ic_px as f32 / 2.0, cr.1 + 10.0 * d, ic_px as f32, ic_px as f32, 1.0, CompositionStretch::Uniform);
                } else {
                    self.glyph(&content, "\u{E737}", 24.0 * d, txt_fg, cx, cr.1 + 29.0 * d, 0.75);
                }
                self.text(&content, &app.name, 11.5 * d, if selected { 600 } else { 500 }, txt_fg, cx, cr.1 + 54.0 * d, 1, 0.94, Some(cr.2 - 10.0 * d));
                self.hits.push((cr, Hit::App(idx)));
            }
        }
        y += ROWS as f32 * cell_h + 8.0 * d;

        // 4. Hidden Icons / Background Apps Strip
        let _ = self.rr(&content, (18.0 * d, y, w - 36.0 * d, 1.0), 0.0, sep_c);
        y += 10.0 * d;
        self.text(&content, prefs::tr("Aplikasi Latar Belakang"), 12.0 * d, 700, fg, 20.0 * d, y, 0, 0.85, None);
        let all_lbl = format!("{} ({}) \u{203A}", prefs::tr("Lihat Semua"), self.tray.len());
        let all_r: Rect = (w - 146.0 * d, y - 4.0 * d, 128.0 * d, 24.0 * d);
        if self.hover == Some(Hit::AllTray) {
            let _ = self.rr(&content, all_r, 8.0 * d, soft_bg(28));
        }
        self.text(&content, &all_lbl, 11.5 * d, 600, fg, w - 20.0 * d, y, 2, 0.75, None);
        self.hits.push((all_r, Hit::AllTray));
        y += 26.0 * d;

        if self.tray.is_empty() {
            self.text(&content, prefs::tr("Tidak ada aplikasi latar belakang"), 11.5 * d, 400, fg, 20.0 * d, y + 8.0 * d, 0, 0.55, None);
        } else {
            let tray_px = (24.0 * d).round() as i32;
            let tray_slice: Vec<(usize, TrayApp)> = self.tray.iter().take(MAX_TRAY_ICONS).cloned().enumerate().collect();
            for (idx, tapp) in tray_slice {
                let tr: Rect = (18.0 * d + idx as f32 * 44.0 * d, y, 38.0 * d, 38.0 * d);
                let hovered = self.hover == Some(Hit::Tray(idx));
                let _ = self.rr(&content, tr, 11.0 * d, soft_bg(if hovered { 42 } else { 20 }));
                if let Some(surf) = self.icon_surf(&tapp.exe, tray_px) {
                    self.put(&content, &surf, tr.0 + (tr.2 - tray_px as f32) / 2.0, tr.1 + (tr.3 - tray_px as f32) / 2.0, tray_px as f32, tray_px as f32, 1.0, CompositionStretch::Uniform);
                } else {
                    self.glyph(&content, "\u{E737}", 15.0 * d, fg, tr.0 + tr.2 / 2.0, tr.1 + tr.3 / 2.0, 0.8);
                }
                if hovered {
                    self.text(&content, &tapp.name, 11.0 * d, 500, fg, w - 20.0 * d, y + 11.0 * d, 2, 0.8, Some(w - (18.0 * d + MAX_TRAY_ICONS as f32 * 44.0 * d) - 24.0 * d));
                }
                self.hits.push((tr, Hit::Tray(idx)));
            }
        }

        // 5. Bottom Quick Links & Power Bar
        let fy = h - 46.0 * d;
        let _ = self.rr(&content, (18.0 * d, fy - 8.0 * d, w - 36.0 * d, 1.0), 0.0, sep_c);

        let quick = [
            ("\u{EC50}", "Explorer", Hit::Explorer),
            ("\u{E713}", prefs::tr("Pengaturan"), Hit::WinSettings),
            ("\u{E71D}", "ARCHYT", Hit::ArchytSettings),
        ];
        let mut qx = 16.0 * d;
        if let Some(action) = self.pending_power {
            self.text(&content, action.hint(), 12.0 * d, 600, fg, qx, fy + 8.0 * d, 0, 1.0, None);
        }
        for (gl, lbl, hk) in quick {
            if self.pending_power.is_some() { break; }
            let st = Style { px: (11.5 * d).round() as i32, weight: 500 };
            let tw = measure(lbl, &st).0 as f32;
            let bw = 32.0 * d + tw + 10.0 * d;
            let qr: Rect = (qx, fy, bw, 32.0 * d);
            if self.hover == Some(hk) {
                let _ = self.rr(&content, qr, 10.0 * d, soft_bg(32));
            }
            self.glyph(&content, gl, 12.5 * d, fg, qx + 16.0 * d, fy + 16.0 * d, 0.85);
            self.text(&content, lbl, 11.5 * d, 500, fg, qx + 29.0 * d, fy + 8.0 * d, 0, 0.88, None);
            self.hits.push((qr, hk));
            qx += bw + 4.0 * d;
        }

        let powers = [
            ("\u{E72E}", Hit::Lock, false),
            ("\u{E708}", Hit::Power(Power::Sleep), false),
            ("\u{E777}", Hit::Power(Power::Restart), false),
            ("\u{E7E8}", Hit::Power(Power::Shutdown), true),
        ];
        let mut px_btn = w - 16.0 * d - 32.0 * d;
        for (gl, hk, warn) in powers.into_iter().rev() {
            let pr: Rect = (px_btn, fy, 32.0 * d, 32.0 * d);
            let hovered = self.hover == Some(hk) || self.pending_power.is_some_and(|p| hk == Hit::Power(p));
            if hovered {
                let c = if warn { Color { A: 210, R: 255, G: 59, B: 48 } } else { soft_bg(36) };
                let _ = self.rr(&content, pr, 10.0 * d, c);
            }
            let ic_fg = if hovered && warn { [255, 255, 255] } else { fg };
            self.glyph(&content, gl, 13.0 * d, ic_fg, pr.0 + 16.0 * d, pr.1 + 16.0 * d, 0.88);
            self.hits.push((pr, hk));
            px_btn -= 34.0 * d;
        }
        self.request_content();
    }

    fn hit_at(&self, x: f32, y: f32) -> Option<Hit> {
        self.hits
            .iter()
            .find(|(r, _)| x >= r.0 && x < r.0 + r.2 && y >= r.1 && y < r.1 + r.3)
            .map(|(_, h)| *h)
    }
}

fn xy(lp: LPARAM) -> (f32, f32) {
    let x = (lp.0 & 0xFFFF) as i16 as f32;
    let y = ((lp.0 >> 16) & 0xFFFF) as i16 as f32;
    (x, y)
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let _dispatch = crate::perf::dispatch("ArchytStartMenu", msg);
    if msg == WM_PAINT { crate::perf::paint(hwnd); }
    match msg {
        WM_DISMISS => {
            hide();
            LRESULT(0)
        }
        WM_ACTIVATE => {
            if (wp.0 & 0xFFFF) == 0 && OPEN_FLAG.load(Ordering::Relaxed) {
                let _ = PostMessageW(Some(hwnd), WM_DISMISS, WPARAM(0), LPARAM(0));
            }
            LRESULT(0)
        }
        WM_CHAR => {
            let c = wp.0 as u32;
            if c >= 32 && c != 127 && !ctrl_down() {
                if let Some(ch) = char::from_u32(c) {
                    on_char_input(ch);
                }
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            on_key_down(wp.0 as u16, ctrl_down());
            LRESULT(0)
        }
        WM_CONTENT_READY => {
            with(State::receive_content);
            LRESULT(0)
        }
        WM_APPS_READY => {
            with(|s| {
                s.all_apps = merged_apps();
                s.apps = filter_apps(&s.all_apps, &s.query);
                if s.popup.is_visible() {
                    let (w, h) = (s.popup.rect.2 as f32, s.popup.rect.3 as f32);
                    s.draw_contents(w, h);
                }
            });
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let (x, y) = xy(lp);
            with(|s| {
                if !s.tracking {
                    let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                    if TrackMouseEvent(&mut t).is_ok() {
                        s.tracking = true;
                    }
                }
                let h = s.hit_at(x, y);
                if h != s.hover {
                    s.hover = h;
                    let (w, hh) = (s.popup.rect.2 as f32, s.popup.rect.3 as f32);
                    s.draw_contents(w, hh);
                }
            });
            LRESULT(0)
        }
        WM_MOUSELEAVE_START => {
            with(|s| {
                s.tracking = false;
                if s.hover.is_some() {
                    s.hover = None;
                    let (w, hh) = (s.popup.rect.2 as f32, s.popup.rect.3 as f32);
                    s.draw_contents(w, hh);
                }
            });
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wp.0 >> 16) & 0xFFFF) as i16;
            with(|s| {
                let total_rows = s.apps.len().div_ceil(COLS).max(1);
                if total_rows > ROWS {
                    let max_r = total_rows - ROWS;
                    let next = if delta < 0 { (s.scroll_row + 1).min(max_r) } else { s.scroll_row.saturating_sub(1) };
                    if next != s.scroll_row {
                        s.scroll_row = next;
                        let (w, hh) = (s.popup.rect.2 as f32, s.popup.rect.3 as f32);
                        s.draw_contents(w, hh);
                    }
                }
            });
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let (x, y) = xy(lp);
            let act = with(|s| s.hit_at(x, y)).flatten();
            if !matches!(act, Some(Hit::Power(_))) {
                with(|s| {
                    if s.pending_power.take().is_some() {
                        s.draw_contents(s.popup.rect.2 as f32, s.popup.rect.3 as f32);
                    }
                });
            }
            match act {
                Some(Hit::Search) => {
                    let _ = SetForegroundWindow(hwnd);
                }
                Some(Hit::ClearSearch) => {
                    with(|s| {
                        s.query.clear();
                        s.rebuild_filter();
                        let (w, hh) = (s.popup.rect.2 as f32, s.popup.rect.3 as f32);
                        s.draw_contents(w, hh);
                    });
                }
                Some(Hit::OpenSpotlight) => {
                    hide();
                    spotlight::toggle();
                }
                Some(Hit::App(idx)) => {
                    let path = with(|s| s.apps.get(idx).map(|a| a.path.clone())).flatten();
                    hide();
                    if let Some(p) = path {
                        launch::open(&p);
                    }
                }
                Some(Hit::Tray(idx)) => {
                    let app = with(|s| s.tray.get(idx).cloned()).flatten();
                    hide();
                    if let Some(a) = app {
                        crate::tray_open::open_or_focus(&a);
                    }
                }
                Some(Hit::AllTray) => {
                    let info = with(|s| (s.comp.clone(), s.anchor, s.dpi));
                    hide();
                    if let Some((comp, (cx, by), dpi)) = info {
                        traymenu::show(&comp, traymenu::Anchor::Above(cx, by), dpi);
                    }
                }
                Some(Hit::Explorer) => {
                    hide();
                    launch::run("explorer.exe", "");
                }
                Some(Hit::WinSettings) => {
                    hide();
                    launch::open("ms-settings:");
                }
                Some(Hit::ArchytSettings) => {
                    let comp = with(|s| s.comp.clone());
                    hide();
                    if let Some(c) = comp {
                        settings_win::open(&c);
                    }
                }
                Some(Hit::Lock) => {
                    hide();
                    launch::run("rundll32.exe", "user32.dll,LockWorkStation");
                }
                Some(Hit::Power(action)) => {
                    let confirmed = with(|s| {
                        if action.confirm(&mut s.pending_power) {
                            return true;
                        }
                        s.draw_contents(s.popup.rect.2 as f32, s.popup.rect.3 as f32);
                        false
                    });
                    if confirmed == Some(true) {
                        hide();
                        action.execute();
                    }
                }
                None => {}
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

#[cfg(test)]
mod tests {
    use super::delete_prev_word;

    #[test]
    fn delete_prev_word_handles_multibyte_whitespace() {
        let mut nbsp = String::from("hello\u{00A0}world");
        delete_prev_word(&mut nbsp);
        assert_eq!(nbsp, "hello\u{00A0}");

        let mut ideographic = String::from("foo\u{3000}bar");
        delete_prev_word(&mut ideographic);
        assert_eq!(ideographic, "foo\u{3000}");

        let mut single = String::from("onlyword");
        delete_prev_word(&mut single);
        assert_eq!(single, "");
    }
}
