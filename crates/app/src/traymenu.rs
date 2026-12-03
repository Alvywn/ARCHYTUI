use crate::popup::Popup;
use crate::{motion, prefs};
use nacre_platform::icons;
use nacre_platform::text::{measure, render, render_face, Style, ICON_FACE};
use nacre_platform::tray::{self, TrayApp};
use nacre_platform::{input, launch, sys};
use nacre_ui::gfx::Gfx;
use nacre_ui::glass::{GlassParams, Tier};
use std::cell::RefCell;
use std::collections::HashMap;
use windows::core::w;
use windows::UI::Color;
use windows::UI::Composition::{CompositionDrawingSurface, CompositionStretch, Compositor, ContainerVisual, SpriteVisual};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_numerics::{Vector2, Vector3};

const WM_DISMISS: u32 = WM_APP + 150;
const WM_MOUSELEAVE_TRAY: u32 = 0x02A3;
const T_REFRESH_AFTER_QUIT: usize = 1;
const MAX_VISIBLE: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
    Below(i32, i32),
    Above(i32, i32),
}

type Rect = (f32, f32, f32, f32);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Hit {
    Open(usize),
    Quit(usize),
    TaskMgr,
    Refresh,
}

struct State {
    popup: Popup,
    comp: Compositor,
    gfx: Gfx,
    dpi: f32,
    anchor: Anchor,
    apps: Vec<TrayApp>,
    scroll: usize,
    hover: Option<Hit>,
    hits: Vec<(Rect, Hit)>,
    icons: HashMap<String, Option<CompositionDrawingSurface>>,
    tracking: bool,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    STATE.with(|c| c.try_borrow_mut().ok().and_then(|mut b| b.as_mut().map(f)))
}

pub fn is_open() -> bool {
    STATE.with(|c| c.try_borrow().ok().and_then(|b| b.as_ref().map(|s| s.popup.is_visible())).unwrap_or(false))
}

pub fn hide() {
    if !is_open() {
        return;
    }
    with(|s| {
        // SAFETY: `s.popup.hwnd` is our live tray menu popup window.
        unsafe {
            let _ = KillTimer(Some(s.popup.hwnd), T_REFRESH_AFTER_QUIT);
        }
        input::end_dismiss(s.popup.hwnd.0 as isize);
        s.popup.hide();
    });
    crate::menubar::refresh_capsule();
}

pub fn toggle(comp: &Compositor, anchor: Anchor, dpi: f32) {
    if is_open() {
        hide();
        return;
    }
    show(comp, anchor, dpi);
}

