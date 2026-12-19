pub(crate) mod dialog;
mod folder;
mod gestures;
use folder::FolderPanel;

use crate::prefs;
use nacre_core::monitor::MonitorRect;
use nacre_core::tiles::{
    self, AppTarget, FileOrigin, Handle, Point, Rect, Size, Tile, TileKind, Trust,
};
use nacre_platform::desktop_tiles::{IconKey, IconWorker, OwnedWindow};
use nacre_platform::{input, monitor, text};
use nacre_ui::{
    gfx::Gfx,
    host::{self, Surface},
};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetCapture, ReleaseCapture, SetCapture, VK_ESCAPE,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Color;
use windows::UI::Composition::{
    CompositionDrawingSurface, CompositionStretch, Compositor, ContainerVisual,
};
use windows_numerics::{Vector2, Vector3};

const WM_ICON_READY: u32 = WM_APP + 781;
const WM_TILE_DISMISS: u32 = WM_APP + 782;
const WM_MENU_ACTION: u32 = WM_APP + 783;
const MAX_ICON_BYTES: usize = 24 * 1024 * 1024;
const OPEN: usize = 1;
const EDIT: usize = 2;
const RENAME: usize = 3;
const REMOVE: usize = 4;
const GROUP: usize = 5;
const REMOVE_ITEM: usize = 6;
const EXTRACT: usize = 7;
const ADD_APP: usize = 8;

thread_local! {
    static COMPOSITOR: RefCell<Option<Compositor>> = const { RefCell::new(None) };
    static MANAGER: RefCell<Option<Manager>> = const { RefCell::new(None) };
}

fn with_manager<T>(f: impl FnOnce(&mut Manager) -> T) -> Option<T> {
    MANAGER.with(|cell| cell.try_borrow_mut().ok()?.as_mut().map(f))
}

struct Host {
    device: String,
    work: MonitorRect,
    surface: Surface,
    hits: Vec<(u64, MonitorRect)>,
    painted: HashMap<u64, Painted>,
    shown: bool,
    window: OwnedWindow,
}

#[derive(PartialEq)]
struct PaintKey {
    appearance:Option<nacre_ui::material::Appearance>,
    size: Size,
    dip: Size,
    dpi: u32,
    editing: bool,
    highlighted: bool,
    name: String,
    icons: Vec<(Rect, Option<CompositionDrawingSurface>)>,
    folder: bool,
}

struct Painted {
    key: PaintKey,
    visual: ContainerVisual,
}

struct CachedIcon {
    surface: CompositionDrawingSurface,
    width: u32,
    height: u32,
    used: u64,
}

struct Popup {
    tile: u64,
    window: OwnedWindow,
    cookie: usize,
    bounds: MonitorRect,
}

impl Drop for Popup {
    fn drop(&mut self) {
        input::end_dismiss(self.window.hwnd().0 as isize);
    }
}

struct Drag {
    original: Tile,
    cursor: POINT,
    offset: Point,
    resize: Option<Handle>,
    origin: monitor::Monitor,
    started: bool,
    merge_only: bool,
    destination: Option<u64>,
}

struct Manager {
    comp: Compositor,
    gfx: Gfx,
    tiles: Vec<Tile>,
    monitors: Vec<monitor::Monitor>,
    hosts: Vec<Host>,
    notice: OwnedWindow,
    menu: Option<Popup>,
    panel: Option<FolderPanel>,
    editor: Option<Popup>,
    drop_zone: Option<OwnedWindow>,
    drag: Option<Drag>,
    press: Option<(u64, POINT)>,
    worker: Option<IconWorker>,
    pending: HashSet<IconKey>,
    unavailable: HashSet<IconKey>,
    icons: HashMap<IconKey, CachedIcon>,
    usage: u64,
    sequence: usize,
    paused: bool,
}

pub fn configure(comp: &Compositor) {
    COMPOSITOR.with(|value| *value.borrow_mut() = Some(comp.clone()));
    crate::gamemode::register("desktop tiles", pause_for_game, resume_after_game);
    sync_preferences();
}

pub fn has_hosts() -> bool {
    with_manager(|manager| !manager.hosts.is_empty()).unwrap_or(false)
}

pub fn toggle(owner: HWND) {
    if COMPOSITOR.with(|slot| slot.borrow().is_none()) {
        message(
            owner,
            prefs::tr("Ubin desktop tidak tersedia dalam mode aman."),
        );
        return;
    }
    prefs::update(|s| s.desktop_tiles = !s.desktop_tiles);
    sync_preferences();
}

pub fn sync_preferences() {
    if !prefs::get().desktop_tiles {
        destroy_manager();
        return;
    }
    if crate::gamemode::is_active() {
        return;
    }
    if with_manager(|_| ()).is_some() {
        return;
    }
    {
        let Some(comp) = COMPOSITOR.with(|slot| slot.borrow().clone()) else {
            return;
        };
        match Manager::new(comp) {
            Ok(manager) => MANAGER.with(|slot| *slot.borrow_mut() = Some(manager)),
            Err(()) => nacre_platform::log::line("tiles", "desktop tile initialization failed"),
        }
    }
    reconcile();
}

fn destroy_manager() {
    let manager = MANAGER.with(|slot| slot.try_borrow_mut().ok()?.take());
    if let Some(mut manager) = manager {
        manager.cancel_interaction();
    }
}

pub(super) fn reload_imported() {
    destroy_manager();
    sync_preferences();
}

pub fn shutdown() {
    destroy_manager();
    COMPOSITOR.with(|slot| slot.borrow_mut().take());
}

pub fn refresh_material() {
    with_manager(|m| {
        if !m.paused {
            m.refresh();
            m.paint_panel();
        }
    });
}

pub fn reconcile() {
    with_manager(|manager| manager.reconcile());
}

fn pause_for_game() {
    with_manager(|manager| {
        manager.paused = true;
        manager.drop_zone = None;
        manager.cancel_interaction();
        manager.worker = None;
        manager.pending.clear();
        manager.unavailable.clear();
        for host in &mut manager.hosts {
            host.hide();
        }
    });
}

fn resume_after_game() {
    with_manager(|manager| manager.paused = false);
    sync_preferences();
    reconcile();
}

fn can_add(owner: HWND) -> bool {
    if COMPOSITOR.with(|slot| slot.borrow().is_none()) {
        message(
            owner,
            prefs::tr("Ubin desktop tidak tersedia dalam mode aman."),
        );
        return false;
    }
    if !prefs::get().desktop_tiles || crate::gamemode::is_active() {
        message(owner, prefs::tr("Aktifkan Ubin desktop terlebih dahulu."));
        return false;
    }
    match with_manager(|manager| manager.tiles.len() < tiles::MAX_TILES) {
        Some(true) => true,
        Some(false) => {
            message(owner, prefs::tr("Batas 60 ubin tercapai."));
            false
        }
        None => {
            message(
                owner,
                prefs::tr("Berkas ubin tidak dapat dibaca atau disimpan."),
            );
            false
        }
    }
}

pub fn pick(owner: HWND) {
    if !can_add(owner) {
        return;
    }
    let choices = vec![
        prefs::tr("Pilih berkas aplikasi"),
        prefs::tr("Pilih aplikasi terpasang"),
        prefs::tr("Seret dari Explorer"),
    ];
    match dialog::choose(owner, "Pilih sumber ubin", choices) {
        Some(0) => pick_file(owner),
        Some(1) => pick_app(owner),
        Some(2) => {
            with_manager(|m| m.show_drop_zone());
        }
        _ => {}
    }
}

