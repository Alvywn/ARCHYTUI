use crate::dock::menu::{Item as MItem, Menu, MENU_CLOSE, MENU_PICK};
use crate::popup::Popup;
use crate::{motion, paths, prefs};
use nacre_core::island::calendar;
use nacre_core::widgets::{self, Category, Kind, Placed};
use nacre_platform::text::{measure, render, render_face, Style, ICON_FACE};
use nacre_platform::{launch, log, sys, time};
use nacre_ui::gfx::Gfx;
use nacre_ui::glass::{GlassParams, Tier};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};
use std::sync::atomic::{AtomicBool, Ordering};
use windows::core::w;
use windows::Foundation::TimeSpan;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_BACK, VK_ESCAPE,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Color;
use windows::UI::Composition::{
    CompositionDrawingSurface, CompositionObject, CompositionStretch, Compositor, ContainerVisual,
    SpriteVisual,
};
use windows_core::{Interface, HSTRING};
use windows_numerics::{Vector2, Vector3};

const WM_MOUSELEAVE: u32 = 0x02A3;
const T_TICK: usize = 1;
const T_REMOVE: usize = 2;
const T_GCLOSE: usize = 3;
const T_SNAP: usize = 4;
const SNAP_MS: f32 = 220.0;
const CMD_EDIT: usize = 1;
const CMD_REMOVE: usize = 2;
const CMD_PHOTO_DIR: usize = 3;
const CMD_PHOTO_NEXT: usize = 4;
const CMD_MEM_CLEAN: usize = 5;
const CMD_MEM_APP: usize = 6;
const CMD_NOTES_EDIT: usize = 7;
const CMD_EVENTS_EDIT: usize = 8;
const PHOTO_ROTATE_TICKS: u32 = 15;
const MARGIN: f32 = 26.0;
const RADIUS: f32 = 32.0;
const PREVIEW: f32 = 0.6;
const RED: [u8; 3] = [255, 59, 48];
const ORANGE: [u8; 3] = [255, 149, 0];
// A 12-by-12 square meter leaves room in the middle for the widget glyph.
fn status_meter(n: u32, thickness: f32, pct: u8, fg: [u8; 3], track: [u8; 4]) -> Vec<u8> {
    if !nacre_ui::material::pixel_active() {
        return widgets::ring(n, thickness, f32::from(pct) / 100.0, fg, track);
    }
    let mut data = vec![0; (n * n * 4) as usize];
    let lit = (u32::from(pct) * 44 + 50) / 100;
    for y in 0..n {
        for x in 0..n {
            let (cx, cy) = (x * 12 / n, y * 12 / n);
            let step = match (cx, cy) {
                (_, 0) => cx,
                (11, _) => 11 + cy,
                (_, 11) => 33 - cx,
                (0, _) => 44 - cy,
                _ => continue,
            };
            let [r, g, b, a] = if step < lit { [fg[0], fg[1], fg[2], 255] } else { track };
            let premul = |v| (u16::from(v) * u16::from(a) / 255) as u8;
            let i = ((y * n + x) * 4) as usize;
            data[i..i + 4].copy_from_slice(&[premul(b), premul(g), premul(r), a]);
        }
    }
    data
}

const GREEN: [u8; 3] = [52, 199, 89];
const BLUE: [u8; 3] = [10, 132, 255];

static FLOAT: AtomicBool = AtomicBool::new(false);

type Rect = (f32, f32, f32, f32);

struct Hand {
    v: SpriteVisual,
    which: u8,
    zone_id: Option<&'static str>,
}

struct Widget {
    kind: Kind,
    popup: Popup,
    pos: (i32, i32),
    monitor_device: nacre_core::settings::ShortText,
    size: (f32, f32),
    hands: Vec<Hand>,
    sig: String,
    hover: bool,
    tracking: bool,
}

struct Drag {
    idx: usize,
    grab: (i32, i32),
    start: (i32, i32),
    moved: bool,
}

struct Gallery {
    popup: Popup,
    cat: Option<Category>,
    query: String,
    cards: Vec<(Kind, Rect)>,
    cats: Vec<(Option<Category>, Rect)>,
    done: Rect,
    conts: Vec<(Rect, ContainerVisual, f32)>,
    hover: Option<usize>,
    tracking: bool,
    press: Option<(Kind, (i32, i32))>,
    closing: bool,
}

struct Mgr {
    ctl: HWND,
    comp: Compositor,
    gfx: Option<Gfx>,
    dpi: f32,
    list: Vec<Widget>,
    cache: HashMap<String, (CompositionDrawingSurface, i32, i32)>,
    edit: bool,
    gallery: Option<Gallery>,
    drag: Option<Drag>,
    menu: Option<Menu>,
    menu_for: Option<usize>,
    cpu_prev: Option<(u64, u64)>,
    cpu: u8,
    ram: u8,
    ram_used_mb: u64,
    ram_total_mb: u64,
    mem_freed_mb: Option<(u64, u32)>,
    ticks: u32,
    pending_remove: Option<HWND>,
    slot: Option<Popup>,
    slot_at: Option<(i32, i32, i32, i32)>,
    snap: Option<(HWND, (i32, i32), (i32, i32), std::time::Instant)>,
    photos_dir: String,
    photos: Vec<String>,
    photo_idx: usize,
    photo_tick: u32,
    photo_surf: Option<(String, CompositionDrawingSurface, i32, i32)>,
    net_previous: Option<(u64, u64)>,
    net_history: Vec<nacre_core::widget_data::NetRate>,
    notes: String,
    events: Vec<nacre_core::widget_data::LocalEvent>,
    weather_tx: Sender<(String, Option<nacre_platform::weather::Snapshot>)>,
    weather_rx: Receiver<(String, Option<nacre_platform::weather::Snapshot>)>,
    weather_pending: bool,
    weather_last_fetch: Option<Instant>,
    weather_snapshot: Option<nacre_platform::weather::Snapshot>,
    weather_key: String,
}

thread_local! {
    static MGR: RefCell<Option<Mgr>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Mgr) -> R) -> Option<R> {
    MGR.with(|c| c.try_borrow_mut().ok().and_then(|mut b| b.as_mut().map(f)))
}

fn list_file() -> std::path::PathBuf {
    paths::config_dir().join("widgets.txt")
}

fn local_widget_file(name: &str) -> std::path::PathBuf {
    paths::config_dir().join(name)
}

fn load_note() -> String {
    let path = local_widget_file("notes.txt");
    if std::fs::metadata(&path).is_ok_and(|m| m.len() <= nacre_core::widget_data::MAX_NOTE_BYTES as u64) {
        if let Ok(text) = std::fs::read_to_string(path) {
            if nacre_core::widget_data::validate_note(&text).is_ok() { return text; }
        }
    }
    String::new()
}

fn load_events() -> Vec<nacre_core::widget_data::LocalEvent> {
    let path = local_widget_file("events.txt");
    if !std::fs::metadata(&path).is_ok_and(|m| m.len() <= nacre_core::widget_data::MAX_NOTE_BYTES as u64) { return Vec::new(); }
    std::fs::read_to_string(path).ok().and_then(|text| nacre_core::widget_data::parse_events(&text).ok()).unwrap_or_default()
}

fn col(rgb: [u8; 3], a: u8) -> Color {
    Color {
        A: a,
        R: rgb[0],
        G: rgb[1],
        B: rgb[2],
    }
}

fn recolor(b: &nacre_platform::icons::Bitmap, rgb: [u8; 3]) -> Vec<u8> {
    let mut out = b.bgra.clone();
    for px in out.chunks_exact_mut(4) {
        let a = px[3] as u32;
        px[0] = (rgb[2] as u32 * a / 255) as u8;
        px[1] = (rgb[1] as u32 * a / 255) as u8;
        px[2] = (rgb[0] as u32 * a / 255) as u8;
    }
    out
}

fn cursor() -> (i32, i32) {
    let mut p = POINT::default();
    // SAFETY: p is a valid writable POINT on the stack.
    unsafe {
        let _ = GetCursorPos(&mut p);
    }
    (p.x, p.y)
}

fn hit(r: Rect, x: f32, y: f32) -> bool {
    x >= r.0 && x < r.0 + r.2 && y >= r.1 && y < r.1 + r.3
}

fn en() -> bool {
    prefs::get().lang == nacre_core::i18n::Lang::En
}

fn month_label(m: u32) -> String {
    const EN: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    if en() {
        EN[((m + 11) % 12) as usize].to_string()
    } else {
        calendar::month_name(m).to_string()
    }
}

fn weekday_label(wd: u32) -> String {
    const ID: [&str; 7] = [
        "Minggu", "Senin", "Selasa", "Rabu", "Kamis", "Jumat", "Sabtu",
    ];
    const EN: [&str; 7] = [
        "Sunday",
        "Monday",
        "Tuesday",
        "Wednesday",
        "Thursday",
        "Friday",
        "Saturday",
    ];
    if en() {
        EN[(wd % 7) as usize]
    } else {
        ID[(wd % 7) as usize]
    }
    .to_string()
}

fn hhmm(h: u32, m: u32) -> String {
    if prefs::get().clock_24h {
        format!("{h:02}.{m:02}")
    } else {
        format!("{}:{m:02}", if h % 12 == 0 { 12 } else { h % 12 })
    }
}

fn format_rate(bytes_s: u64) -> String {
    if bytes_s >= 1024 * 1024 { format!("{:.1} MB/s", bytes_s as f64 / 1_048_576.0) }
    else if bytes_s >= 1024 { format!("{:.0} KB/s", bytes_s as f64 / 1024.0) }
    else { format!("{bytes_s} B/s") }
}

fn weather_label(code: u16) -> &'static str {
    match code {
        0 => "Cerah",
        1..=3 => "Berawan",
        45 | 48 => "Berkabut",
        51..=67 | 80..=82 => "Hujan",
        71..=77 | 85..=86 => "Salju",
        95..=99 => "Badai",
        _ => "Cuaca",
    }
}

fn utc_seconds_now() -> i64 {
    let n = time::utc_now();
    widgets::unix_seconds(n.year, n.month, n.day, n.hour, n.minute, n.second).unwrap_or(0)
}

fn clock_for_zone(zone_id: &str, utc_seconds: i64) -> Option<nacre_platform::timezone::ZonedTime> {
    nacre_platform::timezone::at_utc(zone_id, utc_seconds)
}

fn area_for(bounds: nacre_core::monitor::MonitorRect, dpi: f32) -> widgets::Rect {
    let top = (44.0 * dpi) as i32;
    let side = (20.0 * dpi) as i32;
    (
        bounds.left + side,
        bounds.top + top,
        bounds.right - bounds.left - 2 * side,
        bounds.bottom - bounds.top - top - (120.0 * dpi) as i32,
    )
}

fn monitor_for_device(name: &str) -> Option<nacre_platform::monitor::Monitor> {
    nacre_platform::monitor::by_device_name(name).or_else(nacre_platform::monitor::primary)
}

fn style() -> u8 {
    prefs::get().widget_style
}

fn palette(kind: Kind) -> (Option<Color>, [u8; 3]) {
    if style() == 1 {
        return (None, [255, 255, 255]);
    }
    let dark = prefs::look(prefs::Role::Themed).dark;
    if dark || kind.dark_card() {
        (
            Some(Color {
                A: 240,
                R: 28,
                G: 28,
                B: 30,
            }),
            [255, 255, 255],
        )
    } else if kind.frosted_card() {
        (
            Some(Color {
                A: 205,
                R: 246,
                G: 246,
                B: 248,
            }),
            [22, 22, 24],
        )
    } else {
        (
            Some(Color {
                A: 248,
                R: 255,
                G: 255,
                B: 255,
            }),
            [22, 22, 24],
        )
    }
}

fn photos_dir_file() -> std::path::PathBuf {
    crate::paths::config_dir().join("photos_dir.txt")
}

