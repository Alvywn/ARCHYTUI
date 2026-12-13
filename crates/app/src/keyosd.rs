use crate::popup::Popup;
use crate::{motion, prefs};
use nacre_platform::icons::Bitmap;
use nacre_platform::osd::{self, Event as WmiEvent};
use nacre_platform::text::{measure, render, render_face, Style, ICON_FACE};
use nacre_platform::sys;
use nacre_ui::gfx::Gfx;
use nacre_ui::glass::{GlassParams, Tier};
use std::cell::RefCell;
use windows::core::w;
use windows::UI::Color;
use windows::UI::Composition::{CompositionDrawingSurface, CompositionStretch, Compositor, ContainerVisual, SpriteVisual};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_numerics::{Vector2, Vector3};

const WM_WMI_OSD: u32 = WM_APP + 165;
const T_POLL: usize = 1;
const T_HIDE: usize = 2;
const LINGER_MS: u32 = 1450;

const GREEN: [u8; 3] = [52, 199, 89];
const AMBER: [u8; 3] = [255, 159, 10];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Indicator {
    Caps(bool),
    Num(bool),
    Scroll(bool),
    Touchpad(bool),
    Backlight(u8),
}

struct Osd {
    ctl: HWND,
    popup: Popup,
    comp: Compositor,
    gfx: Gfx,
    dpi: f32,
    locks: (bool, bool, bool),
    pad: Option<bool>,
    shown: bool,
}

thread_local! {
    static STATE: RefCell<Option<Osd>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Osd) -> R) -> Option<R> {
    STATE.with(|c| c.try_borrow_mut().ok().and_then(|mut b| b.as_mut().map(f)))
}

fn recolor(b: &Bitmap, rgb: [u8; 3]) -> Vec<u8> {
    let mut out = b.bgra.clone();
    for px in out.chunks_exact_mut(4) {
        let a = px[3] as u32;
        px[0] = (rgb[2] as u32 * a / 255) as u8;
        px[1] = (rgb[1] as u32 * a / 255) as u8;
        px[2] = (rgb[0] as u32 * a / 255) as u8;
    }
    out
}

pub fn init(comp: &Compositor) -> windows_core::Result<()> {
    unsafe {
        let hi: HINSTANCE = GetModuleHandleW(None)?.into();
        let class = w!("ArchytKeyOsdCtl");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(ctl_proc), hInstance: hi, lpszClassName: class, ..Default::default() });
        let ctl = CreateWindowExW(WINDOW_EX_STYLE(0), class, w!("archyt-keyosd"), WS_POPUP, 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(hi), None)?;
        let dpi = GetDpiForSystem().max(96) as f32 / 96.0 * prefs::ui_scale();
        let radius = 23.0 * dpi;
        let glass = prefs::apply(GlassParams::dark((228.0 * dpi, 46.0 * dpi), radius), &prefs::look(prefs::Role::Themed));
        let popup = Popup::new(comp, w!("ArchytKeyOsdPill"), Some(pill_proc), WS_EX_TRANSPARENT, glass)?;
        let tier = {
            let cond = sys::conditions();
            if !cond.transparency || cond.battery_saver || cond.remote_session { Tier::Solid } else { Tier::Full }
        };
        let _ = popup.panel.set_tier(tier);
        let gfx = Gfx::shared(comp)?;
        let locks = osd::lock_states();
        let pad = osd::touchpad_enabled();

        STATE.with(|c| {
            *c.borrow_mut() = Some(Osd {
                ctl,
                popup,
                comp: comp.clone(),
                gfx,
                dpi,
                locks,
                pad,
                shown: false,
            });
        });

        let ctl_raw = ctl.0 as isize;
        osd::watch_wmi(move |ev| {
            let code = match ev {
                WmiEvent::Touchpad(false) => 10usize,
                WmiEvent::Touchpad(true) => 11usize,
                WmiEvent::Backlight(lvl) => 20usize + (lvl.min(2) as usize),
            };
            let _ = PostMessageW(Some(HWND(ctl_raw as *mut _)), WM_WMI_OSD, WPARAM(code), LPARAM(0));
        });

        SetTimer(Some(ctl), T_POLL, 95, None);
    }
    Ok(())
}


pub fn pause_for_game() {
    with(|osd| {
        crate::gamemode::timers(osd.ctl, &[T_POLL, T_HIDE]);
        osd.hide_pill();
    });
}

pub fn resume_after_game() {
    with(|osd| {
        osd.locks = nacre_platform::osd::lock_states();
        osd.pad = nacre_platform::osd::touchpad_enabled();
        crate::gamemode::arm(osd.ctl, T_POLL, 95);
    });
}

