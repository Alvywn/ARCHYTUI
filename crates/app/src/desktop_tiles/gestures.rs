use super::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, VK_DOWN, VK_LEFT, VK_RIGHT, VK_SHIFT, VK_UP,
};
use windows::Win32::UI::Shell::HDROP;

impl Manager {
    pub(super) fn show_drop_zone(&mut self) {
        if self.paused || crate::gamemode::is_active() {
            return;
        }
        if let Some(zone) = &self.drop_zone {
            zone.show(true);
            return;
        }
        let pt = cursor().unwrap_or_default();
        let Some(mon) = self.monitor_for(pt) else {
            return;
        };
        let bounds = anchored(
            work_area(mon),
            pt.x,
            pt.y,
            tiles::dip_to_px(330, mon.dpi.0),
            tiles::dip_to_px(96, mon.dpi.1),
        );
        let title = HSTRING::from(prefs::tr("Letakkan berkas .exe atau .lnk di sini"));
        // A temporary drop surface also works when the profile has no tile hosts.
        if let Ok(window) = OwnedWindow::create(
            w!("ArchytTileDrop"),
            PCWSTR(title.as_ptr()),
            Some(zone_proc),
            WS_EX_ACCEPTFILES | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            WS_POPUP | WS_CAPTION | WS_SYSMENU,
            bounds,
            None,
        ) {
            window.show(true);
            self.drop_zone = Some(window);
        }
    }
}

pub(super) fn accept_files(hwnd: HWND, wp: WPARAM) {
    let room = with_manager(|m| {
        let owned = m.hosts.iter().any(|h| h.window.hwnd() == hwnd)
            || m.drop_zone.as_ref().is_some_and(|z| z.hwnd() == hwnd);
        if !owned || m.paused || crate::gamemode::is_active() {
            None
        } else {
            Some(tiles::MAX_TILES.saturating_sub(m.tiles.len()))
        }
    })
    .flatten();
    // SAFETY: Both callers dispatch WM_DROPFILES and transfer its HDROP exactly once.
    let (point, apps) = unsafe {
        nacre_platform::desktop_tiles::dropped_apps(hwnd, HDROP(wp.0 as *mut _), room.unwrap_or(0))
    };
    let Some(room) = room else { return };
    let error = if room == 0 {
        Some("Batas 60 ubin tercapai.")
    } else if apps.is_empty() {
        Some("Target ubin tidak valid atau tidak tersedia.")
    } else {
        let entries = apps
            .into_iter()
            .map(|app| {
                let name = std::path::Path::new(app.value())
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("App")
                    .to_owned();
                (name, app)
            })
            .collect();
        let saved = with_manager(|m| {
            if m.add_apps(entries, point) {
                m.drop_zone = None;
                true
            } else {
                false
            }
        })
        .unwrap_or(false);
        (!saved).then_some("Berkas ubin tidak dapat dibaca atau disimpan.")
    };
    if let Some(error) = error {
        message(hwnd, prefs::tr(error));
    }
}

unsafe extern "system" fn zone_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_DROPFILES => {
            accept_files(hwnd, wp);
            LRESULT(0)
        }
        WM_CLOSE => {
            with_manager(|m| m.drop_zone = None);
            LRESULT(0)
        }
        // SAFETY: Forward the original arguments of the drop window's dispatcher.
        _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}

pub(super) fn edit_key(wp: WPARAM) {
    let direction = match wp.0 as u16 {
        k if k == VK_LEFT.0 => Point { x: -1, y: 0 },
        k if k == VK_RIGHT.0 => Point { x: 1, y: 0 },
        k if k == VK_UP.0 => Point { x: 0, y: -1 },
        k if k == VK_DOWN.0 => Point { x: 0, y: 1 },
        _ => return,
    };
    // SAFETY: Query the modifier state for this window's keyboard message.
    let resize = unsafe { GetKeyState(i32::from(VK_SHIFT.0)) } < 0;
    with_manager(|m| {
        if m.drag.is_some() || m.paused {
            return;
        }
        let Some(edit) = &m.editor else { return };
        let id = edit.tile;
        let Some((tile, rect)) = m.on_tile(id) else {
            return;
        };
        let Some(mon) = m.monitor_for(POINT {
            x: rect.left,
            y: rect.top,
        }) else {
            return;
        };
        let Some(bounds) = tiles::keyboard_edit(
            tile.bounds,
            direction,
            resize,
            tiles::work_area_dip(work_area(mon), mon.dpi),
        ) else {
            return;
        };
        if bounds == tile.bounds {
            return;
        }
        let mut next = m.tiles.clone();
        let Some(tile) = next.iter_mut().find(|t| t.id() == id) else {
            return;
        };
        tile.bounds = bounds;
        if save(&next).is_err() {
            nacre_platform::log::line("tiles", "keyboard edit could not be saved");
            return;
        }
        m.tiles = next;
        m.refresh();
        if let (Some(edit), Some((_, rect))) = (&m.editor, m.on_tile(id)) {
            m.register_popup(edit, Some(rect));
        }
    });
}