fn pick_file(owner: HWND) {
    if !can_add(owner) {
        return;
    }
    let Some(path) = nacre_platform::desktop_tiles::pick_file(
        owner,
        prefs::tr("Pilih berkas aplikasi"),
        prefs::tr("Aplikasi atau pintasan"),
    ) else {
        return;
    };
    let Some(app) = AppTarget::from_dialog(&path) else {
        message(
            owner,
            prefs::tr("Target ubin tidak valid atau tidak tersedia."),
        );
        return;
    };
    let name = std::path::Path::new(&path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(prefs::tr("Ubin desktop"));
    add_tile(owner, name, app);
}

fn pick_app(owner: HWND) {
    if !can_add(owner) {
        return;
    }
    if let Some((name, app)) = choose_app(owner) {
        add_tile(owner, &name, app);
    }
}

fn choose_app(owner: HWND) -> Option<(String, AppTarget)> {
    let apps: Vec<_> = nacre_platform::apps::snapshot()
        .into_iter()
        .filter_map(|item| {
            let app = AppTarget::from_installed_app(&item.path)?;
            let name = tiles::sanitize_name(&item.name);
            (!name.is_empty()).then_some((name, app))
        })
        .collect();
    if apps.is_empty() {
        nacre_platform::apps::refresh(|| {});
        message(
            owner,
            prefs::tr("Indeks aplikasi belum siap. Coba lagi sebentar."),
        );
        return None;
    }
    let index = dialog::choose(
        owner,
        "Pilih aplikasi terpasang",
        apps.iter().map(|(name, _)| name.as_str()).collect(),
    )?;
    apps.into_iter().nth(index)
}

fn add_tile(owner: HWND, name: &str, app: AppTarget) {
    if !can_add(owner) {
        return;
    }
    let saved = with_manager(|manager| manager.add_apps(vec![(name.to_string(), app)], None))
        .unwrap_or(false);
    if !saved {
        message(
            owner,
            prefs::tr("Berkas ubin tidak dapat dibaca atau disimpan."),
        );
    }
}

fn new_app_tile(
    next: &[Tile],
    monitors: &[tiles::Monitor<'_>],
    selected: &monitor::Monitor,
    name: &str,
    app: AppTarget,
) -> Option<Tile> {
    let id = (1..=tiles::MAX_TILES as u64).find(|id| next.iter().all(|tile| tile.id() != *id))?;
    let occupied: Vec<_> = next
        .iter()
        .filter_map(|tile| tiles::place_tile(tile, monitors))
        .filter(|placement| placement.monitor == selected.device_name)
        .map(|placement| placement.bounds_dip)
        .collect();
    let rect = tiles::initial_position(
        Size {
            width: 112,
            height: 96,
        },
        tiles::work_area_dip(work_area(selected), selected.dpi),
        &occupied,
    )?;
    Tile::new(id, name, &selected.device_name, rect, TileKind::App(app))
}

pub(super) fn read() -> io::Result<Vec<Tile>> {
    let path = crate::paths::config_dir().join("tiles.txt");
    let file = match File::open(path) {
        Ok(file) => file,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => return Err(err),
    };
    let mut bytes = Vec::new();
    file.take((tiles::MAX_FILE_BYTES + 1) as u64)
        .read_to_end(&mut bytes)?;
    tiles::parse(&bytes, FileOrigin::Local).map_err(|_| io::Error::from(io::ErrorKind::InvalidData))
}

fn save(items: &[Tile]) -> io::Result<()> {
    let bytes = tiles::serialize(items).map_err(|_| io::Error::from(io::ErrorKind::InvalidData))?;
    let parent = crate::paths::config_dir();
    fs::create_dir_all(&parent)?;
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let temp = parent.join(format!("tiles.{}.{nonce}.tmp", std::process::id()));
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)?;
    let result = (|| {
        let mut file = file;
        file.write_all(bytes.as_bytes())?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, parent.join("tiles.txt"))
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

impl Manager {
    fn new(comp: Compositor) -> Result<Self, ()> {
        let tiles = read().map_err(|_| ())?;
        let gfx = Gfx::shared(&comp).map_err(|_| ())?;
        let notice = OwnedWindow::create(
            w!("ArchytTileCtl"),
            PCWSTR::null(),
            Some(notice_proc),
            WINDOW_EX_STYLE(0),
            WS_POPUP,
            MonitorRect {
                left: 0,
                top: 0,
                right: 1,
                bottom: 1,
            },
            Some(HWND_MESSAGE),
        )
        .map_err(|_| ())?;
        Ok(Self {
            comp,
            gfx,
            tiles,
            notice,
            monitors: Vec::new(),
            hosts: Vec::new(),
            menu: None,
            panel: None,
            editor: None,
            drop_zone: None,
            drag: None,
            press: None,
            worker: None,
            pending: HashSet::new(),
            unavailable: HashSet::new(),
            icons: HashMap::new(),
            usage: 0,
            sequence: 0,
            paused: false,
        })
    }

    fn reconcile(&mut self) {
        if self.paused {
            return;
        }
        self.cancel_interaction();
        self.drop_zone = None;
        self.monitors = monitor::enumerate();
        self.refresh();
        let monitors = core_monitors(&self.monitors);
        let mut changed = false;
        for tile in &mut self.tiles {
            if let Some(pos) = tiles::place_tile(tile, &monitors) {
                if pos.monitor != tile.monitor() || pos.bounds_dip != tile.bounds {
                    tile.set_monitor(pos.monitor);
                    tile.bounds = pos.bounds_dip;
                    changed = true;
                }
            }
        }
        if changed && save(&self.tiles).is_err() {
            nacre_platform::log::line("tiles", "desktop tile layout could not be saved");
        }
    }

    fn refresh(&mut self) {
        if self.paused || crate::gamemode::is_active() {
            return;
        }
        let desired: HashSet<_> = {
            let monitors = core_monitors(&self.monitors);
            self.tiles
                .iter()
                .filter_map(|tile| {
                    tiles::place_tile(tile, &monitors).map(|p| p.monitor.to_string())
                })
                .collect()
        };
        self.hosts.retain(|host| desired.contains(&host.device));
        for mon in &mut self.monitors {
            if !desired.contains(&mon.device_name) {
                continue;
            }
            let work = work_area(mon);
            if let Some(host) = self.hosts.iter_mut().find(|h| h.device == mon.device_name) {
                if host.work != work {
                    host.hide();
                    if host.window.place_desktop(work).is_err() {
                        continue;
                    }
                    host.work = work;
                }
                let dpi = host.window.dpi();
                mon.dpi = (dpi, dpi);
            } else if let Ok(host) = Host::create(&self.comp, &mon.device_name, work) {
                let dpi = host.window.dpi();
                mon.dpi = (dpi, dpi);
                self.hosts.push(host);
            }
        }
        let models = core_monitors(&self.monitors);
        let mut plans: Vec<_> = self
            .tiles
            .iter()
            .enumerate()
            .filter_map(|(index, tile)| {
                let p = tiles::place_tile(tile, &models)?;
                let monitor = models.iter().find(|m| m.device == p.monitor)?;
                Some((
                    index,
                    p.monitor.to_string(),
                    p.bounds_dip,
                    p.bounds_px,
                    monitor.dpi.0,
                ))
            })
            .collect();

        plans.sort_by_key(|(index, ..)| {
            let id = self.tiles[*index].id();
            (
                self.drag.as_ref().and_then(|d| d.destination) == Some(id),
                self.editor.as_ref().is_some_and(|edit| edit.tile == id),
            )
        });
        let mut wanted = Vec::new();
        for host in &mut self.hosts {
            let mut hits = Vec::new();
            let Ok(children) = host.surface.root.Children() else {
                host.hide();
                continue;
            };
            if children.RemoveAll().is_err() {
                host.hide();
                continue;
            }
            let _ = host.surface.root.SetSize(Vector2 {
                X: host.work.right.saturating_sub(host.work.left) as f32,
                Y: host.work.bottom.saturating_sub(host.work.top) as f32,
            });
            for &(index, ref device, dip, px, dpi) in &plans {
                if device != &host.device {
                    continue;
                }
                let tile = &self.tiles[index];
                let editing = self
                    .editor
                    .as_ref()
                    .is_some_and(|edit| edit.tile == tile.id());
                let relative = relative_rect(px, host.work);
                let size = Size {
                    width: dip.width,
                    height: dip.height,
                };
                let frames = match &tile.kind {
                    TileKind::App(app) => tiles::icon_layout(size)
                        .map(|layout| vec![(layout.icon, app)])
                        .unwrap_or_default(),
                    TileKind::Folder(folder) => tiles::folder_preview(size, folder.items().len())
                        .into_iter()
                        .flat_map(|p| p.icons)
                        .zip(folder.items().iter().map(|item| &item.app))
                        .collect(),
                };
                let icons: Vec<_> = frames
                    .into_iter()
                    .map(|(frame, target)| {
                        let request_px = tiles::dip_to_px(frame.width, dpi).max(1) as u32;
                        let graphic = if target.trust() == Trust::Trusted {
                            wanted.push((
                                (
                                    target.value().to_owned(),
                                    tiles::preferred_icon_size(request_px),
                                ),
                                target.clone(),
                            ));
                            best_icon(&mut self.icons, target.value(), request_px, &mut self.usage)
                        } else {
                            None
                        };
                        (frame, graphic)
                    })
                    .collect();
                let highlighted = self.drag.as_ref().and_then(|d| d.destination) == Some(tile.id());
                let key = PaintKey {
                    appearance:nacre_ui::material::appearance(),
                    size: Size {
                        width: relative.right - relative.left,
                        height: relative.bottom - relative.top,
                    },
                    dip: Size {
                        width: dip.width,
                        height: dip.height,
                    },
                    dpi,
                    editing,
                    highlighted,
                    name: tile.name().to_string(),
                    icons: icons
                        .iter()
                        .map(|(frame, g)| (*frame, g.as_ref().map(|(surface, ..)| surface.clone())))
                        .collect(),
                    folder: matches!(tile.kind, TileKind::Folder(_)),
                };
                if !host
                    .painted
                    .get(&tile.id())
                    .is_some_and(|paint| paint.key == key)
                {
                    let drawing = TileDraw {
                        comp: &self.comp,
                        gfx: &self.gfx,
                        relative,
                        dip,
                        dpi,
                    };
                    let Ok(visual) = drawing.draw(tile, &icons, editing, highlighted) else {
                        continue;
                    };
                    host.painted.insert(tile.id(), Painted { key, visual });
                }
                if let Some(painted) = host.painted.get(&tile.id()) {
                    if painted
                        .visual
                        .SetOffset(Vector3 {
                            X: relative.left as f32,
                            Y: relative.top as f32,
                            Z: 0.0,
                        })
                        .is_ok()
                        && children.InsertAtTop(&painted.visual).is_ok()
                    {
                        hits.push((tile.id(), px));
                    }
                }
            }
            host.painted
                .retain(|id, _| hits.iter().any(|(tile, _)| tile == id));
            if hits.is_empty() {
                host.hide();
                continue;
            }
            if host.hits != hits {
                let regions: Vec<_> = hits
                    .iter()
                    .map(|(_, rect)| relative_rect(*rect, host.work))
                    .collect();
                if !host.window.clip_to(&regions) {
                    host.hide();
                    continue;
                }
                host.hits = hits;
            }
            if !host.shown {
                host.window.show(true);
                host.shown = true;
            }
        }
        for (key, target) in wanted {
            self.request_icon(key, target);
        }
    }

    fn add_apps(&mut self, apps: Vec<(String, AppTarget)>, drop_point: Option<POINT>) -> bool {
        if self.paused || apps.is_empty() || self.tiles.len() + apps.len() > tiles::MAX_TILES {
            return false;
        }
        self.monitors = monitor::enumerate();
        let point = drop_point.or_else(cursor).unwrap_or_default();
        let Some(selected) = self.monitor_for(point) else {
            return false;
        };
        let monitors = core_monitors(&self.monitors);
        let mut next = self.tiles.clone();
        for (name, app) in apps {
            let Some(tile) = new_app_tile(&next, &monitors, selected, &name, app) else {
                return false;
            };
            next.push(tile);
        }
        if save(&next).is_err() {
            return false;
        }
        self.tiles = next;
        self.refresh();
        true
    }

    fn request_icon(&mut self, key: IconKey, target: AppTarget) {
        if self.icons.contains_key(&key)
            || self.pending.contains(&key)
            || self.unavailable.contains(&key)
            || target.is_unc()
            || target.value().to_ascii_lowercase().ends_with(".lnk")
        {
            return;
        }
        if self.worker.is_none() {
            self.worker = IconWorker::spawn(self.notice.hwnd(), WM_ICON_READY).ok();
        }
        let Some(worker) = &self.worker else { return };
        if worker.request.send((key.clone(), target)).is_ok() {
            self.pending.insert(key);
        }
    }

    fn icons_ready(&mut self) {
        if self.paused {
            return;
        }
        let mut changed = false;
        if let Some(worker) = &self.worker {
            while let Ok((key, result)) = worker.reply.try_recv() {
                self.pending.remove(&key);
                if !self
                    .tiles
                    .iter()
                    .any(|tile| folder::uses_path(tile, &key.0))
                {
                    continue;
                }
                let cached = result.and_then(|bmp| {
                    let surface = self.gfx.surface_from_bgra(bmp.w, bmp.h, &bmp.bgra).ok()?;
                    self.usage = self.usage.wrapping_add(1);
                    Some(CachedIcon {
                        surface,
                        width: bmp.w,
                        height: bmp.h,
                        used: self.usage,
                    })
                });
                if let Some(cached) = cached {
                    self.icons.insert(key, cached);
                    changed = true;
                } else {
                    self.unavailable.insert(key);
                }
            }
        }
        while self.icons.values().map(icon_bytes).sum::<usize>() > MAX_ICON_BYTES {
            let Some(key) = self
                .icons
                .iter()
                .min_by_key(|(_, v)| v.used)
                .map(|(k, _)| k.clone())
            else {
                break;
            };
            self.icons.remove(&key);
        }
        if changed {
            self.refresh();
            self.paint_panel();
        }
    }

    fn hit(&self, hwnd: HWND, point: POINT) -> Option<(u64, MonitorRect)> {
        self.hosts
            .iter()
            .find(|host| host.window.hwnd() == hwnd)?
            .hits
            .iter()
            .rev()
            .find(|(_, rect)| rect.contains((point.x, point.y)))
            .copied()
    }

    fn preview_item(&self, hwnd: HWND, id: u64, bounds: MonitorRect, pt: POINT) -> Option<usize> {
        let host = self.hosts.iter().find(|h| h.window.hwnd() == hwnd)?;
        let key = &host.painted.get(&id)?.key;
        if !key.folder { return None; }
        key.icons.iter().position(|(r, _)| {
            let left = bounds.left + tiles::dip_to_px(r.x, key.dpi);
            let top = bounds.top + tiles::dip_to_px(r.y, key.dpi);
            pt.x >= left && pt.x < left + tiles::dip_to_px(r.width, key.dpi).max(1)
                && pt.y >= top && pt.y < top + tiles::dip_to_px(r.height, key.dpi).max(1)
        })
    }

    fn on_tile(&self, id: u64) -> Option<(&Tile, MonitorRect)> {
        let tile = self.tiles.iter().find(|tile| tile.id() == id)?;
        let rect = self
            .hosts
            .iter()
            .flat_map(|h| &h.hits)
            .find(|(key, _)| *key == id)?
            .1;
        Some((tile, rect))
    }
}

fn icon_bytes(icon: &CachedIcon) -> usize {
    (icon.width * icon.height * 4) as usize
}

fn work_area(monitor: &monitor::Monitor) -> MonitorRect {
    if monitor.work_area.is_valid() {
        monitor.work_area
    } else {
        monitor.rect
    }
}

fn core_monitors(monitors: &[monitor::Monitor]) -> Vec<tiles::Monitor<'_>> {
    monitors
        .iter()
        .map(|m| tiles::Monitor {
            device: &m.device_name,
            primary: m.primary,
            work_px: work_area(m),
            dpi: m.dpi,
        })
        .collect()
}

fn relative_rect(rect: MonitorRect, origin: MonitorRect) -> MonitorRect {
    MonitorRect {
        left: rect.left.saturating_sub(origin.left),
        top: rect.top.saturating_sub(origin.top),
        right: rect.right.saturating_sub(origin.left),
        bottom: rect.bottom.saturating_sub(origin.top),
    }
}

impl Host {
    fn hide(&mut self) {
        self.shown = false;
        self.hits.clear();
        self.window.show(false);
    }

    fn create(comp: &Compositor, device: &str, work: MonitorRect) -> windows::core::Result<Self> {
        let window = OwnedWindow::create(
            w!("ArchytTileHost"),
            w!(""),
            Some(host_proc),
            WS_EX_ACCEPTFILES | WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            WS_POPUP,
            work,
            None,
        )?;
        window.place_desktop(work)?;
        let surface = host::attach(comp, window.hwnd(), (1.0, 1.0))?;
        Ok(Self {
            device: device.into(),
            work,
            surface,
            hits: Vec::new(),
            painted: HashMap::new(),
            shown: false,
            window,
        })
    }
}

fn cursor() -> Option<POINT> {
    let mut point = POINT::default();
    // SAFETY: The cursor API receives a writable POINT on this stack.
    unsafe { GetCursorPos(&mut point) }.ok()?;
    Some(point)
}

fn best_icon(
    icons: &mut HashMap<IconKey, CachedIcon>,
    target: &str,
    needed: u32,
    usage: &mut u64,
) -> Option<(CompositionDrawingSurface, u32, u32)> {
    let actual = icons
        .iter()
        .filter(|((path, _), _)| path == target)
        .map(|(_, icon)| icon.width.max(icon.height))
        .collect::<Vec<_>>();
    let pick = tiles::choose_icon_size(needed, &actual)?;
    let (_, icon) = icons
        .iter_mut()
        .find(|((path, _), icon)| path == target && icon.width.max(icon.height) == pick)?;
    *usage = usage.wrapping_add(1);
    icon.used = *usage;
    Some((icon.surface.clone(), icon.width, icon.height))
}

type Graphic = (CompositionDrawingSurface, u32, u32);

struct TileDraw<'a> {
    comp: &'a Compositor,
    gfx: &'a Gfx,
    relative: MonitorRect,
    dip: Rect,
    dpi: u32,
}

impl TileDraw<'_> {
    fn draw(
        &self,
        tile: &Tile,
        icons: &[(Rect, Option<Graphic>)],
        editing: bool,
        highlighted: bool,
    ) -> windows::core::Result<ContainerVisual> {
        let comp = self.comp;
        let region = self.relative;
        let width = region.right - region.left;
        let height = region.bottom - region.top;
        let node = comp.CreateContainerVisual()?;
        node.SetSize(Vector2 {
            X: width as f32,
            Y: height as f32,
        })?;
        let children = node.Children()?;
        let look = prefs::look(prefs::Role::Dark);
        let [r, g, b] = if look.dark {
            [27, 30, 38]
        } else {
            [39, 44, 53]
        };
        if !pixel_frame_active() {
            let bg = self.solid(
                Rect {
                    x: 0,
                    y: 0,
                    width,
                    height,
                },
                if highlighted {
                    prefs::accent_c(255)
                } else {
                    Color {
                        A: 238,
                        R: r,
                        G: g,
                        B: b,
                    }
                },
            )?;
            children.InsertAtTop(&bg)?;
        }
        self.material_frame(&children, Rect{x:0,y:0,width,height}, highlighted)?;
        if let Some(layout) = tiles::icon_layout(Size {
            width: self.dip.width,
            height: self.dip.height,
        }) {
            for (rect, icon) in icons {
                self.draw_icon(&children, self.pixels(*rect), icon.as_ref())?;
            }
            if icons.is_empty() {
                let frame = self.pixels(layout.icon);
                if let Some(v) = self.label("\u{25a1}", frame, (frame.height / 2).max(1), true)? {
                    children.InsertAtTop(&v)?;
                }
            }
            if let Some(label) = layout.label {
                let label = Rect {
                    x: tiles::dip_to_px(label.x, self.dpi),
                    y: tiles::dip_to_px(label.y, self.dpi),
                    width: tiles::dip_to_px(label.width, self.dpi).min(780),
                    height: tiles::dip_to_px(label.height, self.dpi).min(128),
                };
                if let Some(visual) = self.label(
                    tile.name(),
                    label,
                    tiles::dip_to_px(12, self.dpi).clamp(8, 36),
                    true,
                )? {
                    children.InsertAtTop(&visual)?;
                }
            }
        }
        if editing {
            let side = grip(self.dpi).min(width / 3).min(height / 3).max(1);
            for (x, y) in [
                (0, 0),
                ((width - side) / 2, 0),
                (width - side, 0),
                (width - side, (height - side) / 2),
                (width - side, height - side),
                ((width - side) / 2, height - side),
                (0, height - side),
                (0, (height - side) / 2),
            ] {
                let visual = self.solid(
                    Rect {
                        x,
                        y,
                        width: side,
                        height: side,
                    },
                    prefs::accent_c(255),
                )?;
                children.InsertAtTop(&visual)?;
            }
        }
        Ok(node)
    }

    fn pixels(&self, rect: Rect) -> Rect {
        Rect {
            x: tiles::dip_to_px(rect.x, self.dpi),
            y: tiles::dip_to_px(rect.y, self.dpi),
            width: tiles::dip_to_px(rect.width, self.dpi).max(1),
            height: tiles::dip_to_px(rect.height, self.dpi).max(1),
        }
    }

    fn draw_icon(
        &self,
        children: &windows::UI::Composition::VisualCollection,
        frame: Rect,
        icon: Option<&Graphic>,
    ) -> windows::core::Result<()> {
        if let Some((surface, w, h)) = icon {
            let original = (*w).max(*h);
            let displayed = tiles::icon_draw_size(frame.width as u32, original);
            let w = (u64::from(displayed) * u64::from(*w) / u64::from(original)).max(1) as i32;
            let h = (u64::from(displayed) * u64::from(*h) / u64::from(original)).max(1) as i32;
            let visual = self.image(
                surface,
                Rect {
                    x: frame.x + (frame.width - w) / 2,
                    y: frame.y + (frame.height - h) / 2,
                    width: w,
                    height: h,
                },
            )?;
            children.InsertAtTop(&visual)?;
        } else if let Some(visual) =
            self.label("▣", frame, (frame.height * 2 / 3).clamp(12, 64), true)?
        {
            children.InsertAtTop(&visual)?;
        }
        Ok(())
    }

    fn sprite(&self, rect: Rect) -> windows::core::Result<windows::UI::Composition::SpriteVisual> {
        let visual = self.comp.CreateSpriteVisual()?;
        visual.SetOffset(Vector3 {
            X: rect.x as f32,
            Y: rect.y as f32,
            Z: 0.0,
        })?;
        visual.SetSize(Vector2 {
            X: rect.width as f32,
            Y: rect.height as f32,
        })?;
        Ok(visual)
    }

    // Tiles share only colour and stroke. Each frame is one shape with no
    // backdrop, shadow, animation or noise surface.
    fn material_frame(
        &self,
        children: &windows::UI::Composition::VisualCollection,
        rect: Rect,
        selected: bool,
    ) -> windows::core::Result<()> {
        let Some(a) = nacre_ui::material::appearance() else { return Ok(()) };
        let colors = a.colors(true);
        let fill = if selected { a.accent.map(|v| v / 3) } else { colors.fill };
        let outline = nacre_core::material::enforce_contrast(fill, 255, [255; 3], colors.icon, colors.outline).outline;
        if pixel_frame_active() {
            let frame=nacre_core::material::pixel::Frame::new(self.dpi as f32/96.,a.material.stroke,false,fill,outline,[0;3]);
            let visual=self.sprite(rect)?;
            visual.SetIsPixelSnappingEnabled(true)?;
            visual.SetBrush(&nacre_ui::pixel::brush(self.comp,frame)?)?;
            return children.InsertAtTop(&visual);
        }
        let color = |[r, g, b]: [u8; 3]| Color { A: 255, R: r, G: g, B: b };
        let stroke = f32::from(a.material.stroke) * self.dpi as f32 / 96.;
        let size = Vector2 { X: rect.width as f32, Y: rect.height as f32 };
        let geo = self.comp.CreateRoundedRectangleGeometry()?;
        geo.SetSize(Vector2 { X: (size.X - stroke).max(0.), Y: (size.Y - stroke).max(0.) })?;
        geo.SetOffset(Vector2 { X: stroke / 2., Y: stroke / 2. })?;
        let radius = (f32::from(a.material.radius) * self.dpi as f32 / 96.).min(size.X.min(size.Y) / 2.);
        geo.SetCornerRadius(Vector2 { X: radius, Y: radius })?;
        let shape = self.comp.CreateSpriteShapeWithGeometry(&geo)?;
        shape.SetFillBrush(&self.comp.CreateColorBrushWithColor(color(fill))?)?;
        shape.SetStrokeThickness(stroke)?;
        shape.SetStrokeBrush(&self.comp.CreateColorBrushWithColor(color(outline))?)?;
        let visual = self.comp.CreateShapeVisual()?;
        visual.Shapes()?.Append(&shape)?;
        visual.SetSize(size)?;
        visual.SetOffset(Vector3 { X: rect.x as f32, Y: rect.y as f32, Z: 0. })?;
        children.InsertAtTop(&visual)
    }

    fn solid(
        &self,
        rect: Rect,
        color: Color,
    ) -> windows::core::Result<windows::UI::Composition::SpriteVisual> {
        let visual = self.sprite(rect)?;
        visual.SetBrush(&self.comp.CreateColorBrushWithColor(color)?)?;
        Ok(visual)
    }

    fn image(
        &self,
        surface: &CompositionDrawingSurface,
        rect: Rect,
    ) -> windows::core::Result<windows::UI::Composition::SpriteVisual> {
        let brush = self.comp.CreateSurfaceBrushWithSurface(surface)?;
        brush.SetStretch(CompositionStretch::Fill)?;
        let visual = self.sprite(rect)?;
        visual.SetBrush(&brush)?;
        Ok(visual)
    }

    fn label(
        &self,
        text: &str,
        rect: Rect,
        px: i32,
        center: bool,
    ) -> windows::core::Result<Option<windows::UI::Composition::SpriteVisual>> {
        let style = text::Style { px, weight: 500 };
        let width = if center {
            text::measure(text, &style)
                .0
                .saturating_add(2)
                .min(rect.width)
        } else {
            rect.width
        };
        let Some(bitmap) = text::render(text, &style, width, rect.height) else {
            return Ok(None);
        };
        let surface = self
            .gfx
            .surface_from_bgra(bitmap.w, bitmap.h, &bitmap.bgra)?;
        self.image(
            &surface,
            Rect {
                x: rect.x + (rect.width - width) / 2,
                width,
                ..rect
            },
        )
        .map(Some)
    }
}