impl Osd {
    fn rr(&self, parent: &ContainerVisual, r: (f32, f32, f32, f32), radius: f32, c: Color) -> Option<SpriteVisual> {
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

    fn put(&self, parent: &ContainerVisual, surf: &CompositionDrawingSurface, x: f32, y: f32, w: f32, h: f32, op: f32) {
        let _ = (|| -> windows_core::Result<()> {
            let b = self.comp.CreateSurfaceBrushWithSurface(surf)?;
            b.SetStretch(CompositionStretch::None)?;
            let v = self.comp.CreateSpriteVisual()?;
            v.SetBrush(&b)?;
            v.SetSize(Vector2 { X: w, Y: h })?;
            v.SetOffset(Vector3 { X: x.round(), Y: y.round(), Z: 0.0 })?;
            v.SetOpacity(op)?;
            parent.Children()?.InsertAtTop(&v)?;
            Ok(())
        })();
    }

    fn text(&self, parent: &ContainerVisual, s: &str, px: f32, weight: i32, rgb: [u8; 3], x: f32, y: f32, op: f32) -> f32 {
        if s.is_empty() {
            return 0.0;
        }
        let st = Style { px: px.round().max(9.0) as i32, weight };
        let (tw, th) = measure(s, &st);
        let Some(bmp) = render(s, &st, tw + 2, th) else { return 0.0 };
        let Ok(surf) = self.gfx.surface_from_bgra(bmp.w, bmp.h, &recolor(&bmp, rgb)) else { return 0.0 };
        self.put(parent, &surf, x, y, bmp.w as f32, bmp.h as f32, op);
        bmp.w as f32
    }

    fn glyph(&self, parent: &ContainerVisual, g: &str, px: f32, rgb: [u8; 3], cx: f32, cy: f32, op: f32) {
        let ipx = px.round().max(9.0) as i32;
        let box_px = (px * 1.6).round() as i32;
        let Some(bmp) = render_face(g, &Style { px: ipx, weight: 400 }, ICON_FACE, box_px, box_px) else { return };
        let Ok(surf) = self.gfx.surface_from_bgra(bmp.w, bmp.h, &recolor(&bmp, rgb)) else { return };
        self.put(parent, &surf, cx - bmp.w as f32 / 2.0, cy - bmp.h as f32 / 2.0, bmp.w as f32, bmp.h as f32, op);
    }

    fn poll(&mut self) {
        let cur = osd::lock_states();
        let prev = self.locks;
        self.locks = cur;
        if prefs::get().key_osd {
            if cur.0 != prev.0 {
                self.present(Indicator::Caps(cur.0));
                return;
            }
            if cur.1 != prev.1 {
                self.present(Indicator::Num(cur.1));
                return;
            }
            if cur.2 != prev.2 {
                self.present(Indicator::Scroll(cur.2));
                return;
            }
        }
        if let Some(p) = osd::touchpad_enabled() {
            if self.pad != Some(p) {
                let had_prev = self.pad.is_some();
                self.pad = Some(p);
                if had_prev && prefs::get().key_osd {
                    self.present(Indicator::Touchpad(p));
                }
            }
        }
    }

    fn present(&mut self, ind: Indicator) {
        osd::suppress_oem_osd();
        let d = unsafe { GetDpiForSystem() }.max(96) as f32 / 96.0 * prefs::ui_scale();
        self.dpi = d;
        let h = (48.0 * d).round();
        let radius = h / 2.0;
        let look = prefs::look(prefs::Role::Themed);
        let fg = look.fg;

        let (glyph, title, state_lbl, active_rgb): (&str, &str, &str, Option<[u8; 3]>) = match ind {
            Indicator::Caps(on) => ("\u{E752}", "Caps Lock", prefs::tr(if on { "Aktif" } else { "Mati" }), on.then_some(GREEN)),
            Indicator::Num(on) => ("\u{E8EF}", "Num Lock", prefs::tr(if on { "Aktif" } else { "Mati" }), on.then_some(GREEN)),
            Indicator::Scroll(on) => ("\u{E8CB}", "Scroll Lock", prefs::tr(if on { "Aktif" } else { "Mati" }), on.then_some(GREEN)),
            Indicator::Touchpad(on) => ("\u{EFA5}", "Touchpad", prefs::tr(if on { "Aktif" } else { "Mati" }), on.then_some(GREEN)),
            Indicator::Backlight(lvl) => (
                "\u{E765}",
                prefs::tr("Lampu Keyboard"),
                prefs::tr(match lvl {
                    0 => "Mati",
                    1 => "Rendah",
                    _ => "Penuh",
                }),
                (lvl > 0).then_some(AMBER),
            ),
        };

        let title_w = measure(title, &Style { px: (12.5 * d).round() as i32, weight: 600 }).0 as f32;
        let sub_w = measure(state_lbl, &Style { px: (11.0 * d).round() as i32, weight: 500 }).0 as f32;
        let text_col_w = title_w.max(sub_w);
        let w = (52.0 * d + text_col_w + 44.0 * d).max(196.0 * d).round();

        let _ = self.popup.panel.set_params(prefs::apply(GlassParams::dark((w, h), radius), &look));
        let _ = self.popup.panel.set_radius(radius);

        let (sw, sh) = sys::screen_size();
        let (wi, hi) = (w as i32, h as i32);
        let px = (sw - wi) / 2;
        let py = (sh - hi - (108.0 * d) as i32).max(40);
        let _ = self.popup.set_rect(px, py, wi, hi);

        let content = self.popup.content.clone();
        if let Ok(k) = content.Children() {
            let _ = k.RemoveAll();
        }

        // Badge circle on left
        let bsz = 32.0 * d;
        let bx = 8.0 * d;
        let by = (h - bsz) / 2.0;
        let (badge_c, ic_rgb) = match active_rgb {
            Some(c) => (Color { A: 230, R: c[0], G: c[1], B: c[2] }, [255, 255, 255]),
            None => (Color { A: 34, R: fg[0], G: fg[1], B: fg[2] }, fg),
        };
        let _ = self.rr(&content, (bx, by, bsz, bsz), bsz / 2.0, badge_c);
        self.glyph(&content, glyph, 14.5 * d, ic_rgb, bx + bsz / 2.0, by + bsz / 2.0, 0.95);

        // Title & State
        let tx = bx + bsz + 11.0 * d;
        self.text(&content, title, 12.5 * d, 600, fg, tx, 7.5 * d, 0.96);
        self.text(&content, state_lbl, 11.0 * d, 500, fg, tx, 24.5 * d, if active_rgb.is_some() { 0.82 } else { 0.55 });

        // Right indicator dots
        match ind {
            Indicator::Backlight(lvl) => {
                for step in 0..2u8 {
                    let on = lvl > step;
                    let dc = if on {
                        Color { A: 240, R: AMBER[0], G: AMBER[1], B: AMBER[2] }
                    } else {
                        Color { A: 42, R: fg[0], G: fg[1], B: fg[2] }
                    };
                    let dx = w - 28.0 * d + step as f32 * 10.0 * d;
                    let _ = self.rr(&content, (dx, (h - 7.0 * d) / 2.0, 7.0 * d, 7.0 * d), 3.5 * d, dc);
                }
            }
            _ => {
                let dc = match active_rgb {
                    Some(c) => Color { A: 240, R: c[0], G: c[1], B: c[2] },
                    None => Color { A: 45, R: fg[0], G: fg[1], B: fg[2] },
                };
                let _ = self.rr(&content, (w - 22.0 * d, (h - 8.0 * d) / 2.0, 8.0 * d, 8.0 * d), 4.0 * d, dc);
            }
        }

        unsafe {
            let _ = SetWindowPos(self.popup.hwnd, Some(HWND_TOPMOST), px, py, wi, hi, SWP_NOACTIVATE);
            SetTimer(Some(self.ctl), T_HIDE, LINGER_MS, None);
        }
        if !self.shown {
            self.shown = true;
            self.popup.show();
            let _ = motion::pop_in(&self.comp, self.popup.root(), Vector3 { X: w / 2.0, Y: h, Z: 0.0 }, 0.86, 1.03, 0, 190);
        }
    }

    fn hide_pill(&mut self) {
        self.shown = false;
        self.popup.hide();
    }
}

unsafe extern "system" fn pill_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_NCHITTEST => LRESULT(-1),
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe extern "system" fn ctl_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER if wp.0 == T_POLL => {
            with(|o| o.poll());
            LRESULT(0)
        }
        WM_TIMER if wp.0 == T_HIDE => {
            let _ = KillTimer(Some(hwnd), T_HIDE);
            with(|o| o.hide_pill());
            LRESULT(0)
        }
        WM_WMI_OSD => {
            if prefs::get().key_osd {
                let code = wp.0;
                with(|o| match code {
                    10 => {
                        o.pad = Some(false);
                        o.present(Indicator::Touchpad(false));
                    }
                    11 => {
                        o.pad = Some(true);
                        o.present(Indicator::Touchpad(true));
                    }
                    20..=22 => o.present(Indicator::Backlight((code - 20) as u8)),
                    _ => {}
                });
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
