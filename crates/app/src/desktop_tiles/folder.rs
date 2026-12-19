use super::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_DOWN, VK_LEFT, VK_RETURN, VK_RIGHT, VK_UP};

pub(super) struct FolderPanel {
    pub(super) popup: Popup,
    surface: Surface,
    grid: tiles::PanelGrid,
    dpi: u32,
    selected: usize,
    first_row: usize,
    pressed: Option<usize>,
    hits: Vec<(usize, Rect)>,
}

pub(super) fn uses_path(tile: &Tile, path: &str) -> bool {
    let matches = |a: &AppTarget| a.trust() == Trust::Trusted && a.value() == path;
    match &tile.kind {
        TileKind::App(a) => matches(a),
        TileKind::Folder(f) => f.items().iter().any(|i| matches(&i.app)),
    }
}

pub(super) fn target_mut(
    data: &mut [Tile],
    id: u64,
    index: Option<usize>,
) -> Option<&mut AppTarget> {
    match (&mut data.iter_mut().find(|t| t.id() == id)?.kind, index) {
        (TileKind::App(a), None) => Some(a),
        (TileKind::Folder(f), Some(i)) => Some(&mut f.items_mut().get_mut(i)?.app),
        _ => None,
    }
}

pub(super) fn manage_items(owner: HWND, id: u64, command: usize) {
    let Some(snapshot) = with_manager(|m| m.tiles.clone()) else {
        return;
    };
    let Some(dest) = snapshot.iter().find(|t| t.id() == id) else {
        return;
    };
    let mut next = snapshot.clone();
    if command == ADD_APP {
        if matches!(&dest.kind, TileKind::Folder(f) if f.items().len() >= 4) { return; }
        let Some((name, app)) = choose_app(owner) else { return };
        let Some(item) = tiles::FolderItem::new(&name, app) else { return };
        let Some(tile) = next.iter_mut().find(|t| t.id() == id) else { return };
        if !tiles::add_folder_item(tile, item, prefs::tr("Folder baru")) { return; }
    } else if command == GROUP {
        let title = match &dest.kind {
            TileKind::Folder(f) if f.items().len() >= tiles::MAX_FOLDER_ITEMS => {
                message(owner, prefs::tr("Batas 30 item tercapai."));
                return;
            }
            TileKind::Folder(_) => "Tambah ubin ke folder",
            TileKind::App(_) => "Buat folder dari ubin lain",
        };
        let choices: Vec<_> = snapshot
            .iter()
            .filter(|t| t.id() != id && matches!(t.kind, TileKind::App(_)))
            .collect();
        if choices.is_empty() {
            message(owner, prefs::tr("Tidak ada ubin aplikasi lain."));
            return;
        }
        let Some(source) = dialog::choose(owner, title, choices.iter().map(|t| t.name()).collect())
            .and_then(|i| choices.get(i))
        else {
            return;
        };
        if !tiles::group_tiles(&mut next, id, source.id(), prefs::tr("Folder baru")) {
            return;
        }
    } else {
        let TileKind::Folder(f) = &dest.kind else {
            return;
        };
        if f.items().is_empty() {
            message(owner, prefs::tr("Folder kosong"));
            return;
        }
        let title = if command == EXTRACT {
            if next.len() >= tiles::MAX_TILES {
                message(owner, prefs::tr("Batas 60 ubin tercapai."));
                return;
            }
            "Keluarkan item ke desktop"
        } else {
            "Hapus item dari folder"
        };
        let Some(index) =
            dialog::choose(owner, title, f.items().iter().map(|i| i.name()).collect())
        else {
            return;
        };
        let Some(TileKind::Folder(f)) = next.iter_mut().find(|t| t.id() == id).map(|t| &mut t.kind)
        else {
            return;
        };
        let Some(item) = f.remove(index) else { return };
        if command == EXTRACT {
            let placement = with_manager(|m| {
                let monitors = core_monitors(&m.monitors);
                let here = tiles::place_tile(dest, &monitors)?;
                let mon = monitors.iter().find(|m| m.device == here.monitor)?;
                let occupied: Vec<_> = snapshot
                    .iter()
                    .filter_map(|t| tiles::place_tile(t, &monitors))
                    .filter(|p| p.monitor == here.monitor)
                    .map(|p| p.bounds_dip)
                    .collect();
                let rect = tiles::initial_position(
                    Size {
                        width: 112,
                        height: 96,
                    },
                    tiles::work_area_dip(mon.work_px, mon.dpi),
                    &occupied,
                )?;
                Some((mon.device.to_string(), rect))
            })
            .flatten();
            let Some((device, rect)) = placement else {
                return;
            };
            let Some(new_id) =
                (1..=tiles::MAX_TILES as u64).find(|k| next.iter().all(|t| t.id() != *k))
            else {
                return;
            };
            let name = item.name().to_owned();
            let Some(tile) = Tile::new(new_id, &name, &device, rect, TileKind::App(item.app))
            else {
                return;
            };
            next.push(tile);
        }
    }
    let result = with_manager(|m| {
        if m.paused || crate::gamemode::is_active() || m.tiles != snapshot {
            return Ok(());
        }
        save(&next)?;
        m.tiles = next;
        m.icons
            .retain(|(path, _), _| m.tiles.iter().any(|t| uses_path(t, path)));
        m.unavailable
            .retain(|(path, _)| m.tiles.iter().any(|t| uses_path(t, path)));
        m.refresh();
        Ok::<(), io::Error>(())
    });
    if matches!(result, Some(Err(_))) {
        message(
            owner,
            prefs::tr("Berkas ubin tidak dapat dibaca atau disimpan."),
        )
    }
}