fn resolve_photos_dir() -> String {
    if let Ok(raw) = std::fs::read_to_string(photos_dir_file()) {
        let d = raw.trim().to_string();
        if !d.is_empty() && std::path::Path::new(&d).is_dir() {
            return d;
        }
    }
    if let Some(home) = std::env::var_os("USERPROFILE") {
        let pics = std::path::PathBuf::from(home).join("Pictures");
        if pics.is_dir() {
            return pics.to_string_lossy().into_owned();
        }
    }
    String::new()
}

fn scan_images(dir: &str) -> Vec<String> {
    if dir.is_empty() {
        return Vec::new();
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<String> = rd
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if !p.is_file() {
                return None;
            }
            let ext = p.extension()?.to_str()?.to_ascii_lowercase();
            if matches!(
                ext.as_str(),
                "jpg" | "jpeg" | "png" | "webp" | "bmp" | "gif"
            ) {
                Some(p.to_string_lossy().into_owned())
            } else {
                None
            }
        })
        .collect();
    out.sort();
    out.truncate(500);
    out
}

pub fn init(comp: &Compositor) -> windows_core::Result<()> {
    unsafe {
        let hi: HINSTANCE = GetModuleHandleW(None)?.into();
        let class = w!("ArchytWidgetsCtl");
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(ctl_proc),
            hInstance: hi,
            lpszClassName: class,
            ..Default::default()
        });
        let ctl = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            w!("archyt-widgets"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            Some(hi),
            None,
        )?;
        let dpi = windows::Win32::UI::HiDpi::GetDpiForSystem().max(96) as f32 / 96.0;
        let (ram, ram_used_mb, ram_total_mb) = sys::memory_info().unwrap_or((0, 0, 0));
        let (weather_tx, weather_rx) = channel();
        MGR.with(|c| {
            *c.borrow_mut() = Some(Mgr {
                ctl,
                comp: comp.clone(),
                gfx: Gfx::shared(comp).ok(),
                dpi,
                list: Vec::new(),
                cache: HashMap::new(),
                edit: false,
                gallery: None,
                drag: None,
                menu: None,
                menu_for: None,
                cpu_prev: sys::cpu_times(),
                cpu: 0,
                ram,
                ram_used_mb,
                ram_total_mb,
                mem_freed_mb: None,
                ticks: 0,
                pending_remove: None,
                slot: None,
                slot_at: None,
                snap: None,
                photos_dir: resolve_photos_dir(),
                photos: Vec::new(),
                photo_idx: 0,
                photo_tick: 0,
                photo_surf: None,
                net_previous: None,
                net_history: Vec::new(),
                notes: load_note(),
                events: load_events(),
                weather_tx,
                weather_rx,
                weather_pending: false,
                weather_last_fetch: None,
                weather_snapshot: None,
                weather_key: String::new(),
            })
        });
        prefs::listen(ctl);
        SetTimer(Some(ctl), T_TICK, 1000, None);
    }
    with(|m| {
        m.reload_photos();
        m.load();
    });
    Ok(())
}


pub fn game_busy() -> bool {
    with(|mgr| mgr.drag.is_some()).unwrap_or(false)
}

pub fn pause_for_game() {
    with(|mgr| {
        crate::gamemode::timers(mgr.ctl, &[T_TICK, T_REMOVE, T_GCLOSE, T_SNAP]);
        if let Some(menu) = &mgr.menu { menu.hide(); }
        mgr.finish_snap();
        mgr.finish_remove();
        mgr.edit = false;
        mgr.finish_close_gallery();
        mgr.hide_slot();
        for widget in &mgr.list { widget.popup.hide(); }

        if mgr.weather_pending { mgr.weather_last_fetch = None; }
        mgr.net_previous = None;
        mgr.cpu_prev = None;
    });
}

pub fn resume_after_game() {
    with(|mgr| {
        for widget in &mgr.list { widget.popup.show(); }
        for i in 0..mgr.list.len() { mgr.paint(i); }
        mgr.tick();
        crate::gamemode::arm(mgr.ctl, T_TICK, 1_000);
    });
}

pub fn open_gallery() {
    with(|m| m.open_gallery());
}

pub fn refresh_local_files() {
    with(|m| {
        m.notes = load_note();
        m.events = load_events();
        for i in 0..m.list.len() {
            if matches!(m.list[i].kind, Kind::Notes | Kind::Events | Kind::Month) { m.paint(i); }
        }
    });
}

pub fn monitor_configuration_changed() {
    with(|m| {
        let monitors = nacre_platform::monitor::enumerate();
        if monitors.is_empty() {
            return;
        }
        for widget in &mut m.list {
            let mut rect = windows::Win32::Foundation::RECT::default();
            // SAFETY: each widget HWND is owned by this manager and remains live during reconciliation.
            if unsafe { GetWindowRect(widget.popup.hwnd, &mut rect) }.is_err() {
                continue;
            }
            let center = ((rect.left + rect.right) / 2, (rect.top + rect.bottom) / 2);
            let Some(target) = nacre_platform::monitor::for_point(center) else {
                continue;
            };
            if widget.monitor_device.as_str() != target.device_name {
                let margin = (MARGIN * m.dpi) as i32;
                widget.pos = (rect.left + margin, rect.top + margin);
                widget.monitor_device = nacre_core::settings::ShortText::new(&target.device_name);
            }
        }
        m.save();
    });
}

impl Mgr {
    fn pitch(&self) -> i32 {
        ((widgets::CELL + widgets::GAP) * self.dpi).round() as i32
    }

    fn grid(&self, device: &str) -> ((i32, i32), i32, (i32, i32)) {
        let bounds = monitor_for_device(device)
            .map(|m| m.work_area)
            .unwrap_or_else(|| {
                let (sw, sh) = sys::screen_size();
                nacre_core::monitor::MonitorRect {
                    left: 0,
                    top: 0,
                    right: sw,
                    bottom: sh,
                }
            });
        let ar = area_for(bounds, self.dpi);
        let step = self.pitch();
        let gap = (widgets::GAP * self.dpi).round() as i32;
        (
            (ar.0, ar.1),
            step,
            (((ar.2 + gap) / step).max(1), ((ar.3 + gap) / step).max(1)),
        )
    }

    fn cell_of(&self, pos: (i32, i32), device: &str) -> (i32, i32) {
        let (o, step, _) = self.grid(device);
        (
            ((pos.0 - o.0) as f32 / step as f32).round() as i32,
            ((pos.1 - o.1) as f32 / step as f32).round() as i32,
        )
    }

    fn cell_px(&self, cell: (i32, i32), device: &str) -> (i32, i32) {
        let (o, step, _) = self.grid(device);
        (o.0 + cell.0 * step, o.1 + cell.1 * step)
    }

    fn cells_taken(&self, skip: Option<usize>, device: &str) -> Vec<widgets::Rect> {
        self.list
            .iter()
            .enumerate()
            .filter(|(i, _)| Some(*i) != skip)
            .filter(|(_, w)| w.monitor_device.as_str() == device)
            .map(|(_, w)| {
                let c = self.cell_of(w.pos, device);
                let (cw, ch) = w.kind.cells();
                (c.0, c.1, cw as i32, ch as i32)
            })
            .collect()
    }

    fn slot_kind(&self, skip: Option<usize>, kind: Kind, pos: (i32, i32)) -> (i32, i32) {
        let device = nacre_platform::monitor::for_point(pos)
            .map(|m| m.device_name)
            .or_else(|| nacre_platform::monitor::primary().map(|m| m.device_name))
            .unwrap_or_default();
        self.slot_kind_for(skip, kind, pos, &device)
    }

    fn slot_kind_for(
        &self,
        skip: Option<usize>,
        kind: Kind,
        pos: (i32, i32),
        device: &str,
    ) -> (i32, i32) {
        let (_, _, grid) = self.grid(device);
        let (cw, ch) = kind.cells();
        let taken = self.cells_taken(skip, device);
        let current = self.cell_of(pos, device);
        let cell =
            widgets::nearest_cell(&taken, (cw as i32, ch as i32), current, grid).unwrap_or(current);
        self.cell_px(cell, device)
    }

    fn slot_for(&self, skip: Option<usize>, _size: (i32, i32), pos: (i32, i32)) -> (i32, i32) {
        let kind = skip
            .and_then(|i| self.list.get(i))
            .map(|w| w.kind)
            .unwrap_or(Kind::Clock);
        self.slot_kind(skip, kind, pos)
    }

    fn load(&mut self) {
        let placed = widgets::from_text(&std::fs::read_to_string(list_file()).unwrap_or_default());
        let mut moved = false;
        for p in placed {
            let stored_name = p.monitor_device.as_str();
            let monitor = monitor_for_device(stored_name);
            let fallback = !stored_name.is_empty()
                && monitor
                    .as_ref()
                    .is_some_and(|m| !m.device_name.eq_ignore_ascii_case(stored_name));
            let monitor = monitor.or_else(|| nacre_platform::monitor::for_point((p.x, p.y)));
            let device = monitor.map(|m| m.device_name).unwrap_or_default();
            let pos = if fallback {
                let bounds = monitor_for_device(&device)
                    .map(|m| m.work_area)
                    .unwrap_or_default();
                (
                    bounds.left + (24.0 * self.dpi) as i32,
                    bounds.top + (52.0 * self.dpi) as i32,
                )
            } else {
                (p.x, p.y)
            };
            let at = self.slot_kind_for(None, p.kind, pos, &device);
            moved |= at != (p.x, p.y) || fallback;
            self.spawn(p.kind, at, false, &device);
        }
        if moved {
            self.save();
        }
        log::line("widgets", &format!("{} widget dimuat", self.list.len()));
    }

    fn save(&self) {
        let list: Vec<Placed> = self
            .list
            .iter()
            .map(|w| Placed {
                kind: w.kind,
                x: w.pos.0,
                y: w.pos.1,
                monitor_device: w.monitor_device,
            })
            .collect();
        let _ = std::fs::create_dir_all(paths::config_dir());
        let _ = std::fs::write(list_file(), widgets::to_text(&list));
    }

    fn rebuild_all(&mut self) {
        let placed: Vec<(Kind, (i32, i32), String)> = self
            .list
            .iter()
            .map(|w| (w.kind, w.pos, w.monitor_device.as_str().to_string()))
            .collect();
        for w in self.list.drain(..) {
            unsafe {
                let _ = DestroyWindow(w.popup.hwnd);
            }
        }
        self.cache.clear();
        for (k, p, device) in placed {
            self.spawn(k, p, false, &device);
        }
    }