fn pixel_frame_active() -> bool {
    nacre_ui::material::appearance().is_some_and(|a|a.material.style==nacre_core::material::Style::Pixel && !a.solid)
}

fn grip(dpi: u32) -> i32 {
    tiles::dip_to_px(9, dpi).clamp(5, 30)
}

fn resize_handle(r: MonitorRect, pt: POINT, dpi: u32) -> Option<Handle> {
    let edge = grip(dpi)
        .min((r.right - r.left) / 3)
        .min((r.bottom - r.top) / 3)
        .max(1);
    let x = pt.x - r.left;
    let y = pt.y - r.top;
    let right = r.right - pt.x <= edge;
    let bottom = r.bottom - pt.y <= edge;
    let mid_x = (x - (r.right - r.left) / 2).abs() <= edge;
    let mid_y = (y - (r.bottom - r.top) / 2).abs() <= edge;
    match (x < edge, right, y < edge, bottom, mid_x, mid_y) {
        (true, _, true, _, _, _) => Some(Handle::TopLeft),
        (_, true, true, _, _, _) => Some(Handle::TopRight),
        (true, _, _, true, _, _) => Some(Handle::BottomLeft),
        (_, true, _, true, _, _) => Some(Handle::BottomRight),
        (_, _, true, _, true, _) => Some(Handle::Top),
        (_, _, _, true, true, _) => Some(Handle::Bottom),
        (true, _, _, _, _, true) => Some(Handle::Left),
        (_, true, _, _, _, true) => Some(Handle::Right),
        _ => None,
    }
}