impl Manager {
    pub(super) fn open_panel(&mut self, id: u64) {
        self.cancel_interaction();
        let Some((tile, anchor)) = self.on_tile(id) else {
            return;
        };
        let TileKind::Folder(folder) = &tile.kind else {
            return;
        };
        let Some(mon) = self.monitor_for(POINT {
            x: anchor.left,
            y: anchor.top,
        }) else {
            return;
        };
        let dpi = mon.dpi.0;
        let work = work_area(mon);
        let area = tiles::work_area_dip(work, mon.dpi);
        let size = Size {
            width: tiles::px_to_dip(anchor.right - anchor.left, dpi),
            height: tiles::px_to_dip(anchor.bottom - anchor.top, dpi),
        };
        let Some(grid) = tiles::folder_panel_grid(
            size,
            folder.items().len().max(1),
            Size {
                width: area.right,
                height: area.bottom,
            },
        ) else {
            return;
        };
        let Some(bounds) = tiles::folder_panel_bounds(
            anchor,
            work,
            Size {
                width: tiles::dip_to_px(grid.panel.width, dpi),
                height: tiles::dip_to_px(grid.panel.height, dpi),
            },
        ) else {
            return;
        };
        let title = folder_title(tile.name(), folder.items().first());
        let Ok(window) = OwnedWindow::create(
            w!("ArchytTileFolder"),
            PCWSTR(title.as_ptr()),
            Some(panel_proc),
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP,
            WS_POPUP,
            bounds,
            None,
        ) else {
            return;
        };
        let hwnd = window.hwnd();
        let Ok(surface) = host::attach(
            &self.comp,
            hwnd,
            (
                (bounds.right - bounds.left) as f32,
                (bounds.bottom - bounds.top) as f32,
            ),
        ) else {
            return;
        };
        // Recheck the current members on explicit open, including previously missing files.
        let paths: HashSet<_> = folder
            .items()
            .iter()
            .map(|i| i.app.value().to_owned())
            .collect();
        self.icons.retain(|(path, _), _| !paths.contains(path));
        self.unavailable.retain(|(path, _)| !paths.contains(path));
        let cookie = self.next_cookie();
        self.panel = Some(FolderPanel {
            popup: Popup {
                tile: id,
                window,
                cookie,
                bounds,
            },
            surface,
            grid,
            dpi,
            selected: 0,
            first_row: 0,
            pressed: None,
            hits: Vec::new(),
        });
        self.refresh();
        self.paint_panel();
        if self.panel.is_none() {
            return;
        }
        // SAFETY: An explicit user action opened this same-thread panel for keyboard input.
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = SetForegroundWindow(hwnd);
        }
        input::begin_folder_dismiss(
            (bounds.left, bounds.top, bounds.right, bounds.bottom),
            hwnd.0 as isize,
            self.notice.hwnd().0 as isize,
            WM_TILE_DISMISS,
            cookie,
        );
    }

    pub(super) fn paint_panel(&mut self) {
        let Some(panel) = self.panel.as_mut() else {
            return;
        };
        let Some(TileKind::Folder(f)) = self
            .tiles
            .iter()
            .find(|t| t.id() == panel.popup.tile)
            .map(|t| &t.kind)
        else {
            return;
        };
        let mut requests = Vec::new();
        let result = (|| -> windows::core::Result<()> {
            let grid = panel.grid;
            let dpi = panel.dpi;
            let draw = TileDraw {
                comp: &self.comp,
                gfx: &self.gfx,
                relative: panel.popup.bounds,
                dpi,
                dip: Rect {
                    x: 0,
                    y: 0,
                    width: grid.panel.width,
                    height: grid.panel.height,
                },
            };
            let children = panel.surface.root.Children()?;
            children.RemoveAll()?;
            let back = draw.pixels(draw.dip);
            if !pixel_frame_active() {
                children.InsertAtTop(&draw.solid(
                    back,
                    Color {
                        A: 255,
                        R: 31,
                        G: 35,
                        B: 43,
                    },
                )?)?;
            }
            draw.material_frame(&children,back,false)?;
            panel.hits.clear();
            if f.items().is_empty() {
                if let Some(v) = draw.label(
                    prefs::tr("Folder kosong"),
                    back,
                    tiles::dip_to_px(12, dpi),
                    true,
                )? {
                    children.InsertAtTop(&v)?;
                }
            }
            for (index, cell) in grid.visible_cells(panel.first_row, f.items().len()) {
                let item = &f.items()[index];
                let px = draw.pixels(cell);
                if index == panel.selected && !pixel_frame_active() {
                    children.InsertAtTop(&draw.solid(px, prefs::accent_c(150))?)?;
                }
                draw.material_frame(&children,px,index==panel.selected)?;
                let frame = draw.pixels(Rect {
                    x: cell.x + (cell.width - grid.icon_dip) / 2,
                    y: cell.y + 2,
                    width: grid.icon_dip,
                    height: grid.icon_dip,
                });
                let needed = frame.width as u32;
                let graphic = if item.app.trust() == Trust::Trusted {
                    requests.push((
                        (
                            item.app.value().to_owned(),
                            tiles::preferred_icon_size(needed),
                        ),
                        item.app.clone(),
                    ));
                    best_icon(&mut self.icons, item.app.value(), needed, &mut self.usage)
                } else {
                    None
                };
                draw.draw_icon(&children, frame, graphic.as_ref())?;
                let label = draw.pixels(Rect {
                    x: cell.x + 1,
                    y: cell.y + grid.icon_dip + 3,
                    width: cell.width - 2,
                    height: 20,
                });
                if let Some(v) = draw.label(item.name(), label, tiles::dip_to_px(12, dpi), true)? {
                    children.InsertAtTop(&v)?;
                }
                panel.hits.push((index, px));
            }
            Ok(())
        })();
        if result.is_err() {
            self.panel = None;
            return;
        }
        for (key, app) in requests {
            self.request_icon(key, app);
        }
    }
}