    fn spawn(
        &mut self,
        kind: Kind,
        pos: (i32, i32),
        pop: bool,
        monitor_device: &str,
    ) -> Option<usize> {
        let d = self.dpi;
        let (w, h) = widgets::size_of(kind, d);
        let m = MARGIN * d;
        let base = GlassParams::dark((w, h), RADIUS * d);
        let glass = if style() == 1 {
            prefs::glass((w, h), RADIUS * d, prefs::Role::Dock)
        } else {
            base
        };
        let mut popup = Popup::new(
            &self.comp,
            w!("ArchytWidget"),
            Some(widget_proc),
            WINDOW_EX_STYLE(0),
            glass,
        )
        .ok()?;
        let _ = popup.set_rect(
            pos.0 - m as i32,
            pos.1 - m as i32,
            (w + 2.0 * m) as i32,
            (h + 2.0 * m) as i32,
        );
        if style() == 1 {
            let c = sys::conditions();
            let _ = popup.panel.set_tier(if !c.transparency || c.battery_saver {
                Tier::Solid
            } else {
                Tier::Full
            });
            let _ = popup.panel.set_rect(m, m, w, h);
            let _ = popup.panel.set_radius(RADIUS * d);
        } else {
            let _ = popup.panel.set_rect(0.0, 0.0, 0.0, 0.0);
        }
        let _ = popup.content.SetOffset(Vector3 { X: m, Y: m, Z: 0.0 });
        unsafe {
            let _ = SetWindowPos(
                popup.hwnd,
                Some(HWND_BOTTOM),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
        popup.show();
        self.list.push(Widget {
            kind,
            popup,
            pos,
            monitor_device: nacre_core::settings::ShortText::new(monitor_device),
            size: (w, h),
            hands: vec![],
            sig: String::new(),
            hover: false,
            tracking: false,
        });
        let i = self.list.len() - 1;
        self.paint(i);
        if pop {
            let wd = &self.list[i];
            let _ = motion::pop_in(
                &self.comp,
                wd.popup.root(),
                self.center(i),
                0.4,
                1.06,
                0,
                380,
            );
        }
        Some(i)
    }

    fn center(&self, i: usize) -> Vector3 {
        let w = &self.list[i];
        let m = MARGIN * self.dpi;
        Vector3 {
            X: m + w.size.0 / 2.0,
            Y: m + w.size.1 / 2.0,
            Z: 0.0,
        }
    }

    fn sig_for(&self, kind: Kind) -> String {
        let n = time::local_now();
        match kind {
            Kind::Clock => format!("{}", n.day),
            Kind::WorldClock => format!("{}", utc_seconds_now().div_euclid(60)),
            Kind::Calendar | Kind::Month => format!("{}-{}-{}", n.year, n.month, n.day),
            Kind::Digital => format!("{}{}{}", n.day, n.hour, n.minute),
            Kind::Battery => format!("{:?}", sys::battery()),
            Kind::System => format!("{}-{}", self.cpu, self.ram),
            Kind::MemReduct => format!(
                "{}-{}-{:?}",
                self.ram,
                self.ram_used_mb / 64,
                self.mem_freed_mb.map(|(m, _)| m)
            ),
            Kind::Photos => self.photos.get(self.photo_idx).cloned().unwrap_or_default(),
            Kind::Network => self.net_history.last().map(|r| format!("{}-{}", r.download_bytes_s, r.upload_bytes_s)).unwrap_or_default(),
            Kind::Notes => self.notes.clone(),
            Kind::Events => format!("{:?}", self.events),
            Kind::Weather => format!("{:?}-{}", self.weather_snapshot, prefs::get().weather_fahrenheit),
        }
    }

    fn paint(&mut self, i: usize) {
        let kind = self.list[i].kind;
        let (w, h) = self.list[i].size;
        let content = self.list[i].popup.content.clone();
        if let Ok(k) = content.Children() {
            let _ = k.RemoveAll();
        }
        let hands = self.draw(&content, kind, w, h, false);
        if self.edit {
            self.badge(&content);
        }
        let sig = self.sig_for(kind);
        let wd = &mut self.list[i];
        wd.hands = hands;
        wd.sig = sig;
        self.turn_hands(i, false);
    }

    fn badge(&self, c: &ContainerVisual) {
        let d = self.dpi;
        let s = 22.0 * d;
        let _ = self.rr(
            c,
            (-7.0 * d, -7.0 * d, s, s),
            s / 2.0,
            Color {
                A: 240,
                R: 72,
                G: 72,
                B: 76,
            },
        );
        let _ = self.rr(
            c,
            (
                -7.0 * d + 6.0 * d,
                -7.0 * d + s / 2.0 - 1.0 * d,
                s - 12.0 * d,
                2.0 * d,
            ),
            d,
            Color {
                A: 255,
                R: 255,
                G: 255,
                B: 255,
            },
        );
    }

    fn badge_hit(&self, i: usize, x: f32, y: f32) -> bool {
        let d = self.dpi;
        let m = MARGIN * d;
        self.edit
            && hit((m - 9.0 * d, m - 9.0 * d, 26.0 * d, 26.0 * d), x, y)
            && i < self.list.len()
    }

    fn text_surf(
        &mut self,
        s: &str,
        px: i32,
        weight: i32,
        rgb: [u8; 3],
    ) -> Option<(CompositionDrawingSurface, i32, i32)> {
        let face = nacre_platform::text::text_face();
        let key = format!("{face}|{px}|{weight}|{rgb:?}|{s}");
        if let Some(v) = self.cache.get(&key) {
            return Some(v.clone());
        }
        let st = Style { px, weight };
        let (tw, th) = measure(s, &st);
        let bmp = render(s, &st, tw + 2, th)?;
        let surf = self
            .gfx
            .as_ref()?
            .surface_from_bgra(bmp.w, bmp.h, &recolor(&bmp, rgb))
            .ok()?;
        if self.cache.len() > 500 {
            self.cache.clear();
        }
        let v = (surf, bmp.w as i32, bmp.h as i32);
        self.cache.insert(key, v.clone());
        Some(v)
    }

    fn glyph_surf(
        &mut self,
        g: &str,
        px: i32,
        rgb: [u8; 3],
    ) -> Option<(CompositionDrawingSurface, i32, i32)> {
        let key = format!("g|{px}|{rgb:?}|{g}");
        if let Some(v) = self.cache.get(&key) {
            return Some(v.clone());
        }
        let b = (px as f32 * 1.6) as i32;
        let bmp = render_face(g, &Style { px, weight: 400 }, ICON_FACE, b, b)?;
        let surf = self
            .gfx
            .as_ref()?
            .surface_from_bgra(bmp.w, bmp.h, &recolor(&bmp, rgb))
            .ok()?;
        let v = (surf, bmp.w as i32, bmp.h as i32);
        self.cache.insert(key, v.clone());
        Some(v)
    }

    fn put(
        &self,
        p: &ContainerVisual,
        s: &CompositionDrawingSurface,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        op: f32,
    ) -> Option<SpriteVisual> {
        let go = || -> windows_core::Result<SpriteVisual> {
            let b = self.comp.CreateSurfaceBrushWithSurface(s)?;
            b.SetStretch(CompositionStretch::None)?;
            let v = self.comp.CreateSpriteVisual()?;
            v.SetBrush(&b)?;
            v.SetSize(Vector2 { X: w, Y: h })?;
            v.SetOffset(Vector3 {
                X: x.round(),
                Y: y.round(),
                Z: 0.0,
            })?;
            v.SetOpacity(op)?;
            p.Children()?.InsertAtTop(&v)?;
            Ok(v)
        };
        go().ok()
    }

    #[allow(clippy::too_many_arguments)]
    fn text(
        &mut self,
        p: &ContainerVisual,
        s: &str,
        px: f32,
        weight: i32,
        rgb: [u8; 3],
        x: f32,
        y: f32,
        anchor: u8,
        op: f32,
    ) -> f32 {
        let Some((surf, w, h)) = self.text_surf(s, px.round() as i32, weight, rgb) else {
            return 0.0;
        };
        let x = match anchor {
            1 => x - w as f32 / 2.0,
            2 => x - w as f32,
            _ => x,
        };
        self.put(p, &surf, x, y, w as f32, h as f32, op);
        w as f32
    }

    fn glyph(
        &mut self,
        p: &ContainerVisual,
        g: &str,
        px: f32,
        rgb: [u8; 3],
        cx: f32,
        cy: f32,
        op: f32,
    ) {
        let Some((surf, w, h)) = self.glyph_surf(g, px.round() as i32, rgb) else {
            return;
        };
        self.put(
            p,
            &surf,
            cx - w as f32 / 2.0,
            cy - h as f32 / 2.0,
            w as f32,
            h as f32,
            op,
        );
    }

    fn rr(&self, p: &ContainerVisual, r: Rect, radius: f32, c: Color) -> Option<SpriteVisual> {
        let go = || -> windows_core::Result<SpriteVisual> {
            let v = self.comp.CreateSpriteVisual()?;
            v.SetSize(Vector2 { X: r.2, Y: r.3 })?;
            v.SetOffset(Vector3 {
                X: r.0,
                Y: r.1,
                Z: 0.0,
            })?;
            v.SetBrush(&self.comp.CreateColorBrushWithColor(c)?)?;
            if nacre_ui::material::pixel_active() {
                v.SetIsPixelSnappingEnabled(true)?;
            } else if radius > 0.0 {
                let g = self.comp.CreateRoundedRectangleGeometry()?;
                g.SetSize(Vector2 { X: r.2, Y: r.3 })?;
                g.SetCornerRadius(Vector2 {
                    X: radius,
                    Y: radius,
                })?;
                let clip = self.comp.CreateGeometricClip()?;
                clip.SetGeometry(&g)?;
                v.SetClip(&clip)?;
            }
            p.Children()?.InsertAtTop(&v)?;
            Ok(v)
        };
        go().ok()
    }

    fn shadow(&self, p: &ContainerVisual, w: f32, h: f32, radius: f32, op: f32) {
        let d = self.dpi;
        let s = nacre_core::notch::shade::rounded(radius, 16.0 * d, 5.0 * d);
        let Some(gfx) = self.gfx.as_ref() else { return };
        let go = || -> windows_core::Result<()> {
            let surf = gfx.surface_from_bgra(s.w, s.h, &s.bgra)?;
            let src = self.comp.CreateSurfaceBrushWithSurface(&surf)?;
            src.SetStretch(CompositionStretch::Fill)?;
            let ng = self.comp.CreateNineGridBrush()?;
            ng.SetSource(&src)?;
            let (l, t, r, b) = s.insets;
            ng.SetInsetsWithValues(l, t, r, b)?;
            let v = self.comp.CreateSpriteVisual()?;
            v.SetBrush(&ng)?;
            let mg = s.margin as f32;
            v.SetOffset(Vector3 {
                X: -mg,
                Y: -mg,
                Z: 0.0,
            })?;
            v.SetSize(Vector2 {
                X: w + 2.0 * mg,
                Y: h + 2.0 * mg + s.dy as f32,
            })?;
            v.SetOpacity(op)?;
            p.Children()?.InsertAtTop(&v)?;
            Ok(())
        };
        let _ = go();
    }

    fn draw(
        &mut self,
        p: &ContainerVisual,
        kind: Kind,
        w: f32,
        h: f32,
        preview: bool,
    ) -> Vec<Hand> {
        let d = self.dpi;
        let radius = RADIUS * d;
        let (card, fg) = palette(kind);
        match card {
            Some(c) => {
                self.shadow(p, w, h, radius, if preview { 0.22 } else { 0.34 });
                let _ = self.rr(p, (0.0, 0.0, w, h), radius, c);
            }
            None if preview => {
                let _ = self.rr(
                    p,
                    (0.0, 0.0, w, h),
                    radius,
                    Color {
                        A: 70,
                        R: 255,
                        G: 255,
                        B: 255,
                    },
                );
            }
            None => {}
        }
        let mut hands = Vec::new();
        let n = time::local_now();
        match kind {
            Kind::Clock => {
                let r = (w.min(h) - 24.0 * d) / 2.0;
                self.face(p, w / 2.0, h / 2.0, r, None, true, &mut hands);
            }
            Kind::WorldClock => {
                let pad = 12.0 * d;
                let r = ((w - 2.0 * pad - 3.0 * 10.0 * d) / 8.0).min((h - 54.0 * d) / 2.0);
                let slot = (w - 2.0 * pad) / 4.0;
                let utc_seconds = utc_seconds_now();
                let local = time::local_now();
                for (k, id) in widgets::DEFAULT_WORLD_ZONE_IDS.iter().enumerate() {
                    let Some(city) = widgets::world_zone(id) else { continue };
                    let Some(zoned) = clock_for_zone(city.id, utc_seconds) else { continue };
                    let cx = pad + slot * (k as f32 + 0.5);
                    let cy = 14.0 * d + r;
                    self.face(p, cx, cy, r, Some(city.id), false, &mut hands);
                    let day = widgets::day_delta(
                        (local.year, local.month, local.day),
                        (zoned.year, zoned.month, zoned.day),
                    ).unwrap_or(0);
                    let diff = zoned.utc_offset_minutes - sys::utc_offset_min();
                    let when = match day {
                        0 => prefs::tr("Hari ini"),
                        1.. => prefs::tr("Besok"),
                        _ => prefs::tr("Kemarin"),
                    };
                    self.text(
                        p,
                        prefs::tr(city.label_id),
                        11.5 * d,
                        600,
                        fg,
                        cx,
                        cy + r + 7.0 * d,
                        1,
                        1.0,
                    );
                    let rel = if diff == 0 {
                        when.to_string()
                    } else {
                        format!("{when} {} {}", widgets::format_utc_offset(diff), prefs::tr("JAM"))
                    };
                    self.text(p, &rel, 9.5 * d, 500, fg, cx, cy + r + 23.0 * d, 1, 0.6);
                }
            }
            Kind::Calendar => {
                let wd = calendar::weekday(n.year, n.month, n.day);
                self.text(
                    p,
                    &weekday_label(wd).to_uppercase(),
                    12.5 * d,
                    700,
                    RED,
                    16.0 * d,
                    14.0 * d,
                    0,
                    1.0,
                );
                self.text(
                    p,
                    &n.day.to_string(),
                    52.0 * d,
                    300,
                    fg,
                    13.0 * d,
                    30.0 * d,
                    0,
                    1.0,
                );
                self.text(
                    p,
                    &format!("{} {}", month_label(n.month), n.year),
                    12.5 * d,
                    500,
                    fg,
                    16.0 * d,
                    h - 32.0 * d,
                    0,
                    0.6,
                );
            }
            Kind::Month => {
                let g = calendar::grid(n.year, n.month, !en());
                self.text(
                    p,
                    &month_label(n.month).to_uppercase(),
                    11.0 * d,
                    700,
                    RED,
                    14.0 * d,
                    11.0 * d,
                    0,
                    1.0,
                );
                let labels = calendar::weekday_labels(!en());
                let (gx, gy) = (22.0 * d, 30.0 * d);
                let cw = (w - gx - 6.0 * d) / 7.0;
                let rows = g.rows.max(5) as f32;
                let ch = (h - gy - 8.0 * d) / (rows + 1.0);
                for row in 0..g.rows {
                    let date = calendar::add_days(n.year, n.month, 1, row as i32 * 7 - g.first_col as i32);
                    if let Some(week) = calendar::iso_week(date.0, date.1, date.2) {
                        self.text(p, &week.to_string(), 7.5 * d, 500, fg, 8.0 * d, gy + ch * (row as f32 + 1.0), 1, 0.45);
                    }
                }
                for (k, l) in labels.iter().enumerate() {
                    let s: String = l.chars().take(1).collect();
                    self.text(
                        p,
                        &s,
                        9.0 * d,
                        600,
                        fg,
                        gx + cw * (k as f32 + 0.5),
                        gy,
                        1,
                        0.5,
                    );
                }
                for day in 1..=g.days {
                    let idx = g.first_col + day - 1;
                    let (cx, cy) = (
                        gx + cw * ((idx % 7) as f32 + 0.5),
                        gy + ch * ((idx / 7) as f32 + 1.0),
                    );
                    let today = day == n.day;
                    if today {
                        let s = ch.min(cw) * 0.92;
                        let _ = self.rr(
                            p,
                            (cx - s / 2.0, cy - 1.5 * d, s, s),
                            s / 2.0,
                            col(RED, 255),
                        );
                    }
                    self.text(
                        p,
                        &day.to_string(),
                        9.5 * d,
                        if today { 700 } else { 500 },
                        if today { [255, 255, 255] } else { fg },
                        cx,
                        cy,
                        1,
                        1.0,
                    );
                    if self.events.iter().any(|event| event.date_key() == (n.year, n.month, day)) {
                        let dot = 3.0 * d;
                        let _ = self.rr(p, (cx - dot / 2.0, cy + ch * 0.30, dot, dot), dot / 2.0, col(ORANGE, 255));
                    }
                }
            }
            Kind::Digital => {
                let wd = calendar::weekday(n.year, n.month, n.day);
                self.text(
                    p,
                    &hhmm(n.hour, n.minute),
                    46.0 * d,
                    600,
                    fg,
                    w / 2.0,
                    h / 2.0 - 40.0 * d,
                    1,
                    1.0,
                );
                self.text(
                    p,
                    &weekday_label(wd),
                    13.0 * d,
                    600,
                    ORANGE,
                    w / 2.0,
                    h / 2.0 + 18.0 * d,
                    1,
                    1.0,
                );
                self.text(
                    p,
                    &format!("{} {}", n.day, month_label(n.month)),
                    12.5 * d,
                    500,
                    fg,
                    w / 2.0,
                    h / 2.0 + 36.0 * d,
                    1,
                    0.6,
                );
            }
            Kind::Battery => match sys::battery() {
                Some((pct, charging)) => {
                    let n_ring = (58.0 * d).round() as u32;
                    let ring_c = if pct <= 20 && !charging { RED } else { GREEN };
                    let track = if fg[0] > 128 {
                        [255, 255, 255, 46]
                    } else {
                        [0, 0, 0, 30]
                    };
                    let data = status_meter(n_ring, 5.5 * d, pct, ring_c, track);
                    if let Some(Ok(s)) = self
                        .gfx
                        .as_ref()
                        .map(|g| g.surface_from_bgra(n_ring, n_ring, &data))
                    {
                        self.put(p, &s, 16.0 * d, 16.0 * d, n_ring as f32, n_ring as f32, 1.0);
                    }
                    let c = 16.0 * d + n_ring as f32 / 2.0;
                    self.glyph(
                        p,
                        if charging { "\u{E83E}" } else { "\u{E7F8}" },
                        17.0 * d,
                        fg,
                        c,
                        c,
                        0.9,
                    );
                    self.text(
                        p,
                        &format!("{pct}%"),
                        34.0 * d,
                        600,
                        fg,
                        16.0 * d,
                        h - 52.0 * d,
                        0,
                        1.0,
                    );
                }
                None => {
                    self.glyph(
                        p,
                        "\u{E83F}",
                        26.0 * d,
                        fg,
                        w / 2.0,
                        h / 2.0 - 14.0 * d,
                        0.8,
                    );
                    self.text(
                        p,
                        prefs::tr("Tidak ada baterai"),
                        12.5 * d,
                        500,
                        fg,
                        w / 2.0,
                        h / 2.0 + 14.0 * d,
                        1,
                        0.65,
                    );
                }
            },
            Kind::System => {
                self.text(
                    p,
                    prefs::tr("Sistem"),
                    13.0 * d,
                    700,
                    fg,
                    16.0 * d,
                    14.0 * d,
                    0,
                    1.0,
                );
                let rows = [("CPU", self.cpu, BLUE), ("RAM", self.ram, GREEN)];
                for (k, (label, v, c)) in rows.iter().enumerate() {
                    let y = 46.0 * d + k as f32 * 52.0 * d;
                    self.text(p, label, 12.0 * d, 600, fg, 16.0 * d, y, 0, 0.7);
                    self.text(
                        p,
                        &format!("{v}%"),
                        15.0 * d,
                        700,
                        fg,
                        w - 16.0 * d,
                        y - 2.0 * d,
                        2,
                        1.0,
                    );
                    let bar = (16.0 * d, y + 22.0 * d, w - 32.0 * d, 8.0 * d);
                    let track = if fg[0] > 128 {
                        Color {
                            A: 46,
                            R: 255,
                            G: 255,
                            B: 255,
                        }
                    } else {
                        Color {
                            A: 26,
                            R: 0,
                            G: 0,
                            B: 0,
                        }
                    };
                    let _ = self.rr(p, bar, 4.0 * d, track);
                    let fw = (bar.2 * *v as f32 / 100.0).max(8.0 * d);
                    let _ = self.rr(p, (bar.0, bar.1, fw, bar.3), 4.0 * d, col(*c, 255));
                }
            }
            Kind::MemReduct => {
                let pct = self.ram;
                let n_ring = (50.0 * d).round() as u32;
                let ring_c = if pct >= 85 {
                    RED
                } else if pct >= 65 {
                    ORANGE
                } else {
                    GREEN
                };
                let track = if fg[0] > 128 {
                    [255, 255, 255, 42]
                } else {
                    [0, 0, 0, 30]
                };
                let data = status_meter(n_ring, 5.0 * d, pct, ring_c, track);
                if let Some(Ok(s)) = self
                    .gfx
                    .as_ref()
                    .map(|g| g.surface_from_bgra(n_ring, n_ring, &data))
                {
                    self.put(p, &s, 14.0 * d, 14.0 * d, n_ring as f32, n_ring as f32, 1.0);
                }
                let rc = 14.0 * d + n_ring as f32 / 2.0;
                self.glyph(p, "\u{E950}", 16.0 * d, fg, rc, rc, 0.9);
                self.text(
                    p,
                    &format!("{pct}%"),
                    26.0 * d,
                    700,
                    fg,
                    w - 14.0 * d,
                    14.0 * d,
                    2,
                    1.0,
                );
                let used_gb = self.ram_used_mb as f32 / 1024.0;
                let tot_gb = (self.ram_total_mb as f32 / 1024.0).max(0.1);
                self.text(
                    p,
                    &format!("{used_gb:.1} / {tot_gb:.0} GB"),
                    10.5 * d,
                    500,
                    fg,
                    w - 14.0 * d,
                    46.0 * d,
                    2,
                    0.65,
                );
                self.text(
                    p,
                    "Mem Reduct",
                    12.0 * d,
                    600,
                    fg,
                    16.0 * d,
                    h - 64.0 * d,
                    0,
                    0.85,
                );
                let btn = (14.0 * d, h - 38.0 * d, w - 28.0 * d, 26.0 * d);
                if let Some((freed, _)) = self.mem_freed_mb {
                    let _ = self.rr(p, btn, 13.0 * d, col(GREEN, 225));
                    self.text(
                        p,
                        &format!("\u{2713} -{freed} MB"),
                        11.5 * d,
                        700,
                        [255, 255, 255],
                        w / 2.0,
                        btn.1 + 5.5 * d,
                        1,
                        1.0,
                    );
                } else {
                    let _ = self.rr(p, btn, 13.0 * d, crate::prefs::accent_c(215));
                    self.text(
                        p,
                        prefs::tr("Bersihkan"),
                        11.5 * d,
                        600,
                        [255, 255, 255],
                        w / 2.0,
                        btn.1 + 5.5 * d,
                        1,
                        1.0,
                    );
                }
            }
            Kind::Photos => {
                if let Some((surf, sw, sh)) = self.photo_surface(w.round() as i32, h.round() as i32)
                {
                    let _ = (|| -> windows_core::Result<()> {
                        let g = self.comp.CreateRoundedRectangleGeometry()?;
                        g.SetSize(Vector2 { X: w, Y: h })?;
                        g.SetCornerRadius(Vector2 {
                            X: radius,
                            Y: radius,
                        })?;
                        let clip = self.comp.CreateGeometricClip()?;
                        clip.SetGeometry(&g)?;
                        let b = self.comp.CreateSurfaceBrushWithSurface(&surf)?;
                        b.SetStretch(CompositionStretch::Fill)?;
                        let v = self.comp.CreateSpriteVisual()?;
                        v.SetBrush(&b)?;
                        v.SetSize(Vector2 { X: w, Y: h })?;
                        v.SetClip(&clip)?;
                        p.Children()?.InsertAtTop(&v)?;
                        let _ = (sw, sh);
                        Ok(())
                    })();
                } else {
                    self.glyph(
                        p,
                        "\u{E91B}",
                        30.0 * d,
                        fg,
                        w / 2.0,
                        h / 2.0 - 12.0 * d,
                        0.7,
                    );
                    self.text(
                        p,
                        prefs::tr("Pilih folder foto"),
                        12.0 * d,
                        500,
                        fg,
                        w / 2.0,
                        h / 2.0 + 14.0 * d,
                        1,
                        0.75,
                    );
                }
            }
            Kind::Network => {
                self.text(p, prefs::tr("Jaringan"), 13.0 * d, 700, fg, 14.0 * d, 12.0 * d, 0, 1.0);
                let rate = self.net_history.last().copied().unwrap_or_default();
                self.text(p, &format!("↓ {}", format_rate(rate.download_bytes_s)), 11.0 * d, 600, BLUE, 14.0 * d, 39.0 * d, 0, 1.0);
                self.text(p, &format!("↑ {}", format_rate(rate.upload_bytes_s)), 11.0 * d, 600, GREEN, 14.0 * d, 59.0 * d, 0, 1.0);
                let graph = (w - 28.0 * d, 18.0 * d, w - 42.0 * d, 42.0 * d);
                let max = self.net_history.iter().map(|r| r.download_bytes_s.max(r.upload_bytes_s)).max().unwrap_or(1).max(1) as f32;
                let count = self.net_history.len().max(2);
                for (series, color) in [(true, BLUE), (false, GREEN)] {
                    let values = self.net_history.iter().map(|r| if series { r.download_bytes_s } else { r.upload_bytes_s }).collect::<Vec<_>>();
                    for pair in values.windows(2).enumerate() {
                        let (idx, pair) = pair;
                        let (x1, x2) = (graph.0 + graph.2 * idx as f32 / (count - 1) as f32, graph.0 + graph.2 * (idx + 1) as f32 / (count - 1) as f32);
                        let y1 = graph.1 + graph.3 * (1.0 - pair[0] as f32 / max);
                        let y2 = graph.1 + graph.3 * (1.0 - pair[1] as f32 / max);
                        let width = (x2 - x1).max(1.0 * d);
                        let height = (y2 - y1).abs().max(1.5 * d);
                        let y = y1.min(y2);
                        let _ = self.rr(p, (x1, y, width, height), 1.0 * d, col(color, 200));
                    }
                }
            }
            Kind::Notes => {
                self.text(p, prefs::tr("Catatan Tempel"), 13.0 * d, 700, fg, 14.0 * d, 12.0 * d, 0, 1.0);
                if self.notes.trim().is_empty() {
                    self.text(p, prefs::tr("Klik untuk menulis catatan"), 11.5 * d, 400, fg, 14.0 * d, 48.0 * d, 0, 0.65);
                } else {
                    let preview = self.notes.lines().take(7).map(|line| line.chars().take(29).collect::<String>()).collect::<Vec<_>>();
                    for (i, shown) in preview.iter().enumerate() {
                        self.text(p, shown, 10.5 * d, 400, fg, 14.0 * d, (40.0 + i as f32 * 19.0) * d, 0, 0.85);
                    }
                }
                self.text(p, prefs::tr("Tersimpan lokal sebagai teks biasa"), 9.0 * d, 400, fg, 14.0 * d, h - 20.0 * d, 0, 0.55);
            }
            Kind::Events => {
                self.text(p, prefs::tr("Acara Lokal"), 13.0 * d, 700, fg, 14.0 * d, 12.0 * d, 0, 1.0);
                let now = time::local_now();
                let mut upcoming = self.events.iter().filter(|e| e.date_key() >= (now.year, now.month, now.day)).cloned().collect::<Vec<_>>();
                upcoming.sort_by_key(|event| event.date_key());
                upcoming.truncate(4);
                if upcoming.is_empty() {
                    self.text(p, prefs::tr("Belum ada acara"), 11.5 * d, 400, fg, 14.0 * d, 45.0 * d, 0, 0.65);
                } else {
                    for (i, event) in upcoming.iter().enumerate() {
                        let text = format!("{:02}/{:02}  {}", event.day, event.month, event.title.chars().take(23).collect::<String>());
                        self.text(p, &text, 10.5 * d, 500, fg, 14.0 * d, (39.0 + i as f32 * 23.0) * d, 0, 0.9);
                    }
                }
            }
            Kind::Weather => {
                self.text(p, prefs::tr("Cuaca"), 12.0 * d, 700, fg, 12.0 * d, 8.0 * d, 0, 1.0);
                let settings = prefs::get();
                if !settings.weather_enabled {
                    self.text(p, prefs::tr("Aktifkan di Pengaturan"), 10.0 * d, 500, fg, w / 2.0, h / 2.0, 1, 0.7);
                } else if settings.weather_latitude.is_empty() || settings.weather_longitude.is_empty() {
                    self.text(p, prefs::tr("Atur koordinat di Pengaturan"), 9.5 * d, 500, fg, w / 2.0, h / 2.0, 1, 0.7);
                } else if let Some(snapshot) = self.weather_snapshot {
                    let unit = if settings.weather_fahrenheit { "°F" } else { "°C" };
                    self.text(p, &format!("{:.0}{unit}", snapshot.temperature), 35.0 * d, 600, fg, w / 2.0, h * 0.48, 1, 1.0);
                    self.text(p, prefs::tr(weather_label(snapshot.code)), 10.0 * d, 500, fg, w / 2.0, h * 0.73, 1, 0.8);
                    self.text(p, "Open-Meteo · CC BY 4.0", 7.5 * d, 400, fg, w / 2.0, h - 10.0 * d, 1, 0.55);
                } else if self.weather_last_fetch.is_some() {
                    self.text(p, prefs::tr("Prakiraan belum tersedia"), 9.0 * d, 500, fg, w / 2.0, h / 2.0, 1, 0.7);
                } else {
                    self.text(p, prefs::tr("Menunggu prakiraan"), 9.0 * d, 500, fg, w / 2.0, h / 2.0, 1, 0.7);
                }
            }
        }
        hands
    }

    fn face(
        &mut self,
        p: &ContainerVisual,
        cx: f32,
        cy: f32,
        r: f32,
        zone_id: Option<&'static str>,
        numbers: bool,
        hands: &mut Vec<Hand>,
    ) {
        let ink = [24, 24, 26];
        let _ = self.rr(
            p,
            (cx - r, cy - r, 2.0 * r, 2.0 * r),
            r,
            Color {
                A: 255,
                R: 252,
                G: 252,
                B: 253,
            },
        );
        if numbers {
            for i in 1..=12u32 {
                let a = (i as f32 * 30.0).to_radians();
                let rr = r * 0.78;
                let px = (r * 0.2).max(8.0);
                self.text(
                    p,
                    &i.to_string(),
                    px,
                    500,
                    ink,
                    cx + a.sin() * rr,
                    cy - a.cos() * rr - px * 0.62,
                    1,
                    1.0,
                );
            }
        } else {
            for i in 0..12u32 {
                let a = (i as f32 * 30.0).to_radians();
                let (len, th) = if i % 3 == 0 {
                    (r * 0.16, (r * 0.05).max(1.5))
                } else {
                    (r * 0.09, (r * 0.03).max(1.0))
                };
                if let Some(t) = self.rr(
                    p,
                    (cx - th / 2.0, cy - r + r * 0.08, th, len),
                    th / 2.0,
                    col(ink, 200),
                ) {
                    let _ = t.SetCenterPoint(Vector3 {
                        X: th / 2.0,
                        Y: r - r * 0.08,
                        Z: 0.0,
                    });
                    let _ = t.SetRotationAngleInDegrees(a.to_degrees());
                }
            }
        }
        let specs: [(u8, f32, f32, f32, [u8; 3]); 3] = [
            (0, r * 0.07, r * 0.5, 0.0, ink),
            (1, r * 0.05, r * 0.78, 0.0, ink),
            (2, r * 0.022, r * 0.86, r * 0.18, ORANGE),
        ];
        for (which, th, len, tail, c) in specs {
            let th = th.max(1.2);
            if let Some(v) = self.rr(
                p,
                (cx - th / 2.0, cy - len, th, len + tail),
                th / 2.0,
                col(c, 255),
            ) {
                let _ = v.SetCenterPoint(Vector3 {
                    X: th / 2.0,
                    Y: len,
                    Z: 0.0,
                });
                hands.push(Hand { v, which, zone_id });
            }
        }
        let dot = (r * 0.12).max(4.0);
        let _ = self.rr(
            p,
            (cx - dot / 2.0, cy - dot / 2.0, dot, dot),
            dot / 2.0,
            col(ORANGE, 255),
        );
    }

    fn turn_hands(&mut self, i: usize, animate: bool) {
        let n = time::local_now();
        let utc_seconds = utc_seconds_now();
        let mut zones = HashMap::new();
        let comp = self.comp.clone();
        let Some(wd) = self.list.get(i) else { return };
        for h in &wd.hands {
            let (hh, mm, ss) = match h.zone_id {
                None => (n.hour, n.minute, n.second),
                Some(id) => {
                    let z = zones.entry(id).or_insert_with(|| clock_for_zone(id, utc_seconds));
                    match z {
                        Some(z) => (z.hour, z.minute, z.second),
                        None => (n.hour, n.minute, n.second),
                    }
                }
            };
            let (ha, ma, sa) = widgets::hands(hh, mm, ss);
            let to = match h.which {
                0 => ha,
                1 => ma,
                _ => sa,
            };
            if h.which == 2 && animate {
                let _ = sweep(&comp, &h.v, to, to + 6.0);
            } else {
                let _ = h.v.SetRotationAngleInDegrees(to);
            }
        }
    }

    fn reload_photos(&mut self) {
        self.photos_dir = resolve_photos_dir();
        self.photos = scan_images(&self.photos_dir);
        self.photo_idx = 0;
        self.photo_tick = 0;
        self.photo_surf = None;
    }

    fn photo_surface(&mut self, w: i32, h: i32) -> Option<(CompositionDrawingSurface, i32, i32)> {
        let path = self.photos.get(self.photo_idx)?.clone();
        if let Some((cached, surf, cw, ch)) = &self.photo_surf {
            if cached == &path && *cw == w && *ch == h {
                return Some((surf.clone(), *cw, *ch));
            }
        }
        let bmp = nacre_platform::wic::decode_file_cover(&path, w.max(1) as u32, h.max(1) as u32)?;
        let surf = self
            .gfx
            .as_ref()?
            .surface_from_bgra(bmp.w, bmp.h, &bmp.bgra)
            .ok()?;
        self.photo_surf = Some((path, surf.clone(), w, h));
        Some((surf, w, h))
    }

    fn next_photo(&mut self) {
        if self.photos.len() > 1 {
            self.photo_idx = (self.photo_idx + 1) % self.photos.len();
            self.photo_tick = 0;
            self.photo_surf = None;
            for i in 0..self.list.len() {
                if self.list[i].kind == Kind::Photos {
                    self.paint(i);
                }
            }
        }
    }

    fn pick_photos_dir(&mut self) {
        if let Some(dir) = nacre_platform::pick::folder(prefs::tr("Pilih folder foto")) {
            let _ = std::fs::create_dir_all(crate::paths::config_dir());
            let _ = std::fs::write(photos_dir_file(), &dir);
            self.reload_photos();
            for i in 0..self.list.len() {
                if self.list[i].kind == Kind::Photos {
                    self.paint(i);
                }
            }
            if self.gallery.is_some() {
                self.refresh_gallery();
            }
        }
    }

    fn clean_ram(&mut self) {
        let freed = sys::clean_memory();
        if let Some((pct, used, tot)) = sys::memory_info() {
            self.ram = pct;
            self.ram_used_mb = used;
            self.ram_total_mb = tot;
        }
        self.mem_freed_mb = Some((freed, 4));
        for i in 0..self.list.len() {
            if matches!(self.list[i].kind, Kind::MemReduct | Kind::System) {
                self.paint(i);
                if self.list[i].kind == Kind::MemReduct {
                    let c = self.center(i);
                    let _ = motion::pop_in(
                        &self.comp,
                        self.list[i].popup.root(),
                        c,
                        0.94,
                        1.03,
                        0,
                        220,
                    );
                }
            }
        }
    }

    fn tick(&mut self) {
        self.ticks = self.ticks.wrapping_add(1);
        if let Some((freed, ttl)) = self.mem_freed_mb {
            if ttl <= 1 {
                self.mem_freed_mb = None;
            } else {
                self.mem_freed_mb = Some((freed, ttl - 1));
            }
        }
        if self.photos.len() > 1
            && self.list.iter().any(|w| w.kind == Kind::Photos)
            && self.drag.is_none()
        {
            self.photo_tick += 1;
            if self.photo_tick >= PHOTO_ROTATE_TICKS {
                self.next_photo();
            }
        }
        if self.ticks % 2 == 0 {
            if let (Some(prev), Some(now)) = (self.cpu_prev, sys::cpu_times()) {
                self.cpu = widgets::cpu_percent(prev, now);
                self.cpu_prev = Some(now);
            }
            if let Some((pct, used, tot)) = sys::memory_info() {
                self.ram = pct;
                self.ram_used_mb = used;
                self.ram_total_mb = tot;
            }
        }
        let network_visible = self.list.iter().any(|w| w.kind == Kind::Network && {
            // SAFETY: the manager owns each popup HWND while it remains in list.
            unsafe { IsWindowVisible(w.popup.hwnd).as_bool() }
        });
        if network_visible {
            if let Some(current) = sys::network_totals() {
                if let Some(previous) = self.net_previous {
                    self.net_history.push(nacre_core::widget_data::NetRate {
                        download_bytes_s: nacre_core::widget_data::counter_delta(previous.0, current.0, 64),
                        upload_bytes_s: nacre_core::widget_data::counter_delta(previous.1, current.1, 64),
                    });
                    if self.net_history.len() > 36 { self.net_history.remove(0); }
                }
                self.net_previous = Some(current);
            } else {
                self.net_previous = None;
            }
        } else {
            self.net_previous = None;
        }
        while let Ok((key, snapshot)) = self.weather_rx.try_recv() {
            self.weather_pending = false;
            if key == self.weather_key {
                if let Some(value) = snapshot {
                    self.weather_snapshot = Some(value);
                } else {
                    log::line("weather", "Open-Meteo request failed or timed out");
                }
                for i in 0..self.list.len() { if self.list[i].kind == Kind::Weather { self.paint(i); } }
            }
        }
        let prefs_now = prefs::get();
        let weather_key = format!("{}|{}|{}", prefs_now.weather_latitude.as_str(), prefs_now.weather_longitude.as_str(), prefs_now.weather_fahrenheit);
        if self.weather_key != weather_key {
            self.weather_key = weather_key;
            self.weather_snapshot = None;
            self.weather_last_fetch = None;
            self.weather_pending = false;
        }
        let weather_visible = prefs_now.weather_enabled && self.list.iter().any(|w| w.kind == Kind::Weather && {
            // SAFETY: the manager owns each popup HWND while it remains in list.
            unsafe { IsWindowVisible(w.popup.hwnd).as_bool() }
        });
        let coordinates = prefs_now.weather_latitude.as_str().parse::<f64>().ok().zip(prefs_now.weather_longitude.as_str().parse::<f64>().ok());
        if weather_visible && !self.weather_pending && self.weather_last_fetch.is_none_or(|last| last.elapsed() >= Duration::from_secs(30 * 60)) {
            if let Some((lat, lon)) = coordinates.filter(|(lat, lon)| nacre_core::widget_data::valid_coordinates(*lat, *lon)) {
                self.weather_pending = true;
                self.weather_last_fetch = Some(Instant::now());
                self.weather_snapshot = None;
                let tx = self.weather_tx.clone();
                let fahrenheit = prefs_now.weather_fahrenheit;
                let key = self.weather_key.clone();
                let started = std::thread::Builder::new().name("archyt-weather".into()).spawn(move || {
                    // SAFETY: this owned worker initializes COM once and balances successful initialization below.
                    let com = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED).is_ok() };
                    let result = nacre_platform::weather::fetch(lat, lon, fahrenheit);
                    let _ = tx.send((key, result));
                    // SAFETY: the current worker balances the successful CoInitializeEx call above.
                    if com { unsafe { windows::Win32::System::Com::CoUninitialize() }; }
                });
                if started.is_err() { self.weather_pending = false; }
            }
        }
        for i in 0..self.list.len() {
            let kind = self.list[i].kind;
            if self.sig_for(kind) != self.list[i].sig
                && self.drag.as_ref().map(|d| d.idx) != Some(i)
            {
                self.paint(i);
            }
            self.turn_hands(i, true);
        }
    }