impl Manager {
    fn next_cookie(&mut self) -> usize {
        self.sequence = self.sequence.wrapping_add(1).max(1);
        self.sequence
    }

    fn monitor_for(&self, point: POINT) -> Option<&monitor::Monitor> {
        self.monitors
            .iter()
            .find(|m| m.rect.contains((point.x, point.y)))
            .or_else(|| self.monitors.iter().find(|m| m.primary))
            .or_else(|| self.monitors.first())
    }

    fn register_popup(&self, popup: &Popup, tile: Option<MonitorRect>) {
        let coords = |r: MonitorRect| (r.left, r.top, r.right, r.bottom);
        input::begin_dismiss_with_cookie(
            coords(popup.bounds),
            tile.map(coords),
            popup.window.hwnd().0 as isize,
            self.notice.hwnd().0 as isize,
            WM_TILE_DISMISS,
            popup.cookie,
        );
    }

    fn open_menu(&mut self, id: u64, point: POINT) {
        self.cancel_interaction();
        self.refresh();
        let Some((_, rect)) = self.on_tile(id) else {
            return;
        };
        let Some(mon) = self.monitor_for(POINT {
            x: rect.left,
            y: rect.top,
        }) else {
            return;
        };
        let work = work_area(mon);
        let dpi = mon.dpi.0;
        let mut actions = vec![
            (OPEN, "Buka"),
            (EDIT, "Edit ukuran dan posisi"),
            (RENAME, "Ubah nama ubin"),
        ];
        if matches!(
            self.on_tile(id).map(|(t, _)| &t.kind),
            Some(TileKind::Folder(_))
        ) {
            actions.extend([
                (GROUP, "Tambah ubin ke folder"),
                (EXTRACT, "Keluarkan item ke desktop"),
                (REMOVE_ITEM, "Hapus item dari folder"),
            ]);
        } else {
            actions.push((GROUP, "Buat folder dari ubin lain"));
        }
        if self.on_tile(id).is_some_and(|(tile, _)| match &tile.kind {
            TileKind::App(_) => true,
            TileKind::Folder(folder) => folder.items().len() < 4,
        }) {
            actions.push((ADD_APP, "Tambah aplikasi ke ubin"));
        }
        actions.push((REMOVE, "Hapus ubin"));
        let width = tiles::dip_to_px(240, dpi);
        let row = tiles::dip_to_px(30, dpi);
        let bounds = anchored(work, point.x, point.y, width, row * actions.len() as i32);
        let Ok(window) = OwnedWindow::create(
            w!("ArchytTileMenu"),
            PCWSTR::null(),
            Some(menu_proc),
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            WS_POPUP,
            bounds,
            None,
        ) else {
            return;
        };
        for (line, (action, title)) in actions.into_iter().enumerate() {
            if !child(
                window.hwnd(),
                w!("BUTTON"),
                title,
                action,
                0,
                row * line as i32,
                width,
                row,
                BS_PUSHBUTTON as u32,
            ) {
                return;
            }
        }
        let popup = Popup {
            tile: id,
            window,
            cookie: self.next_cookie(),
            bounds,
        };
        popup.window.show(true);
        self.register_popup(&popup, None);
        self.menu = Some(popup);
    }