fn folder_title(name: &str, item: Option<&tiles::FolderItem>) -> HSTRING {
    match item {
        Some(item) => HSTRING::from(format!("{} — {}", name, item.name())),
        None => HSTRING::from(name),
    }
}

unsafe extern "system" fn panel_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CLOSE | WM_ACTIVATE if msg == WM_CLOSE || wp.0 & 0xffff == 0 => {
            with_manager(|m| {
                if m.panel
                    .as_ref()
                    .is_some_and(|p| p.popup.window.hwnd() == hwnd)
                {
                    m.panel = None;
                }
            });
            LRESULT(0)
        }
        WM_KEYDOWN | WM_MOUSEWHEEL | WM_LBUTTONDOWN | WM_LBUTTONUP => {
            let launch = with_manager(|m| {
                let p = m.panel.as_mut().filter(|p| p.popup.window.hwnd() == hwnd)?;
                let id = p.popup.tile;
                let tile = m.tiles.iter().find(|t| t.id() == id)?;
                let TileKind::Folder(f) = &tile.kind else {
                    return None;
                };
                let was_selected = p.selected;
                let len = f.items().len();
                let stride = p.grid.columns as isize;
                let mut open = None;
                if msg == WM_KEYDOWN || msg == WM_MOUSEWHEEL {
                    let delta = if msg == WM_MOUSEWHEEL {
                        if (wp.0 >> 16) as i16 > 0 {
                            -stride
                        } else {
                            stride
                        }
                    } else {
                        match wp.0 as u16 {
                            k if k == VK_ESCAPE.0 => {
                                m.panel = None;
                                return None;
                            }
                            k if k == VK_RETURN.0 => {
                                open = Some(p.selected);
                                0
                            }
                            k if k == VK_LEFT.0 => -1,
                            k if k == VK_RIGHT.0 => 1,
                            k if k == VK_UP.0 => -stride,
                            k if k == VK_DOWN.0 => stride,
                            _ => return None,
                        }
                    };
                    (p.selected, p.first_row) =
                        p.grid.navigate(p.selected, len, delta, p.first_row);
                } else {
                    let x = lp.0 as i16 as i32;
                    let y = (lp.0 >> 16) as i16 as i32;
                    let hit = p
                        .hits
                        .iter()
                        .find(|(_, r)| {
                            x >= r.x && y >= r.y && x < r.x + r.width && y < r.y + r.height
                        })
                        .map(|(i, _)| *i);
                    if msg == WM_LBUTTONDOWN {
                        p.pressed = hit;
                        if let Some(i) = hit {
                            p.selected = i;
                        }
                    } else if p.pressed.take() == hit {
                        open = hit;
                    }
                }
                if let Some((index, item)) = open.and_then(|i| Some((i, f.items().get(i)?))) {
                    let app = item.app.clone();
                    m.panel = None;
                    return Some((id, index, app));
                }
                if p.selected != was_selected {
                    let title = folder_title(tile.name(), f.items().get(p.selected));
                    // SAFETY: The panel belongs to this thread and copies the accessible window title.
                    unsafe {
                        let _ = SetWindowTextW(hwnd, PCWSTR(title.as_ptr()));
                    }
                }
                m.paint_panel();
                None
            })
            .flatten();
            if let Some((id, index, app)) = launch {
                if let Some(owner) = crate::mainwin::handle() {
                    open_target(owner, id, Some(index), app);
                }
            }
            LRESULT(0)
        }
        // SAFETY: The default handler receives the original Win32 dispatch arguments.
        _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}