    fn set_hover(&mut self, i: usize, on: bool) {
        if i >= self.list.len() || self.list[i].hover == on {
            return;
        }
        self.list[i].hover = on;
        let c = self.center(i);
        let _ = motion::hover_pop(
            &self.comp,
            self.list[i].popup.root(),
            c,
            if on { 1.03 } else { 1.0 },
        );
    }

    fn move_to(&self, i: usize, pos: (i32, i32), topmost: bool) {
        let m = (MARGIN * self.dpi) as i32;
        let w = &self.list[i];
        unsafe {
            let after = if topmost { HWND_TOPMOST } else { HWND_BOTTOM };
            let _ = SetWindowPos(
                w.popup.hwnd,
                Some(after),
                pos.0 - m,
                pos.1 - m,
                0,
                0,
                SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }

    fn lift(&mut self, i: usize) {
        FLOAT.store(true, Ordering::Relaxed);
        let c = self.center(i);
        let _ = motion::hover_pop(&self.comp, self.list[i].popup.root(), c, 1.06);
        let pos = self.list[i].pos;
        self.move_to(i, pos, true);
    }

    fn drag_to(&mut self, i: usize, pos: (i32, i32)) {
        if i >= self.list.len() {
            return;
        }
        self.list[i].pos = pos;
        self.move_to(i, pos, true);
        let size = (self.list[i].size.0 as i32, self.list[i].size.1 as i32);
        let spot = self.slot_for(Some(i), size, pos);
        self.show_slot((spot.0, spot.1, size.0, size.1));
        unsafe {
            let _ = SetWindowPos(
                self.list[i].popup.hwnd,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }

    fn show_slot(&mut self, r: (i32, i32, i32, i32)) {
        if self.slot_at == Some(r) {
            return;
        }
        let d = self.dpi;
        let m = (MARGIN * d) as i32;
        if self.slot.is_none() {
            let base = GlassParams::dark((10.0, 10.0), 0.0);
            self.slot = Popup::new(
                &self.comp,
                w!("ArchytWidgetSlot"),
                Some(slot_proc),
                WS_EX_TRANSPARENT,
                base,
            )
            .ok();
        }
        let resized = self.slot_at.map(|s| (s.2, s.3)) != Some((r.2, r.3));
        let comp = self.comp.clone();
        let Some(slot) = self.slot.as_mut() else {
            return;
        };
        let _ = slot.set_rect(r.0 - m, r.1 - m, r.2 + 2 * m, r.3 + 2 * m);
        let _ = slot.panel.set_rect(0.0, 0.0, 0.0, 0.0);
        let _ = slot.content.SetOffset(Vector3 {
            X: m as f32,
            Y: m as f32,
            Z: 0.0,
        });
        let content = slot.content.clone();
        let root = slot.root().clone();
        let hwnd = slot.hwnd;
        if resized {
            if let Ok(k) = content.Children() {
                let _ = k.RemoveAll();
            }
            let (w, h) = (r.2 as f32, r.3 as f32);
            let _ = self.rr(
                &content,
                (0.0, 0.0, w, h),
                RADIUS * d,
                Color {
                    A: 70,
                    R: 255,
                    G: 255,
                    B: 255,
                },
            );
            let t = 2.0 * d;
            let _ = self.rr(
                &content,
                (t, t, w - 2.0 * t, h - 2.0 * t),
                RADIUS * d - t,
                Color {
                    A: 40,
                    R: 120,
                    G: 120,
                    B: 128,
                },
            );
        }
        let center = Vector3 {
            X: m as f32 + r.2 as f32 / 2.0,
            Y: m as f32 + r.3 as f32 / 2.0,
            Z: 0.0,
        };
        if self.slot_at.is_none() {
            let _ = motion::pop_in(&comp, &root, center, 0.85, 1.03, 0, 260);
        } else {
            let _ = root.SetCenterPoint(center);
            let _ = root.SetScale(Vector3 {
                X: 0.94,
                Y: 0.94,
                Z: 1.0,
            });
            let _ = motion::hover_pop(&comp, &root, center, 1.0);
        }
        unsafe {
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
        self.slot_at = Some(r);
    }

    fn hide_slot(&mut self) {
        self.slot_at = None;
        if let Some(s) = &self.slot {
            s.hide();
        }
    }

    fn drop_at(&mut self, i: usize) {
        let w = &self.list[i];
        let from = w.pos;
        let monitor = nacre_platform::monitor::for_point((
            from.0 + w.size.0 as i32 / 2,
            from.1 + w.size.1 as i32 / 2,
        ))
        .or_else(nacre_platform::monitor::primary);
        let device = monitor.map(|m| m.device_name).unwrap_or_default();
        let spot = self.slot_kind_for(Some(i), w.kind, from, &device);
        self.list[i].monitor_device = nacre_core::settings::ShortText::new(&device);
        self.hide_slot();
        self.list[i].pos = spot;
        FLOAT.store(false, Ordering::Relaxed);
        unsafe {
            let _ = SetWindowPos(
                self.list[i].popup.hwnd,
                Some(HWND_NOTOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
        let c = self.center(i);
        let root = self.list[i].popup.root().clone();
        let _ = motion::hover_pop(&self.comp, &root, c, 1.0);
        self.finish_snap();
        self.snap = Some((
            self.list[i].popup.hwnd,
            from,
            spot,
            std::time::Instant::now(),
        ));
        unsafe {
            SetTimer(Some(self.ctl), T_SNAP, 15, None);
        }
        self.save();
    }

    fn step_snap(&mut self) {
        let Some((h, from, to, t0)) = self.snap else {
            unsafe {
                let _ = KillTimer(Some(self.ctl), T_SNAP);
            }
            return;
        };
        let t = (t0.elapsed().as_secs_f32() * 1000.0 / SNAP_MS).min(1.0);
        let (c1, c3) = (1.1f32, 2.1f32);
        let e = 1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2);
        let m = (MARGIN * self.dpi) as i32;
        let x = from.0 as f32 + (to.0 - from.0) as f32 * e;
        let y = from.1 as f32 + (to.1 - from.1) as f32 * e;
        unsafe {
            let _ = SetWindowPos(
                h,
                None,
                x.round() as i32 - m,
                y.round() as i32 - m,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
        if t >= 1.0 {
            self.finish_snap();
        }
    }

    fn finish_snap(&mut self) {
        unsafe {
            let _ = KillTimer(Some(self.ctl), T_SNAP);
        }
        if let Some((h, _, to, _)) = self.snap.take() {
            let m = (MARGIN * self.dpi) as i32;
            unsafe {
                let _ = SetWindowPos(
                    h,
                    Some(HWND_BOTTOM),
                    to.0 - m,
                    to.1 - m,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }
    }

    fn add(&mut self, kind: Kind, at: Option<(i32, i32)>) -> Option<usize> {
        let d = self.dpi;
        let (w, h) = widgets::size_of(kind, d);
        let _ = (w, h, d);
        let cursor_point = cursor();
        let monitor = at
            .and_then(|p| nacre_platform::monitor::for_point(p))
            .or_else(|| nacre_platform::monitor::for_point(cursor_point))
            .or_else(nacre_platform::monitor::primary);
        let device = monitor.map(|m| m.device_name).unwrap_or_default();
        let pos = match at {
            Some(p) => self.slot_kind_for(None, kind, p, &device),
            None => {
                let (_, _, grid) = self.grid(&device);
                let (cw, ch) = kind.cells();
                let cell = widgets::first_cell(
                    &self.cells_taken(None, &device),
                    (cw as i32, ch as i32),
                    grid,
                )
                .unwrap_or((0, 0));
                self.cell_px(cell, &device)
            }
        };
        let i = self.spawn(kind, pos, at.is_none(), &device)?;
        if at.is_none() {
            self.save();
        }
        Some(i)
    }

    fn remove(&mut self, i: usize) {
        if i >= self.list.len() {
            return;
        }
        if self.pending_remove.is_some() {
            self.finish_remove();
        }
        let c = self.center(i);
        let _ = motion::pop_out(&self.comp, self.list[i].popup.root(), c, 0.4, 180);
        self.pending_remove = Some(self.list[i].popup.hwnd);
        unsafe {
            SetTimer(Some(self.ctl), T_REMOVE, 190, None);
        }
    }

    fn finish_remove(&mut self) {
        unsafe {
            let _ = KillTimer(Some(self.ctl), T_REMOVE);
        }
        let Some(h) = self.pending_remove.take() else {
            return;
        };
        if let Some(i) = self.list.iter().position(|w| w.popup.hwnd == h) {
            let w = self.list.remove(i);
            unsafe {
                let _ = DestroyWindow(w.popup.hwnd);
            }
            self.save();
        }
    }

    fn index_of(&self, h: HWND) -> Option<usize> {
        self.list.iter().position(|w| w.popup.hwnd == h)
    }

    fn open_app(kind: Kind) {
        match kind {
            Kind::Clock | Kind::WorldClock | Kind::Digital => launch::open("ms-clock:"),
            Kind::Calendar | Kind::Month => launch::open("ms-actioncenter:"),
            Kind::Battery => launch::open("ms-settings:batterysaver"),
            Kind::System => launch::run("taskmgr.exe", ""),
            Kind::MemReduct | Kind::Photos | Kind::Network | Kind::Notes | Kind::Events | Kind::Weather => {}
        }
    }

    fn show_menu(&mut self, i: usize) {
        let (x, y) = cursor();
        let d = self.dpi;
        if self.menu.is_none() {
            self.menu = Menu::new(&self.comp, self.ctl, d, sys::screen_size(), Tier::Full).ok();
        }
        let mut items = Vec::new();
        if self.list.get(i).is_some_and(|w| w.kind == Kind::Photos) {
            items.push(MItem::action(
                CMD_PHOTO_DIR,
                prefs::tr("Pilih Folder Foto\u{2026}"),
                true,
            ));
            items.push(MItem::action(
                CMD_PHOTO_NEXT,
                prefs::tr("Foto Berikutnya"),
                self.photos.len() > 1,
            ));
            items.push(MItem::separator());
        } else if self.list.get(i).is_some_and(|w| w.kind == Kind::MemReduct) {
            items.push(MItem::action(
                CMD_MEM_CLEAN,
                prefs::tr("Bersihkan Memori"),
                true,
            ));
            if sys::memreduct_exe().is_some() {
                items.push(MItem::action(
                    CMD_MEM_APP,
                    prefs::tr("Buka Mem Reduct"),
                    true,
                ));
            }
            items.push(MItem::separator());
        } else if self.list.get(i).is_some_and(|w| w.kind == Kind::Notes) {
            items.push(MItem::action(CMD_NOTES_EDIT, prefs::tr("Edit catatan…"), true));
            items.push(MItem::separator());
        } else if self.list.get(i).is_some_and(|w| matches!(w.kind, Kind::Month | Kind::Events)) {
            items.push(MItem::action(CMD_EVENTS_EDIT, prefs::tr("Kelola acara lokal…"), true));
            items.push(MItem::separator());
        }
        items.push(MItem::action(
            CMD_EDIT,
            prefs::tr("Edit Widget\u{2026}"),
            true,
        ));
        items.push(MItem::action(CMD_REMOVE, prefs::tr("Hapus Widget"), true));
        self.menu_for = Some(i);
        let comp = self.comp.clone();
        if let (Some(m), Some(g)) = (self.menu.as_mut(), self.gfx.as_ref()) {
            let _ = m.show(&comp, g, items, x, y);
        }
    }

    fn set_edit(&mut self, on: bool) {
        if self.edit == on {
            return;
        }
        self.edit = on;
        for i in 0..self.list.len() {
            self.paint(i);
            let c = self.center(i);
            let _ = motion::pop_in(
                &self.comp,
                self.list[i].popup.root(),
                c,
                0.9,
                1.04,
                i as u32 * 18,
                320,
            );
        }
    }

    fn open_gallery(&mut self) {
        if self.gallery.is_some() {
            return;
        }
        let d = self.dpi;
        let (gw, gh) = (760.0 * d, 500.0 * d);
        let mut glass = prefs::glass((gw, gh), 26.0 * d, prefs::Role::Themed);
        glass.blur_sigma = glass.blur_sigma.max(22.0);
        let Ok(mut popup) = Popup::new_with(
            &self.comp,
            w!("ArchytWidgetGallery"),
            Some(gallery_proc),
            WINDOW_EX_STYLE(0),
            glass,
            true,
        ) else {
            return;
        };
        let (sw, sh) = sys::screen_size();
        let _ = popup.set_rect(
            ((sw as f32 - gw) / 2.0) as i32,
            (sh as f32 - gh - 110.0 * d).max(40.0 * d) as i32,
            gw as i32,
            gh as i32,
        );
        let _ = popup.panel.set_radius(26.0 * d);
        self.gallery = Some(Gallery {
            popup,
            cat: None,
            query: String::new(),
            cards: vec![],
            cats: vec![],
            done: (0.0, 0.0, 0.0, 0.0),
            conts: vec![],
            hover: None,
            tracking: false,
            press: None,
            closing: false,
        });
        self.refresh_gallery();
        self.set_edit(true);
        if let Some(g) = &self.gallery {
            g.popup.show_active();
            let _ = motion::pop_in(
                &self.comp,
                g.popup.root(),
                Vector3 {
                    X: gw / 2.0,
                    Y: gh,
                    Z: 0.0,
                },
                0.82,
                1.02,
                0,
                340,
            );
        }
    }

    fn close_gallery(&mut self) {
        let Some(g) = self.gallery.as_mut() else {
            return;
        };
        if g.closing {
            return;
        }
        g.closing = true;
        let (gw, gh) = (g.popup.rect.2 as f32, g.popup.rect.3 as f32);
        let _ = motion::pop_out(
            &self.comp,
            g.popup.root(),
            Vector3 {
                X: gw / 2.0,
                Y: gh,
                Z: 0.0,
            },
            0.86,
            180,
        );
        unsafe {
            SetTimer(Some(self.ctl), T_GCLOSE, 190, None);
        }
        self.set_edit(false);
    }

    fn finish_close_gallery(&mut self) {
        unsafe {
            let _ = KillTimer(Some(self.ctl), T_GCLOSE);
        }
        if let Some(g) = self.gallery.take() {
            unsafe {
                let _ = DestroyWindow(g.popup.hwnd);
            }
            self.cache.clear();
            nacre_platform::sys::trim_later(5000);
        }
    }

    fn refresh_gallery(&mut self) {
        let Some(g) = self.gallery.as_ref() else {
            return;
        };
        let d = self.dpi;
        let (cat, raw_query) = (g.cat, g.query.clone());
        let query = raw_query.to_lowercase();
        let content = g.popup.content.clone();
        let (gw, gh) = (g.popup.rect.2 as f32, g.popup.rect.3 as f32);
        if let Ok(k) = content.Children() {
            let _ = k.RemoveAll();
        }
        let look = prefs::look(prefs::Role::Themed);
        let fg = look.fg;
        let side = 200.0 * d;
        let mut conts: Vec<(Rect, ContainerVisual, f32)> = Vec::new();
        let _ = self.rr(&content, (side, 0.0, 1.0, gh), 0.0, col(fg, 26));
        let sb: Rect = (14.0 * d, 16.0 * d, side - 28.0 * d, 30.0 * d);
        let _ = self.rr(&content, sb, 9.0 * d, col(fg, 22));
        self.glyph(
            &content,
            "\u{E721}",
            11.0 * d,
            fg,
            sb.0 + 14.0 * d,
            sb.1 + sb.3 / 2.0,
            0.6,
        );
        let q = if query.is_empty() {
            prefs::tr("Cari Widget").to_string()
        } else {
            format!("{raw_query}|")
        };
        self.text(
            &content,
            &q,
            13.0 * d,
            400,
            fg,
            sb.0 + 28.0 * d,
            sb.1 + 7.0 * d,
            0,
            if query.is_empty() { 0.5 } else { 1.0 },
        );
        let mut cats = Vec::new();
        let mut y = 60.0 * d;
        let mut entries: Vec<(Option<Category>, &'static str, &'static str, [u8; 3])> =
            vec![(None, "Semua Widget", "\u{E71D}", [99, 99, 108])];
        for c in Category::ALL {
            let (gl, cc) = match c {
                Category::Clock => ("\u{E917}", ORANGE),
                Category::Calendar => ("\u{E787}", RED),
                Category::Battery => ("\u{E83F}", GREEN),
                Category::System => ("\u{E950}", BLUE),
                Category::Photos => ("\u{E91B}", [175, 82, 222]),
                Category::Notes => ("\u{E70B}", ORANGE),
                Category::Weather => ("\u{E753}", BLUE),
            };
            entries.push((Some(c), c.title(), gl, cc));
        }
        for (c, title, gl, cc) in entries {
            let r: Rect = (10.0 * d, y, side - 20.0 * d, 34.0 * d);
            let Ok(row) = self.comp.CreateContainerVisual() else {
                continue;
            };
            let _ = content.Children().and_then(|k| k.InsertAtTop(&row));
            conts.push((r, row.clone(), motion::HOVER_ROW));
            if c == cat {
                let _ = self.rr(&row, r, 9.0 * d, crate::prefs::accent_c(220));
            }
            let ic: Rect = (r.0 + 8.0 * d, r.1 + 6.0 * d, 22.0 * d, 22.0 * d);
            let _ = self.rr(&row, ic, 6.0 * d, col(cc, 255));
            self.glyph(
                &row,
                gl,
                12.0 * d,
                [255, 255, 255],
                ic.0 + ic.2 / 2.0,
                ic.1 + ic.3 / 2.0,
                1.0,
            );
            self.text(
                &row,
                prefs::tr(title),
                13.0 * d,
                if c == cat { 600 } else { 500 },
                if c == cat { [255, 255, 255] } else { fg },
                r.0 + 40.0 * d,
                r.1 + 8.0 * d,
                0,
                1.0,
            );
            cats.push((c, r));
            y += 38.0 * d;
        }
        let x0 = side + 24.0 * d;
        let header = cat.map(|c| c.title()).unwrap_or("Semua Widget");
        self.text(
            &content,
            prefs::tr(header),
            15.0 * d,
            700,
            fg,
            x0,
            16.0 * d,
            0,
            1.0,
        );
        let list: Vec<Kind> = Kind::ALL
            .iter()
            .copied()
            .filter(|k| cat.map(|c| k.category() == c).unwrap_or(true))
            .filter(|k| {
                query.is_empty()
                    || prefs::tr(k.title()).to_lowercase().contains(&query)
                    || prefs::tr(k.category().title())
                        .to_lowercase()
                        .contains(&query)
            })
            .collect();
        let (mut cx, mut cy) = (x0, 52.0 * d);
        let row_h = widgets::size_of(Kind::Clock, d).1 * PREVIEW + 62.0 * d;
        let right = gw - 20.0 * d;
        let mut cards = Vec::new();
        for k in list {
            let (w, h) = widgets::size_of(k, d);
            let (pw, ph) = (w * PREVIEW, h * PREVIEW);
            let cell_w = pw.max(130.0 * d);
            if cx + cell_w > right && cx > x0 {
                cx = x0;
                cy += row_h;
            }
            if cy + ph > gh - 60.0 * d {
                break;
            }
            let r: Rect = (cx + (cell_w - pw) / 2.0, cy, pw, ph);
            let Ok(card) = self.comp.CreateContainerVisual() else {
                continue;
            };
            let _ = content.Children().and_then(|kk| kk.InsertAtTop(&card));
            let Ok(inner) = self.comp.CreateContainerVisual() else {
                continue;
            };
            let _ = card.Children().and_then(|kk| kk.InsertAtTop(&inner));
            let _ = inner.SetOffset(Vector3 {
                X: r.0,
                Y: r.1,
                Z: 0.0,
            });
            let _ = inner.SetScale(Vector3 {
                X: PREVIEW,
                Y: PREVIEW,
                Z: 1.0,
            });
            let mut hands = self.draw(&inner, k, w, h, true);
            let n = time::local_now();
            let utc_seconds = utc_seconds_now();
            let mut zones = HashMap::new();
            for hd in hands.drain(..) {
                let (hour, minute, second) = match hd.zone_id {
                    None => (n.hour, n.minute, n.second),
                    Some(id) => {
                        let z = zones.entry(id).or_insert_with(|| clock_for_zone(id, utc_seconds));
                        z.as_ref()
                            .map(|z| (z.hour, z.minute, z.second))
                            .unwrap_or((n.hour, n.minute, n.second))
                    }
                };
                let (a, b, c) = widgets::hands(hour, minute, second);
                let _ = hd.v.SetRotationAngleInDegrees(match hd.which {
                    0 => a,
                    1 => b,
                    _ => c,
                });
            }
            self.text(
                &card,
                prefs::tr(k.title()),
                12.0 * d,
                600,
                fg,
                cx + cell_w / 2.0,
                cy + ph + 8.0 * d,
                1,
                1.0,
            );
            self.text(
                &card,
                prefs::tr(k.desc()),
                10.5 * d,
                400,
                fg,
                cx + cell_w / 2.0,
                cy + ph + 26.0 * d,
                1,
                0.6,
            );
            conts.push((r, card, 1.06));
            cards.push((k, r));
            cx += cell_w + 22.0 * d;
        }
        let _ = self.rr(
            &content,
            (side, gh - 52.0 * d, gw - side, 1.0),
            0.0,
            col(fg, 26),
        );
        self.text(
            &content,
            prefs::tr("Seret widget ke desktop, atau klik untuk menambahkannya."),
            12.0 * d,
            400,
            fg,
            x0,
            gh - 34.0 * d,
            0,
            0.6,
        );
        let done: Rect = (gw - 104.0 * d, gh - 42.0 * d, 86.0 * d, 30.0 * d);
        if let Ok(dc) = self.comp.CreateContainerVisual() {
            let _ = content.Children().and_then(|k| k.InsertAtTop(&dc));
            let _ = self.rr(&dc, done, 15.0 * d, crate::prefs::accent_c(255));
            self.text(
                &dc,
                prefs::tr("Selesai"),
                13.0 * d,
                600,
                [255, 255, 255],
                done.0 + done.2 / 2.0,
                done.1 + 6.0 * d,
                1,
                1.0,
            );
            conts.push((done, dc, motion::HOVER_BUTTON));
        }
        if let Some(g) = self.gallery.as_mut() {
            g.cards = cards;
            g.cats = cats;
            g.done = done;
            g.conts = conts;
            g.hover = None;
        }
    }

    fn gallery_hover(&mut self, i: Option<usize>) {
        let comp = self.comp.clone();
        let Some(g) = self.gallery.as_mut() else {
            return;
        };
        if g.hover == i {
            return;
        }
        for (k, on) in [(g.hover, false), (i, true)] {
            if let Some((r, c, to)) = k.and_then(|k| g.conts.get(k)) {
                let _ = motion::hover_pop(
                    &comp,
                    c,
                    Vector3 {
                        X: r.0 + r.2 / 2.0,
                        Y: r.1 + r.3 / 2.0,
                        Z: 0.0,
                    },
                    if on { *to } else { 1.0 },
                );
            }
        }
        g.hover = i;
    }
}

fn sweep(comp: &Compositor, v: &SpriteVisual, from: f32, to: f32) -> windows_core::Result<()> {
    let a = comp.CreateScalarKeyFrameAnimation()?;
    a.InsertKeyFrame(0.0, from)?;
    a.InsertKeyFrameWithEasingFunction(1.0, to, &comp.CreateLinearEasingFunction()?)?;
    a.SetDuration(TimeSpan {
        Duration: 1000 * 10_000,
    })?;
    v.cast::<CompositionObject>()?
        .StartAnimation(&HSTRING::from("RotationAngleInDegrees"), &a)
}

fn xy(lp: LPARAM) -> (f32, f32) {
    ((lp.0 as i16) as f32, ((lp.0 >> 16) as i16) as f32)
}

unsafe extern "system" fn ctl_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let _dispatch = crate::perf::dispatch("ArchytWidgetsCtl", msg);
    match msg {
        WM_TIMER => {
            match wp.0 {
                T_TICK => {
                    with(|m| m.tick());
                }
                T_REMOVE => {
                    with(|m| m.finish_remove());
                }
                T_GCLOSE => {
                    with(|m| m.finish_close_gallery());
                }
                T_SNAP => {
                    with(|m| m.step_snap());
                }
                _ => {}
            }
            LRESULT(0)
        }
        prefs::WM_PREFS => {
            with(|m| {
                if resolve_photos_dir() != m.photos_dir {
                    m.reload_photos();
                }
                m.rebuild_all();
                if m.gallery.is_some() {
                    m.refresh_gallery();
                }
            });
            LRESULT(0)
        }
        m if m == MENU_PICK => {
            let id = wp.0;
            with(|mg| {
                if let Some(mn) = &mg.menu {
                    mn.hide();
                }
                let Some(i) = mg.menu_for.take() else { return };
                match id {
                    CMD_PHOTO_DIR => mg.pick_photos_dir(),
                    CMD_PHOTO_NEXT => mg.next_photo(),
                    CMD_MEM_CLEAN => mg.clean_ram(),
                    CMD_MEM_APP => {
                        if let Some(exe) = sys::memreduct_exe() {
                            launch::open(&exe);
                        }
                    }
                    CMD_NOTES_EDIT => {
                        if let Some(widget) = mg.list.get(i) {
                            crate::widget_editor::open(widget.popup.hwnd, false);
                        }
                    }
                    CMD_EVENTS_EDIT => {
                        if let Some(widget) = mg.list.get(i) {
                            crate::widget_editor::open(widget.popup.hwnd, true);
                        }
                    }
                    CMD_EDIT => mg.open_gallery(),
                    CMD_REMOVE => mg.remove(i),
                    _ => {}
                }
            });
            LRESULT(0)
        }
        m if m == MENU_CLOSE => {
            with(|mg| {
                if let Some(mn) = &mg.menu {
                    mn.hide();
                }
            });
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe extern "system" fn widget_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let _dispatch = crate::perf::dispatch("ArchytWidget", msg);
    match msg {
        WM_DISPLAYCHANGE | WM_DPICHANGED => {
            crate::mainwin::notify_monitor_change();
            // SAFETY: hwnd and message parameters are the current system dispatch values for this widget.
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_WINDOWPOSCHANGING => {
            let p = lp.0 as *mut WINDOWPOS;
            if !p.is_null() && !FLOAT.load(Ordering::Relaxed) && (*p).flags.0 & SWP_NOZORDER.0 == 0
            {
                (*p).hwndInsertAfter = HWND_BOTTOM;
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_LBUTTONDOWN => {
            let (x, y) = xy(lp);
            with(|m| {
                m.finish_snap();
                let Some(i) = m.index_of(hwnd) else { return };
                if m.badge_hit(i, x, y) {
                    m.remove(i);
                    return;
                }
                let c = cursor();
                let pos = m.list[i].pos;
                m.drag = Some(Drag {
                    idx: i,
                    grab: (c.0 - pos.0, c.1 - pos.1),
                    start: c,
                    moved: false,
                });
                SetCapture(hwnd);
            });
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            with(|m| {
                let Some(i) = m.index_of(hwnd) else { return };
                if let Some(dg) = m.drag.as_ref().filter(|dg| dg.idx == i) {
                    let c = cursor();
                    let (grab, start, moved) = (dg.grab, dg.start, dg.moved);
                    if !moved && ((c.0 - start.0).abs() > 4 || (c.1 - start.1).abs() > 4) {
                        if let Some(dg) = m.drag.as_mut() {
                            dg.moved = true;
                        }
                        m.lift(i);
                    }
                    if m.drag.as_ref().is_some_and(|dg| dg.moved) {
                        m.drag_to(i, (c.0 - grab.0, c.1 - grab.1));
                    }
                    return;
                }
                if !m.list[i].tracking {
                    let mut t = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    m.list[i].tracking = TrackMouseEvent(&mut t).is_ok();
                }
                m.set_hover(i, true);
            });
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            with(|m| {
                if let Some(i) = m.index_of(hwnd) {
                    m.list[i].tracking = false;
                    m.set_hover(i, false);
                }
            });
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let _ = ReleaseCapture();
            with(|m| {
                let Some(dg) = m.drag.take() else { return };
                if dg.moved {
                    m.drop_at(dg.idx);
                } else if !m.edit {
                    if let Some(w) = m.list.get(dg.idx) {
                        if w.kind == Kind::Photos {
                            if m.photos.is_empty() {
                                m.pick_photos_dir();
                            } else {
                                m.next_photo();
                            }
                        } else if w.kind == Kind::MemReduct {
                            m.clean_ram();
                        } else if w.kind == Kind::Notes {
                            crate::widget_editor::open(w.popup.hwnd, false);
                        } else if matches!(w.kind, Kind::Month | Kind::Events) {
                            crate::widget_editor::open(w.popup.hwnd, true);
                        } else {
                            Mgr::open_app(w.kind);
                        }
                    }
                }
            });
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            with(|m| {
                if let Some(i) = m.index_of(hwnd) {
                    m.show_menu(i);
                }
            });
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe extern "system" fn slot_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let _dispatch = crate::perf::dispatch("ArchytWidgetSlot", msg);
    match msg {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe extern "system" fn gallery_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let _dispatch = crate::perf::dispatch("ArchytWidgetGallery", msg);
    match msg {
        WM_LBUTTONDOWN => {
            let (x, y) = xy(lp);
            with(|m| {
                let Some(g) = m.gallery.as_ref() else { return };
                if hit(g.done, x, y) {
                    m.close_gallery();
                    return;
                }
                if let Some(c) = g.cats.iter().find(|(_, r)| hit(*r, x, y)).map(|(c, _)| *c) {
                    if let Some(g) = m.gallery.as_mut() {
                        g.cat = c;
                    }
                    m.refresh_gallery();
                    return;
                }
                if let Some(k) = g.cards.iter().find(|(_, r)| hit(*r, x, y)).map(|(k, _)| *k) {
                    if let Some(g) = m.gallery.as_mut() {
                        g.press = Some((k, cursor()));
                    }
                    SetCapture(hwnd);
                }
            });
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let (x, y) = xy(lp);
            with(|m| {
                let c = cursor();
                if let Some(dg) = m.drag.as_ref() {
                    let (i, grab) = (dg.idx, dg.grab);
                    m.drag_to(i, (c.0 - grab.0, c.1 - grab.1));
                    return;
                }
                let press = m.gallery.as_ref().and_then(|g| g.press);
                if let Some((k, start)) = press {
                    if (c.0 - start.0).abs() > 6 || (c.1 - start.1).abs() > 6 {
                        let (w, h) = widgets::size_of(k, m.dpi);
                        let grab = ((w / 2.0) as i32, (h / 2.0) as i32);
                        FLOAT.store(true, Ordering::Relaxed);
                        if let Some(i) = m.add(k, Some((c.0 - grab.0, c.1 - grab.1))) {
                            m.lift(i);
                            m.drag = Some(Drag {
                                idx: i,
                                grab,
                                start,
                                moved: true,
                            });
                        }
                        if let Some(g) = m.gallery.as_mut() {
                            g.press = None;
                        }
                    }
                    return;
                }
                let Some(g) = m.gallery.as_mut() else { return };
                if !g.tracking {
                    let mut t = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    g.tracking = TrackMouseEvent(&mut t).is_ok();
                }
                let i = g.conts.iter().position(|(r, _, _)| hit(*r, x, y));
                m.gallery_hover(i);
            });
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            with(|m| {
                if let Some(g) = m.gallery.as_mut() {
                    g.tracking = false;
                }
                m.gallery_hover(None);
            });
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let _ = ReleaseCapture();
            with(|m| {
                if let Some(dg) = m.drag.take() {
                    m.drop_at(dg.idx);
                    return;
                }
                let press = m.gallery.as_mut().and_then(|g| g.press.take());
                if let Some((k, _)) = press {
                    m.add(k, None);
                }
            });
            LRESULT(0)
        }
        WM_CHAR => {
            let ch = char::from_u32(wp.0 as u32).unwrap_or('\0');
            if !ch.is_control() {
                with(|m| {
                    if let Some(g) = m.gallery.as_mut() {
                        g.query.push(ch);
                    }
                    m.refresh_gallery();
                });
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            if wp.0 as u16 == VK_BACK.0 {
                with(|m| {
                    if let Some(g) = m.gallery.as_mut() {
                        g.query.pop();
                    }
                    m.refresh_gallery();
                });
            } else if wp.0 as u16 == VK_ESCAPE.0 {
                with(|m| m.close_gallery());
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            with(|m| m.close_gallery());
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