    fn begin_edit(&mut self, id: u64, merge_only: bool) {
        self.cancel_interaction();
        let Some((_, tile_rect)) = self.on_tile(id) else {
            return;
        };
        let Some(mon) = self.monitor_for(POINT {
            x: tile_rect.left,
            y: tile_rect.top,
        }) else {
            return;
        };
        let work = work_area(mon);
        let width = tiles::dip_to_px(280, mon.dpi.0);
        let height = tiles::dip_to_px(68, mon.dpi.0);
        let gap = tiles::dip_to_px(5, mon.dpi.0);
        let below = tile_rect.bottom.saturating_add(gap);
        let y = if below.saturating_add(height) <= work.bottom {
            below
        } else {
            tile_rect.top.saturating_sub(height + gap)
        };
        let bounds = anchored(work, tile_rect.left, y, width, height);
        let title = HSTRING::from(format!(
            "{} — {}",
            prefs::tr(if merge_only {
                "Gabungkan ubin"
            } else {
                "Mode edit ubin"
            }),
            self.tiles
                .iter()
                .find(|t| t.id() == id)
                .map(Tile::name)
                .unwrap_or_default()
        ));
        let Ok(window) = OwnedWindow::create(
            w!("ArchytTileEdit"),
            PCWSTR(title.as_ptr()),
            Some(edit_proc),
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            WS_POPUP | WS_CAPTION | WS_SYSMENU,
            bounds,
            None,
        ) else {
            return;
        };
        let _ = child(
            window.hwnd(),
            w!("STATIC"),
            if merge_only {
                "Lepas pada ubin yang disorot. Esc membatalkan."
            } else {
                "Panah memindahkan, Shift+panah mengubah ukuran. Esc keluar."
            },
            0,
            7,
            6,
            width - 16,
            height - 28,
            0,
        );
        let popup = Popup {
            tile: id,
            window,
            cookie: self.next_cookie(),
            bounds,
        };
        // SAFETY: The user initiated an edit or drag. This thread owns the keyboard helper.
        unsafe {
            let _ = ShowWindow(popup.window.hwnd(), SW_SHOW);
            let _ = SetForegroundWindow(popup.window.hwnd());
        }
        self.register_popup(&popup, Some(tile_rect));
        self.editor = Some(popup);
        self.refresh();
    }