pub fn show(comp: &Compositor, anchor: Anchor, dpi: f32) {
    crate::startmenu::hide();
    crate::controlcenter::close();
    crate::spotlight::close();
    crate::netmenu::close();
    let created = STATE.with(|c| c.borrow().is_some());
    if !created {
        let radius = 20.0 * dpi;
        let glass = prefs::apply(GlassParams::dark((300.0 * dpi, 200.0 * dpi), radius), &prefs::look(prefs::Role::Themed));
        let Ok(popup) = Popup::new(comp, w!("ArchytTrayMenu"), Some(proc), WINDOW_EX_STYLE(0), glass) else { return };
        let tier = {
            let cond = sys::conditions();
            if !cond.transparency || cond.battery_saver || cond.remote_session { Tier::Solid } else { Tier::Full }
        };
        let _ = popup.panel.set_tier(tier);
        let Ok(gfx) = Gfx::shared(comp) else { return };
        STATE.with(|c| {
            *c.borrow_mut() = Some(State {
                popup,
                comp: comp.clone(),
                gfx,
                dpi,
                anchor,
                apps: Vec::new(),
                scroll: 0,
                hover: None,
                hits: Vec::new(),
                icons: HashMap::new(),
                tracking: false,
            });
        });
    }
    with(|s| {
        s.dpi = dpi;
        s.anchor = anchor;
        s.scroll = 0;
        s.hover = None;
        s.apps = tray::running();
        s.place_and_draw(true);
    });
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

    fn text(&self, parent: &ContainerVisual, s: &str, px: f32, weight: i32, rgb: [u8; 3], x: f32, y: f32, right_align: bool, op: f32, max_w: Option<f32>) {
        if s.is_empty() {
            return;
        }
        let st = Style { px: px.round().max(9.0) as i32, weight };
        let shown = match max_w {
            Some(mw) => fit_text(s, &st, mw),
            None => s.to_string(),
        };
        let (tw, th) = measure(&shown, &st);
        let Some(bmp) = render(&shown, &st, tw + 2, th) else { return };
        let Ok(surf) = self.gfx.surface_from_bgra(bmp.w, bmp.h, &recolor(&bmp, rgb)) else { return };
        let dx = if right_align { x - bmp.w as f32 } else { x };
        self.put(parent, &surf, dx, y, bmp.w as f32, bmp.h as f32, op, CompositionStretch::None);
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
        let surf = icons::load(path, px)
            .map(|b| icons::fit(b, px as u32))
            .and_then(|b| self.gfx.surface_from_bgra(b.w, b.h, &b.bgra).ok());
        if self.icons.len() > 200 {
            self.icons.clear();
        }
        self.icons.insert(key, surf.clone());
        surf
    }

    fn place_and_draw(&mut self, animate: bool) {
        let d = self.dpi;
        let radius = 20.0 * d;
        let look = prefs::look(prefs::Role::Themed);
        let _ = self.popup.panel.set_params(prefs::apply(GlassParams::dark((10.0, 10.0), radius), &look));
        let _ = self.popup.panel.set_radius(radius);

        let w = (312.0 * d).round();
        let header_h = 42.0 * d;
        let row_h = 40.0 * d;
        let footer_h = 40.0 * d;
        let rows_vis = self.apps.len().clamp(1, MAX_VISIBLE);
        let max_scroll = self.apps.len().saturating_sub(MAX_VISIBLE);
        self.scroll = self.scroll.min(max_scroll);

        let h = (header_h + rows_vis as f32 * row_h + footer_h + 12.0 * d).round();
        let (sw, sh) = sys::screen_size();
        let (wi, hi) = (w as i32, h as i32);
        let (px, py, from_top) = match self.anchor {
            Anchor::Below(cx, top) => (
                (cx - wi / 2).clamp(8, (sw - wi - 8).max(8)),
                (top + (6.0 * d) as i32).clamp(4, (sh - hi - 8).max(4)),
                true,
            ),
            Anchor::Above(cx, bottom) => (
                (cx - wi / 2).clamp(8, (sw - wi - 8).max(8)),
                (bottom - hi - (10.0 * d) as i32).clamp(8, (sh - hi - 8).max(8)),
                false,
            ),
        };
        let _ = self.popup.set_rect(px, py, wi, hi);
        self.draw_contents(w, h);
        if animate {
            self.popup.show();
            crate::topmost::request_raise();
            let pop_x = match self.anchor {
                Anchor::Below(cx, _) | Anchor::Above(cx, _) => (cx - px).clamp(16, (wi - 16).max(16)) as f32,
            };
            let pop_y = if from_top { 0.0 } else { h };
            let _ = motion::pop_in(&self.comp, self.popup.root(), Vector3 { X: pop_x, Y: pop_y, Z: 0.0 }, 0.85, 1.02, 0, 220);
        }
        input::begin_dismiss((px, py, px + wi, py + hi), self.popup.hwnd.0 as isize, self.popup.hwnd.0 as isize, WM_DISMISS);
    }

    fn draw_contents(&mut self, w: f32, h: f32) {
        let d = self.dpi;
        let content = self.popup.content.clone();
        if let Ok(k) = content.Children() {
            let _ = k.RemoveAll();
        }
        self.hits.clear();
        let look = prefs::look(prefs::Role::Themed);
        let fg = look.fg;
        let sep_c = Color { A: if look.dark { 28 } else { 22 }, R: fg[0], G: fg[1], B: fg[2] };

        // Header
        self.text(&content, prefs::tr("Ikon Tersembunyi"), 13.5 * d, 700, fg, 16.0 * d, 13.0 * d, false, 1.0, None);
        let count_lbl = format!("{}", self.apps.len());
        let badge_w = 24.0 * d;
        let _ = self.rr(&content, (w - 16.0 * d - badge_w, 12.0 * d, badge_w, 19.0 * d), 9.5 * d, Color { A: 36, R: fg[0], G: fg[1], B: fg[2] });
        self.text(&content, &count_lbl, 11.5 * d, 600, fg, w - 16.0 * d - badge_w / 2.0 + 3.5 * d, 13.5 * d, true, 0.85, None);
        let _ = self.rr(&content, (14.0 * d, 40.0 * d, w - 28.0 * d, 1.0), 0.0, sep_c);

        let mut y = 45.0 * d;
        let row_h = 40.0 * d;
        if self.apps.is_empty() {
            self.text(&content, prefs::tr("Tidak ada aplikasi latar belakang"), 12.5 * d, 500, fg, 16.0 * d, y + 11.0 * d, false, 0.6, Some(w - 32.0 * d));
        } else {
            let end = (self.scroll + MAX_VISIBLE).min(self.apps.len());
            let slice: Vec<(usize, TrayApp)> = (self.scroll..end).map(|i| (i, self.apps[i].clone())).collect();
            let ic_px = (22.0 * d).round() as i32;
            for (idx, app) in slice {
                let row_r: Rect = (8.0 * d, y, w - 16.0 * d, row_h - 2.0 * d);
                let quit_r: Rect = (w - 38.0 * d, y + 6.0 * d, 26.0 * d, 26.0 * d);
                let open_r: Rect = (row_r.0, row_r.1, quit_r.0 - row_r.0 - 2.0 * d, row_r.3);

                let row_hovered = matches!(self.hover, Some(Hit::Open(i)) | Some(Hit::Quit(i)) if i == idx);
                let quit_hovered = self.hover == Some(Hit::Quit(idx));
                if row_hovered {
                    let hc = if quit_hovered {
                        Color { A: 42, R: fg[0], G: fg[1], B: fg[2] }
                    } else {
                        prefs::accent_c(210)
                    };
                    let _ = self.rr(&content, row_r, 10.0 * d, hc);
                }
                let text_fg = if row_hovered && !quit_hovered { [255, 255, 255] } else { fg };
                if let Some(surf) = self.icon_surf(&app.exe, ic_px) {
                    self.put(&content, &surf, 16.0 * d, y + (row_h - 2.0 * d - ic_px as f32) / 2.0, ic_px as f32, ic_px as f32, 1.0, CompositionStretch::Uniform);
                } else {
                    self.glyph(&content, "\u{E737}", 15.0 * d, text_fg, 27.0 * d, y + (row_h - 2.0 * d) / 2.0, 0.8);
                }
                let sub = (!app.tooltip.is_empty() && !app.tooltip.eq_ignore_ascii_case(&app.name)).then_some(app.tooltip.as_str());
                let max_tw = quit_r.0 - 50.0 * d;
                if let Some(tip) = sub {
                    self.text(&content, &app.name, 12.5 * d, 600, text_fg, 46.0 * d, y + 4.0 * d, false, 1.0, Some(max_tw));
                    self.text(&content, tip, 10.5 * d, 400, text_fg, 46.0 * d, y + 20.5 * d, false, 0.65, Some(max_tw));
                } else {
                    self.text(&content, &app.name, 13.0 * d, 500, text_fg, 46.0 * d, y + 10.0 * d, false, 1.0, Some(max_tw));
                }

                if quit_hovered {
                    let _ = self.rr(&content, quit_r, 8.0 * d, Color { A: 220, R: 255, G: 59, B: 48 });
                    self.glyph(&content, "\u{E711}", 10.5 * d, [255, 255, 255], quit_r.0 + quit_r.2 / 2.0, quit_r.1 + quit_r.3 / 2.0, 1.0);
                } else if row_hovered {
                    self.glyph(&content, "\u{E711}", 10.5 * d, text_fg, quit_r.0 + quit_r.2 / 2.0, quit_r.1 + quit_r.3 / 2.0, 0.75);
                }

                self.hits.push((quit_r, Hit::Quit(idx)));
                self.hits.push((open_r, Hit::Open(idx)));
                y += row_h;
            }
        }

        // Footer
        let fy = h - 38.0 * d;
        let _ = self.rr(&content, (14.0 * d, fy - 4.0 * d, w - 28.0 * d, 1.0), 0.0, sep_c);

        let tm_r: Rect = (10.0 * d, fy, w - 54.0 * d, 30.0 * d);
        if self.hover == Some(Hit::TaskMgr) {
            let _ = self.rr(&content, tm_r, 9.0 * d, Color { A: 32, R: fg[0], G: fg[1], B: fg[2] });
        }
        self.glyph(&content, "\u{E9D9}", 12.5 * d, fg, 24.0 * d, fy + 15.0 * d, 0.8);
        self.text(&content, "Task Manager", 12.0 * d, 500, fg, 38.0 * d, fy + 7.0 * d, false, 0.85, None);
        self.hits.push((tm_r, Hit::TaskMgr));

        let rf_r: Rect = (w - 40.0 * d, fy, 30.0 * d, 30.0 * d);
        if self.hover == Some(Hit::Refresh) {
            let _ = self.rr(&content, rf_r, 9.0 * d, Color { A: 32, R: fg[0], G: fg[1], B: fg[2] });
        }
        self.glyph(&content, "\u{E72C}", 12.5 * d, fg, rf_r.0 + 15.0 * d, rf_r.1 + 15.0 * d, 0.8);
        self.hits.push((rf_r, Hit::Refresh));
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
    match msg {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_DISMISS => {
            hide();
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
        WM_MOUSELEAVE_TRAY => {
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
                if s.apps.len() > MAX_VISIBLE {
                    let max_s = s.apps.len() - MAX_VISIBLE;
                    let next = if delta < 0 { (s.scroll + 2).min(max_s) } else { s.scroll.saturating_sub(2) };
                    if next != s.scroll {
                        s.scroll = next;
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
            match act {
                Some(Hit::Open(idx)) => {
                    let app = with(|s| s.apps.get(idx).cloned()).flatten();
                    hide();
                    if let Some(a) = app {
                        crate::tray_open::open_or_focus(&a);
                    }
                }
                Some(Hit::Quit(idx)) => {
                    if let Some(a) = with(|s| s.apps.get(idx).cloned()).flatten() {
                        tray::quit(&a);
                        let _ = SetTimer(Some(hwnd), T_REFRESH_AFTER_QUIT, 220, None);
                    }
                }
                Some(Hit::TaskMgr) => {
                    hide();
                    launch::run("taskmgr.exe", "");
                }
                Some(Hit::Refresh) => {
                    with(|s| {
                        s.apps = tray::running();
                        s.place_and_draw(false);
                    });
                }
                None => {}
            }
            LRESULT(0)
        }
        WM_TIMER if wp.0 == T_REFRESH_AFTER_QUIT => {
            let _ = KillTimer(Some(hwnd), T_REFRESH_AFTER_QUIT);
            with(|s| {
                if !s.popup.is_visible() {
                    return;
                }
                s.apps = tray::running();
                s.place_and_draw(false);
            });
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