    fn begin_drag(&mut self, id: u64, point: POINT, merge_only: bool) {
        let Some(editor) = self.editor.as_ref().filter(|edit| edit.tile == id) else {
            return;
        };
        let Some((tile, rect)) = self.on_tile(id) else {
            return;
        };
        let Some(mon) = self.monitor_for(POINT {
            x: rect.left,
            y: rect.top,
        }) else {
            return;
        };
        self.drag = Some(Drag {
            original: tile.clone(),
            cursor: point,
            offset: Point {
                x: tiles::px_to_dip(point.x - rect.left, mon.dpi.0),
                y: tiles::px_to_dip(point.y - rect.top, mon.dpi.1),
            },
            resize: if merge_only {
                None
            } else {
                resize_handle(rect, point, mon.dpi.0)
            },
            origin: mon.clone(),
            started: false,
            merge_only,
            destination: None,
        });
        // SAFETY: The editor is the active, same-thread HWND and owns capture until release or cancellation.
        unsafe {
            let _ = SetForegroundWindow(editor.window.hwnd());
            let _ = SetCapture(editor.window.hwnd());
            if GetCapture() != editor.window.hwnd() {
                self.drag = None;
            }
        }
    }

    fn drag_to(&mut self, point: POINT) {
        let Some(drag) = &self.drag else { return };
        if !drag.started
            && !tiles::drag_threshold(
                Point {
                    x: drag.cursor.x,
                    y: drag.cursor.y,
                },
                Point {
                    x: point.x,
                    y: point.y,
                },
            )
        {
            return;
        }
        let destination = if drag.resize.is_none() && matches!(drag.original.kind, TileKind::App(_))
        {
            self.hosts
                .iter()
                .flat_map(|h| h.hits.iter().rev())
                .find(|(id, r)| *id != drag.original.id() && r.contains((point.x, point.y)))
                .and_then(|(id, _)| self.tiles.iter().find(|t| t.id() == *id))
                .filter(|t| match &t.kind {
                    TileKind::App(_) => true,
                    TileKind::Folder(f) => f.items().len() < tiles::MAX_FOLDER_ITEMS,
                })
                .map(Tile::id)
        } else {
            None
        };
        let previous = drag.destination;
        let Some(drag) = self.drag.as_mut() else {
            return;
        };
        drag.started = true;
        drag.destination = destination;
        if destination.is_some() {
            // Keep the destination visible while the pointer hovers over it.
            if previous != destination {
                if let Some(tile) = self.tiles.iter_mut().find(|t| t.id() == drag.original.id()) {
                    *tile = drag.original.clone();
                }
                self.refresh();
            }
            return;
        }
        if previous.is_some() {
            self.refresh();
        }
        let Some(drag) = &self.drag else { return };
        if drag.merge_only {
            return;
        }
        let monitor = if drag.resize.is_some() {
            Some(&drag.origin)
        } else {
            self.monitor_for(point)
        };
        let Some(mon) = monitor else { return };
        let work = work_area(mon);
        let (dx, dy) = mon.dpi;
        let area = tiles::work_area_dip(work, (dx, dy));
        let bounds = if let Some(handle) = drag.resize {
            tiles::resize_from_handle(
                drag.original.bounds,
                handle,
                Point {
                    x: tiles::px_to_dip(point.x.saturating_sub(drag.cursor.x), dx),
                    y: tiles::px_to_dip(point.y.saturating_sub(drag.cursor.y), dy),
                },
                area,
            )
        } else {
            tiles::fit_in_work_area(
                Rect {
                    x: tiles::px_to_dip(point.x.saturating_sub(work.left), dx)
                        .saturating_sub(drag.offset.x),
                    y: tiles::px_to_dip(point.y.saturating_sub(work.top), dy)
                        .saturating_sub(drag.offset.y),
                    ..drag.original.bounds
                },
                area,
            )
        };
        if let Some(bounds) = bounds {
            let device = mon.device_name.clone();
            if let Some(tile) = self.tiles.iter_mut().find(|t| t.id() == drag.original.id()) {
                if tile.bounds != bounds || tile.monitor() != device {
                    tile.bounds = bounds;
                    tile.set_monitor(&device);
                    self.refresh();
                }
            }
        }
    }

    fn finish_drag(&mut self, commit: bool) {
        let Some(drag) = self.drag.take() else { return };
        let mut grouped = false;
        let saved = if commit && drag.started {
            if let Some(destination) = drag.destination {
                let mut next = self.tiles.clone();
                grouped = tiles::group_tiles(
                    &mut next,
                    destination,
                    drag.original.id(),
                    prefs::tr("Folder baru"),
                ) && save(&next).is_ok();
                if grouped {
                    self.tiles = next;
                }
                grouped
            } else {
                drag.merge_only || save(&self.tiles).is_ok()
            }
        } else {
            false
        };
        if !saved {
            if let Some(tile) = self.tiles.iter_mut().find(|t| t.id() == drag.original.id()) {
                *tile = drag.original;
            }
            if commit && drag.started {
                nacre_platform::log::line("tiles", "desktop tile layout could not be saved");
            }
        }
        if let Some(edit) = &self.editor {
            // SAFETY: Release only capture owned by this editor, never another HWND's capture.
            unsafe {
                if GetCapture() == edit.window.hwnd() {
                    let _ = ReleaseCapture();
                }
            }
        }
        if grouped || drag.merge_only {
            self.editor = None;
        }
        self.refresh();
        if let Some(edit) = &self.editor {
            if let Some((_, rect)) = self.on_tile(edit.tile) {
                // Keep the keyboard helper close after a move across monitors.
                if !drag.origin.rect.contains((rect.left, rect.top)) {
                    let id = edit.tile;
                    self.begin_edit(id, false);
                } else {
                    self.register_popup(edit, Some(rect));
                }
            }
        }
    }

    fn cancel_interaction(&mut self) {
        self.panel = None;
        self.menu = None;
        if let Some(drag) = self.drag.take() {
            if let Some(tile) = self.tiles.iter_mut().find(|t| t.id() == drag.original.id()) {
                *tile = drag.original;
            }
        }
        // SAFETY: Release only capture held by a tile host or its editor, both owned by this manager.
        unsafe {
            let captured = GetCapture();
            if self
                .editor
                .as_ref()
                .is_some_and(|edit| edit.window.hwnd() == captured)
                || self.hosts.iter().any(|host| host.window.hwnd() == captured)
            {
                let _ = ReleaseCapture();
            }
        }
        self.editor = None;
        self.press = None;
    }
}

fn anchored(work: MonitorRect, x: i32, y: i32, w: i32, h: i32) -> MonitorRect {
    let w = w.min(work.right.saturating_sub(work.left)).max(1);
    let h = h.min(work.bottom.saturating_sub(work.top)).max(1);
    let left = x.clamp(work.left, work.right - w);
    let top = y.clamp(work.top, work.bottom - h);
    MonitorRect {
        left,
        top,
        right: left + w,
        bottom: top + h,
    }
}

#[allow(clippy::too_many_arguments)]
fn child(
    owner: HWND,
    class: PCWSTR,
    label: &'static str,
    id: usize,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    style: u32,
) -> bool {
    let text = HSTRING::from(prefs::tr(label));
    // SAFETY: Owner is live and belongs to ARCHYT. Standard control classes
    // copy the window title during the synchronous call.
    unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            PCWSTR(text.as_ptr()),
            WS_CHILD | WS_VISIBLE | WINDOW_STYLE(style),
            x,
            y,
            w.max(1),
            h.max(1),
            Some(owner),
            Some(HMENU(id as *mut _)),
            None,
            None,
        )
        .is_ok()
    }
}

fn message(owner: HWND, text: &str) {
    let text = HSTRING::from(text);
    // SAFETY: The text and static title outlive the modal MessageBoxW call.
    unsafe {
        let _ = MessageBoxW(
            Some(owner),
            PCWSTR(text.as_ptr()),
            w!("ARCHYT"),
            MB_OK | MB_ICONINFORMATION,
        );
    }
}

fn perform(owner: HWND, command: usize, id: u64) {
    if crate::gamemode::is_active() {
        return;
    }
    match command {
        OPEN => {
            let target = with_manager(|manager| {
                let tile = manager.tiles.iter().find(|t| t.id() == id)?;
                match &tile.kind {
                    TileKind::App(app) => Some(app.clone()),
                    TileKind::Folder(_) => {
                        manager.open_panel(id);
                        None
                    }
                }
            })
            .flatten();
            if let Some(app) = target {
                open_target(owner, id, None, app);
            }
        }
        ADD_APP | GROUP | REMOVE_ITEM | EXTRACT => folder::manage_items(owner, id, command),
        EDIT => {
            with_manager(|manager| manager.begin_edit(id, false));
        }
        RENAME | REMOVE => {
            let Some(old_name) = with_manager(|manager| {
                manager
                    .tiles
                    .iter()
                    .find(|t| t.id() == id)
                    .map(|t| t.name().to_string())
            })
            .flatten() else {
                return;
            };
            let name = if command == RENAME {
                let Some(name) = dialog::rename(owner, &old_name) else {
                    return;
                };
                Some(name)
            } else {
                None
            };
            let saved = with_manager(|manager| {
                let mut next = manager.tiles.clone();
                if let Some(name) = name {
                    if !next
                        .iter_mut()
                        .find(|t| t.id() == id)
                        .is_some_and(|t| t.rename(&name))
                    {
                        return false;
                    }
                } else {
                    next.retain(|t| t.id() != id);
                }
                if save(&next).is_err() {
                    return false;
                }
                manager.tiles = next;
                manager.icons.retain(|(path, _), _| {
                    manager.tiles.iter().any(|t| folder::uses_path(t, path))
                });
                manager
                    .unavailable
                    .retain(|(path, _)| manager.tiles.iter().any(|t| folder::uses_path(t, path)));
                manager.refresh();
                true
            })
            .unwrap_or(false);
            if !saved {
                message(
                    owner,
                    prefs::tr("Berkas ubin tidak dapat dibaca atau disimpan."),
                );
            }
        }
        _ => {}
    }
}

fn open_target(owner: HWND, id: u64, index: Option<usize>, mut app: AppTarget) {
    if crate::gamemode::is_active() {
        return;
    }
    if app.trust() == Trust::Unconfirmed {
        let title = HSTRING::from(prefs::tr("Buka ubin ini?"));
        let body = HSTRING::from(format!(
            "{}\n\n{}",
            prefs::tr("Target ini belum dikonfirmasi."),
            app.value()
        ));
        // SAFETY: Title and body are retained throughout the modal confirmation.
        if unsafe {
            MessageBoxW(
                Some(owner),
                PCWSTR(body.as_ptr()),
                PCWSTR(title.as_ptr()),
                MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING,
            )
        } != IDYES
            || crate::gamemode::is_active()
        {
            return;
        }
        let confirmed = with_manager(|manager| {
            let mut next = manager.tiles.clone();
            let Some(target) =
                folder::target_mut(&mut next, id, index).filter(|target| **target == app)
            else {
                return false;
            };
            target.confirm();
            if save(&next).is_err() {
                return false;
            }
            manager.tiles = next;
            manager.refresh();
            true
        })
        .unwrap_or(false);
        if !confirmed {
            message(
                owner,
                prefs::tr("Berkas ubin tidak dapat dibaca atau disimpan."),
            );
            return;
        }
    }
    app.confirm();
    nacre_platform::launch::open_tile(&app);
}

unsafe extern "system" fn host_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_DROPFILES => {
            gestures::accept_files(hwnd, wp);
            LRESULT(0)
        }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_WINDOWPOSCHANGING => {
            // SAFETY: WM_WINDOWPOSCHANGING carries a writable WINDOWPOS for this HWND.
            unsafe {
                if let Some(position) = (lp.0 as *mut WINDOWPOS).as_mut() {
                    position.flags |= SWP_NOACTIVATE;
                    if position.flags.0 & SWP_NOZORDER.0 == 0 {
                        position.hwndInsertAfter = HWND_BOTTOM;
                    }
                }
                DefWindowProcW(hwnd, msg, wp, lp)
            }
        }
        WM_DPICHANGED | WM_DISPLAYCHANGE | WM_SETTINGCHANGE => {
            if with_manager(|manager| !manager.paused && manager.drag.is_none()).unwrap_or(false) {
                crate::mainwin::notify_monitor_change();
            }
            LRESULT(0)
        }
        WM_CAPTURECHANGED | WM_CANCELMODE => {
            with_manager(|manager| manager.press = None);
            LRESULT(0)
        }
        WM_MOUSEMOVE if wp.0 & 1 != 0 => {
            with_manager(|m| {
                let Some((id, start)) = m.press else { return };
                let Some(now) = cursor() else { return };
                if tiles::drag_threshold(
                    Point {
                        x: start.x,
                        y: start.y,
                    },
                    Point { x: now.x, y: now.y },
                ) && m
                    .tiles
                    .iter()
                    .any(|t| t.id() == id && matches!(t.kind, TileKind::App(_)))
                {
                    m.begin_edit(id, true);
                    m.begin_drag(id, start, true);
                    if m.drag.is_some() {
                        m.drag_to(now);
                    } else {
                        m.cancel_interaction();
                        m.refresh();
                    }
                }
            });
            LRESULT(0)
        }
        WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONUP => {
            if crate::gamemode::is_active() {
                return LRESULT(0);
            }
            let Some(pt) = cursor() else {
                return LRESULT(0);
            };
            let action = with_manager(|manager| {
                let id = manager.hit(hwnd, pt).map(|(id, _)| id);
                match msg {
                    WM_RBUTTONUP => {
                        if let Some(id) = id {
                            manager.open_menu(id, pt);
                        }
                    }
                    WM_LBUTTONDOWN => {
                        if let Some(id) = id {
                            if manager.editor.as_ref().is_some_and(|edit| edit.tile == id) {
                                manager.begin_drag(id, pt, false);
                            } else {
                                if manager.editor.is_some() {
                                    manager.cancel_interaction();
                                    manager.refresh();
                                }
                                manager.press = Some((id, pt));
                                // SAFETY: This is the clicked tile host on the current UI thread.
                                unsafe {
                                    let _ = SetCapture(hwnd);
                                }
                            }
                        }
                    }
                    WM_LBUTTONUP => {
                        let pressed = manager.press.take();
                        // SAFETY: The tile only releases capture if it owns it.
                        unsafe {
                            if GetCapture() == hwnd {
                                let _ = ReleaseCapture();
                            }
                        }
                        if let Some((pressed_id, start)) = pressed {
                            let (id, bounds) = manager.hit(hwnd, pt)?;
                            if id != pressed_id { return None; }
                            let index = manager.preview_item(hwnd, id, bounds, pt);
                            if index != manager.preview_item(hwnd, id, bounds, start) { return None; }
                            let item = match index {
                                Some(index) => {
                                    let (tile, _) = manager.on_tile(id)?;
                                    let TileKind::Folder(folder) = &tile.kind else { return None };
                                    Some((index, folder.items().get(index)?.app.clone()))
                                }
                                None => None,
                            };
                            return Some((id, item));
                        }
                    }
                    _ => {}
                }
                None
            })
            .flatten();
            if let Some((id, item)) = action {
                if let Some((index, app)) = item {
                    open_target(hwnd, id, Some(index), app);
                } else {
                    perform(hwnd, OPEN, id);
                }
            }
            LRESULT(0)
        }
        // SAFETY: These are the original parameters supplied by Win32 dispatch.
        _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}

unsafe extern "system" fn edit_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_KEYDOWN if wp.0 == VK_ESCAPE.0 as usize => {
            with_manager(|manager| {
                manager.cancel_interaction();
                manager.refresh();
            });
            LRESULT(0)
        }
        WM_KEYDOWN => {
            gestures::edit_key(wp);
            LRESULT(0)
        }
        WM_CLOSE | WM_ACTIVATE if msg == WM_CLOSE || wp.0 & 0xffff == 0 => {
            with_manager(|manager| {
                manager.cancel_interaction();
                manager.refresh();
            });
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            if let Some(pt) = cursor() {
                with_manager(|manager| manager.drag_to(pt));
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            if let Some(pt) = cursor() {
                with_manager(|manager| manager.drag_to(pt));
            }
            with_manager(|manager| manager.finish_drag(true));
            LRESULT(0)
        }
        WM_CAPTURECHANGED | WM_CANCELMODE => {
            with_manager(|manager| manager.finish_drag(false));
            LRESULT(0)
        }
        // SAFETY: These are the original parameters supplied by Win32 dispatch.
        _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}

unsafe extern "system" fn menu_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_COMMAND if wp.0 >> 16 == 0 => {
            with_manager(|manager| {
                if let Some(popup) = manager
                    .menu
                    .as_ref()
                    .filter(|popup| popup.window.hwnd() == hwnd)
                {
                    // SAFETY: The manager HWND is owned by the same thread. Only integer IDs are posted.
                    unsafe {
                        let _ = PostMessageW(
                            Some(manager.notice.hwnd()),
                            WM_MENU_ACTION,
                            WPARAM(wp.0 & 0xffff),
                            LPARAM(popup.cookie as isize),
                        );
                    }
                }
            });
            LRESULT(0)
        }
        // SAFETY: These are the original parameters supplied by Win32 dispatch.
        _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}

unsafe extern "system" fn notice_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_ICON_READY => {
            with_manager(|manager| manager.icons_ready());
            LRESULT(0)
        }
        WM_TILE_DISMISS => {
            with_manager(|manager| {
                if manager
                    .panel
                    .as_ref()
                    .is_some_and(|p| p.popup.cookie == wp.0)
                {
                    manager.panel = None;
                } else if manager.menu.as_ref().is_some_and(|p| p.cookie == wp.0)
                    || manager.editor.as_ref().is_some_and(|p| p.cookie == wp.0)
                {
                    manager.cancel_interaction();
                    manager.refresh();
                }
            });
            LRESULT(0)
        }
        WM_MENU_ACTION => {
            let tile = with_manager(|manager| {
                if manager
                    .menu
                    .as_ref()
                    .is_some_and(|p| p.cookie == lp.0 as usize)
                {
                    return manager.menu.take().map(|p| p.tile);
                }
                None
            })
            .flatten();
            if let Some(id) = tile {
                perform(crate::mainwin::handle().unwrap_or(hwnd), wp.0, id);
            }
            LRESULT(0)
        }
        // SAFETY: These are the original parameters supplied by Win32 dispatch.
        _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}
