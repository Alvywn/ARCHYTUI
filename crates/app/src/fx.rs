use crate::prefs;
use nacre_platform::wins::park::{self, Parked};
use nacre_platform::wins::{enumerate, focus, snapshot, tracker};
use nacre_platform::{log, sys};
use nacre_ui::gfx::Gfx;
use nacre_ui::host::{attach, Host, Surface};
use std::cell::RefCell;
use std::collections::HashSet;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::Mutex;
use windows::core::w;
use windows::Foundation::TimeSpan;
use windows::UI::Composition::{
    AnimationDelayBehavior, CompositionDrawingSurface, CompositionEasingFunction, CompositionObject, CompositionStretch, Compositor, ContainerVisual, SpriteVisual,
};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_core::{Interface, HSTRING};
use windows_numerics::{Matrix3x2, Vector2, Vector3};

const WM_FX: u32 = WM_APP + 60;
const T_CAPTURE: usize = 1;
const T_REFRESH: usize = 2;
const T_HIDE: usize = 3;
const T_RESTORE: usize = 4;

static FX_HWND: AtomicIsize = AtomicIsize::new(0);
static FLAGGED: Mutex<Vec<isize>> = Mutex::new(Vec::new());
static OPEN_PARKED: Mutex<Option<Parked>> = Mutex::new(None);
const T_OPEN_POLL: usize = 7;
const T_OPEN_END: usize = 8;
const T_OPEN_SAFE: usize = 9;
const OPEN_WAIT_MS: u128 = 320;
const OPEN_SAFE_MS: u32 = 1500;

struct Opening {
    hwnd: isize,
    target: (i32, i32, i32, i32),
    since: std::time::Instant,
    playing: bool,
}

fn open_file() -> std::path::PathBuf {
    crate::paths::config_dir().join("opening.txt")
}

fn parked_origin(p: &Parked) -> (i32, i32) {
    let pw = (p.rect.2 - p.rect.0).max(200);
    let ph = (p.rect.3 - p.rect.1).max(120);
    (park::SLIVER - pw, park::SLIVER - ph)
}

fn should_animate_open(
    is_eligible: bool,
    cloaked: bool,
    parked: bool,
    is_root_unowned: bool,
    zoomed: bool,
    iconic: bool,
    frame: Option<(i32, i32, i32, i32)>,
    screen: (i32, i32),
) -> bool {
    if !is_eligible || cloaked || parked || !is_root_unowned || zoomed || iconic {
        return false;
    }
    match frame {
        Some((x, y, w, h)) => {
            w >= 120
                && h >= 80
                && !(w >= screen.0 && h >= screen.1)
                && x > -2000
                && y > -2000
                && x + w > 0
                && y + h > 0
        }
        None => false,
    }
}

/// Returns true if a window parked by `begin_open` is still trapped off-screen
/// (either at the exact parked sliver or resized/nudged by the app while still at
/// negative parked coordinates) and therefore must be force-restored to `p.rect`.
fn needs_force_unpark(cur_rect: (i32, i32, i32, i32), parked_pos: (i32, i32)) -> bool {
    let (l, t, r, b) = cur_rect;
    let exact_sliver = r > 0 && r <= park::SLIVER + 2 && b > 0 && b <= park::SLIVER + 2 && l < -100 && t < -50;
    if exact_sliver {
        return true;
    }
    // App resized itself while parked: `left`/`top` stayed near the negative parked origin
    // even though `right`/`bottom` shifted out of the 0..=6 sliver window.
    l < -50 && t < -50 && (l - parked_pos.0).abs() <= 120 && (t - parked_pos.1).abs() <= 120
}

fn window_rect(hwnd: isize) -> Option<(i32, i32, i32, i32)> {
    // SAFETY: `GetWindowRect` safely validates `hwnd` and writes into a stack `RECT`.
    unsafe {
        let mut r = windows::Win32::Foundation::RECT::default();
        GetWindowRect(HWND(hwnd as *mut _), &mut r).ok()?;
        Some((r.left, r.top, r.right, r.bottom))
    }
}

fn hold_parked(p: Option<Parked>) {
    let mut g = OPEN_PARKED.lock().unwrap_or_else(|e| e.into_inner());
    *g = p;
    match p {
        Some(p) => park::save(&open_file(), &[p]),
        None => {
            let _ = std::fs::remove_file(open_file());
        }
    }
}

fn release_parked(reason: &str) {
    let p = OPEN_PARKED.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some(p) = p {
        let exact = park::is_parked(p.hwnd);
        let forced = !exact
            && focus::is_alive(p.hwnd)
            && !focus::is_minimized(p.hwnd)
            && window_rect(p.hwnd).is_some_and(|r| needs_force_unpark(r, parked_origin(&p)));
        if exact || forced {
            if forced {
                log::line(
                    "fx",
                    &format!("pemulihan paksa jendela terparkir ({reason}) hwnd={} rect={:?}", p.hwnd, p.rect),
                );
            }
            park::unpark(&p);
        } else if focus::is_alive(p.hwnd) {
            log::line("fx", &format!("batal unpark ({reason}) hwnd={}: jendela sudah berpindah sendiri", p.hwnd));
        }
    }
    let _ = std::fs::remove_file(open_file());
}

#[derive(Clone)]
struct Snap {
    hwnd: isize,
    rect: (i32, i32, i32, i32),
    surface: CompositionDrawingSurface,
}

struct Fx {
    hwnd: HWND,
    comp: Compositor,
    gfx: Gfx,
    surface: Surface,
    screen: (i32, i32),
    snap: Option<Snap>,
    parked: Vec<Snap>,
    current: isize,
    sprite: Option<SpriteVisual>,
    genie: Option<ContainerVisual>,
    pending_restore: Option<(isize, isize)>,
    seen: HashSet<isize>,
    opened: HashSet<isize>,
    opening: Option<Opening>,
    shadow: Option<ShadowWin>,
    shadow_target: isize,
    shadow_key: (i32, i32, i32),
    shadow_rect: (i32, i32, i32, i32),
}

struct ShadowWin {
    hwnd: HWND,
    surface: Surface,
    sprite: SpriteVisual,
}

const T_SHADOW: usize = 5;
const T_SHADOW_WATCH: usize = 6;
const SHADOW_MARGIN: i32 = 44;

thread_local! {
    static FX: RefCell<Option<Fx>> = const { RefCell::new(None) };
}

fn with_fx<R>(f: impl FnOnce(&mut Fx) -> R) -> Option<R> {
    FX.with(|c| c.try_borrow_mut().ok().and_then(|mut b| b.as_mut().map(f)))
}

fn enabled() -> bool {
    prefs::get().anim
}

fn genie_on() -> bool {
    prefs::get().min_effect == 0
}

fn min_anim_on() -> bool {
    prefs::get().min_effect != 2
}

const START_DELAY: u32 = 40;

fn noop() {}

fn hook(event: u32, hwnd: isize) {
    let h = FX_HWND.load(Ordering::Relaxed);
    if h != 0 {
        unsafe {
            let _ = PostMessageW(Some(HWND(h as *mut _)), WM_FX, WPARAM(event as usize), LPARAM(hwnd));
        }
    }
}

pub fn init(host: &Host) -> windows_core::Result<()> {
    let n = park::restore_file(&open_file());
    if n > 0 {
        log::line("fx", &format!("{n} jendela yang sedang dibuka sesi lalu dikembalikan"));
    }
    unsafe {
        let hi: HINSTANCE = GetModuleHandleW(None)?.into();
        let class = w!("ArchytFx");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi, lpszClassName: class, ..Default::default() });
        let screen = sys::screen_size();
        let hwnd = CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED,
            class,
            w!("archyt-fx"),
            WS_POPUP,
            0, 0, screen.0, screen.1,
            None, None, Some(hi), None,
        )?;
            let _ = SetLayeredWindowAttributes(hwnd, windows::Win32::Foundation::COLORREF(0), 255, LWA_ALPHA);
        let surface = attach(&host.compositor, hwnd, (screen.0 as f32, screen.1 as f32))?;
        let gfx = Gfx::shared(&host.compositor)?;
        FX_HWND.store(hwnd.0 as isize, Ordering::Relaxed);
        FX.with(|c| {
            *c.borrow_mut() = Some(Fx {
                hwnd,
                comp: host.compositor.clone(),
                gfx,
                surface,
                screen,
                snap: None,
                parked: Vec::new(),
                current: 0,
                sprite: None,
                genie: None,
                pending_restore: None,
                seen: HashSet::new(),
                opened: HashSet::new(),
                opening: None,
                shadow: None,
                shadow_target: 0,
                shadow_key: (0, 0, 0),
                shadow_rect: (0, 0, 0, 0),
            })
        });
        prefs::listen(hwnd);
        tracker::install(noop);
        tracker::install_fx(hook);
        if enabled() {
            SetTimer(Some(hwnd), T_REFRESH, 10_000, None);
            let fg = focus::foreground();
            if eligible(fg) {
                flag(fg);
                with_fx(|fx| fx.current = fg);
                SetTimer(Some(hwnd), T_CAPTURE, 600, None);
            }
        }
        {
            let fg = focus::foreground();
            if eligible(fg) {
                with_fx(|fx| fx.update_shadow(fg, true));
            }
        }
        log::line("fx", "siap");
    }
    Ok(())
}


pub fn game_busy() -> bool {
    OPEN_PARKED.lock().unwrap_or_else(|e| e.into_inner()).is_some()
        || with_fx(|fx| fx.opening.is_some() || fx.pending_restore.is_some()).unwrap_or(false)
}

pub fn pause_for_game() {
    with_fx(|fx| {
        crate::gamemode::timers(fx.hwnd, &[T_CAPTURE, T_REFRESH, T_HIDE, T_RESTORE, T_SHADOW, T_SHADOW_WATCH, T_OPEN_POLL, T_OPEN_END, T_OPEN_SAFE]);
        fx.snap = None;
        fx.hide_overlay();
        fx.hide_shadow();
    });
}

pub fn resume_after_game() {
    with_fx(|fx| fx.apply_prefs());
}

pub fn restore_all() {
    release_parked("restore_all");
    let list: Vec<isize> = std::mem::take(&mut *FLAGGED.lock().unwrap_or_else(|e| e.into_inner()));
    for h in list {
        snapshot::set_transitions_disabled(h, false);
    }
}

fn shadow_bitmap(w: i32, h: i32, m: i32, dy: f32, radius: f32, k: i32) -> (u32, u32, Vec<u8>) {
    let (fw, fh) = (w + 2 * m, h + 2 * m);
    let (bw, bh) = (((fw / k).max(2)) as u32, ((fh / k).max(2)) as u32);
    let (hx, hy) = (w as f32 / 2.0, h as f32 / 2.0);
    let (cx, cy) = (fw as f32 / 2.0, fh as f32 / 2.0 + dy);
    let r = radius.min(hx).min(hy);
    let blur = 30.0f32;
    let peak = 0.26f32;
    let mut out = vec![0u8; (bw * bh * 4) as usize];
    for y in 0..bh {
        for x in 0..bw {
            let (px, py) = ((x as f32 + 0.5) * k as f32, (y as f32 + 0.5) * k as f32);
            let (qx, qy) = ((px - cx).abs() - (hx - r), (py - cy).abs() - (hy - r));
            let d = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - r;
            let t = (d / blur).clamp(0.0, 1.0);
            let a = peak * (1.0 - t) * (1.0 - t) * (1.0 - t);
            let i = ((y * bw + x) * 4) as usize;
            out[i + 3] = (a * 255.0).round() as u8;
        }
    }
    (bw, bh, out)
}

fn flag(h: isize) {
    let mut g = FLAGGED.lock().unwrap_or_else(|e| e.into_inner());
    if !g.contains(&h) {
        if snapshot::set_transitions_disabled(h, true) {
            g.push(h);
            log::line("fx", &format!("transisi DWM dimatikan hwnd={h}"));
        }
        if g.len() > 400 {
            g.retain(|x| focus::is_alive(*x));
        }
    }
}

fn openable(h: isize, screen: (i32, i32)) -> bool {
    let (is_root_unowned, zoomed, iconic) = unsafe {
        let hw = HWND(h as *mut _);
        let root_unowned = GetAncestor(hw, GA_ROOT) == hw && !GetWindow(hw, GW_OWNER).is_ok_and(|o| !o.0.is_null());
        (root_unowned, IsZoomed(hw).as_bool(), IsIconic(hw).as_bool())
    };
    should_animate_open(
        eligible(h),
        enumerate::cloaked(h),
        park::is_parked(h),
        is_root_unowned,
        zoomed,
        iconic,
        snapshot::frame_rect(h),
        screen,
    )
}

fn eligible(h: isize) -> bool {
    unsafe {
        let hw = HWND(h as *mut _);
        if !IsWindow(Some(hw)).as_bool() || !IsWindowVisible(hw).as_bool() {
            return false;
        }
        let style = GetWindowLongPtrW(hw, GWL_STYLE) as u32;
        let ex = GetWindowLongPtrW(hw, GWL_EXSTYLE) as u32;
        if style & WS_CAPTION.0 != WS_CAPTION.0 || ex & WS_EX_TOOLWINDOW.0 != 0 {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hw, Some(&mut pid));
        pid != std::process::id()
    }
}

pub fn restore(target: isize, icon: (i32, i32, i32, i32), dock: isize) -> bool {
    if crate::gamemode::is_active() { return false; }
    if !enabled() || !min_anim_on() {
        return false;
    }
    with_fx(|fx| {
        if fx.pending_restore.is_some() {
            return false;
        }
        let Some(pos) = fx.parked.iter().position(|p| p.hwnd == target) else { return false };
        let s = fx.parked.remove(pos);
        let (x, y, w, h) = s.rect;
        fx.play(s.surface.clone(), icon, (x, y, w, h), Kind::Restore);
        fx.snap = Some(s);
        fx.pending_restore = Some((target, dock));
        unsafe {
            SetTimer(Some(fx.hwnd), T_RESTORE, START_DELAY + Kind::Restore.ms() - 30, None);
        }
        true
    })
    .unwrap_or(false)
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Minimize,
    Restore,
    Close,
    Open,
}

impl Kind {
    fn ms(self) -> u32 {
        let g = genie_on();
        match self {
            Kind::Minimize => if g { 420 } else { 280 },
            Kind::Restore => if g { 380 } else { 260 },
            Kind::Close => 240,
            Kind::Open => 240,
        }
    }
}

fn span(ms: u32) -> TimeSpan {
    TimeSpan { Duration: ms as i64 * 10_000 }
}

impl Fx {
    fn ease(&self, a: (f32, f32), b: (f32, f32)) -> windows_core::Result<CompositionEasingFunction> {
        self.comp.CreateCubicBezierEasingFunction(Vector2 { X: a.0, Y: a.1 }, Vector2 { X: b.0, Y: b.1 })?.cast()
    }

    fn vec3(&self, obj: &CompositionObject, prop: &str, from: Vector3, frames: &[(f32, Vector3, (f32, f32), (f32, f32))], ms: u32) -> windows_core::Result<()> {
        let a = self.comp.CreateVector3KeyFrameAnimation()?;
        a.InsertKeyFrame(0.0, from)?;
        for (t, v, c1, c2) in frames {
            a.InsertKeyFrameWithEasingFunction(*t, *v, &self.ease(*c1, *c2)?)?;
        }
        a.SetDuration(span(ms))?;
        a.SetDelayTime(span(START_DELAY))?;
        a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
        obj.StartAnimation(&HSTRING::from(prop), &a)
    }

    fn scalar(&self, obj: &CompositionObject, prop: &str, frames: &[(f32, f32)], ms: u32) -> windows_core::Result<()> {
        let a = self.comp.CreateScalarKeyFrameAnimation()?;
        for (t, v) in frames {
            a.InsertKeyFrame(*t, *v)?;
        }
        a.SetDuration(span(ms))?;
        a.SetDelayTime(span(START_DELAY))?;
        a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
        obj.StartAnimation(&HSTRING::from(prop), &a)
    }

    fn play(&mut self, surface: CompositionDrawingSurface, a: (i32, i32, i32, i32), b: (i32, i32, i32, i32), kind: Kind) {
        if matches!(kind, Kind::Minimize | Kind::Restore) && genie_on() {
            let (win, icon) = if kind == Kind::Restore { (b, a) } else { (a, b) };
            match self.play_genie(surface, win, icon, kind == Kind::Restore) {
                Ok(()) => {
                    log::line("fx", &format!("animasi {} genie ({} ms) jendela {win:?} ikon {icon:?}", if kind == Kind::Restore { "restore" } else { "minimize" }, kind.ms()));
                    unsafe {
                        let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, self.screen.0, self.screen.1, SWP_NOACTIVATE);
                        let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                        SetTimer(Some(self.hwnd), T_HIDE, START_DELAY + kind.ms() + 80, None);
                    }
                }
                Err(e) => log::line("fx", &format!("genie gagal: {e}")),
            }
            return;
        }
        let mut go = || -> windows_core::Result<()> {
            let (win, icon) = match kind {
                Kind::Restore => (b, a),
                _ => (a, b),
            };
            let (wx, wy, ww, wh) = (win.0 as f32, win.1 as f32, win.2.max(1) as f32, win.3.max(1) as f32);
            let (ix, iy, iw, ih) = (icon.0 as f32, icon.1 as f32, icon.2.max(1) as f32, icon.3.max(1) as f32);
            if let Some(old) = self.sprite.take() {
                let _ = self.surface.root.Children()?.Remove(&old);
            }
            let sprite = self.comp.CreateSpriteVisual()?;
            let brush = self.comp.CreateSurfaceBrushWithSurface(&surface)?;
            brush.SetStretch(CompositionStretch::Fill)?;
            sprite.SetBrush(&brush)?;
            sprite.SetSize(Vector2 { X: ww, Y: wh })?;
            sprite.SetCenterPoint(Vector3 { X: ww / 2.0, Y: wh / 2.0, Z: 0.0 })?;
            self.surface.root.Children()?.InsertAtTop(&sprite)?;
            let obj: CompositionObject = sprite.cast()?;
            let at_win = Vector3 { X: wx, Y: wy, Z: 0.0 };
            let at_icon = Vector3 { X: ix + iw / 2.0 - ww / 2.0, Y: iy + ih / 2.0 - wh / 2.0, Z: 0.0 };
            let (sx, sy) = (iw / ww, ih / wh);
            let one = Vector3 { X: 1.0, Y: 1.0, Z: 1.0 };
            let ms = kind.ms();
            match kind {
                Kind::Minimize => {
                    sprite.SetOffset(at_win)?;
                    sprite.SetScale(one)?;
                    self.vec3(&obj, "Offset", at_win, &[(1.0, at_icon, (0.32, 0.0), (0.16, 1.0))], ms)?;
                    self.vec3(&obj, "Scale", one, &[(1.0, Vector3 { X: sx, Y: sy, Z: 1.0 }, (0.32, 0.0), (0.16, 1.0))], ms)?;
                    self.scalar(&obj, "Opacity", &[(0.0, 1.0), (0.75, 1.0), (1.0, 0.0)], ms)?;
                }
                Kind::Restore => {
                    let from = Vector3 { X: sx, Y: sy, Z: 1.0 };
                    sprite.SetOffset(at_icon)?;
                    sprite.SetScale(from)?;
                    self.vec3(&obj, "Offset", at_icon, &[(1.0, at_win, (0.16, 1.0), (0.3, 1.0))], ms)?;
                    self.vec3(&obj, "Scale", from, &[(1.0, one, (0.16, 1.0), (0.3, 1.0))], ms)?;
                    self.scalar(&obj, "Opacity", &[(0.0, 0.0), (0.18, 1.0), (1.0, 1.0)], ms)?;
                }
                Kind::Close => {
                    sprite.SetOffset(at_win)?;
                    sprite.SetScale(one)?;
                    self.vec3(&obj, "Scale", one, &[(1.0, Vector3 { X: 0.06, Y: 0.06, Z: 1.0 }, (0.33, 0.55), (0.45, 1.0))], ms)?;
                    self.scalar(&obj, "Opacity", &[(0.0, 1.0), (0.55, 0.92), (1.0, 0.0)], ms)?;
                }
                Kind::Open => {
                    let from = Vector3 { X: 0.91, Y: 0.91, Z: 1.0 };
                    sprite.SetOffset(at_win)?;
                    sprite.SetScale(from)?;
                    sprite.SetOpacity(0.0)?;
                    self.vec3(&obj, "Scale", from, &[(1.0, one, (0.16, 1.0), (0.3, 1.0))], ms)?;
                    self.scalar(&obj, "Opacity", &[(0.0, 0.0), (0.35, 1.0), (1.0, 1.0)], ms)?;
                }
            }
            self.sprite = Some(sprite);
            log::line("fx", &format!("animasi {} ({ms} ms) dari {a:?} ke {b:?}", match kind { Kind::Minimize => "minimize", Kind::Restore => "restore", Kind::Close => "tutup", Kind::Open => "buka" }));
            unsafe {
                let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, self.screen.0, self.screen.1, SWP_NOACTIVATE);
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                SetTimer(Some(self.hwnd), T_HIDE, START_DELAY + ms + 80, None);
            }
            Ok(())
        };
        if let Err(e) = go() {
            log::line("fx", &format!("animasi gagal: {e}"));
        }
    }

    fn play_genie(&mut self, surface: CompositionDrawingSurface, win: (i32, i32, i32, i32), icon: (i32, i32, i32, i32), reverse: bool) -> windows_core::Result<()> {
        use nacre_core::genie::{self, Rect as GRect};
        if let Some(old) = self.genie.take() {
            let _ = self.surface.root.Children()?.Remove(&old);
        }
        if let Some(old) = self.sprite.take() {
            let _ = self.surface.root.Children()?.Remove(&old);
        }
        let w = GRect { x: win.0 as f32, y: win.1 as f32, w: win.2.max(1) as f32, h: win.3.max(1) as f32 };
        let ic = GRect { x: icon.0 as f32, y: icon.1 as f32, w: icon.2.max(1) as f32, h: icon.3.max(1) as f32 };
        let n = ((w.h / 5.0) as usize).clamp(48, 120);
        let sh = w.h / n as f32;
        let ms = if reverse { Kind::Restore.ms() } else { Kind::Minimize.ms() };
        let samples = ((ms / 10) as usize).clamp(32, 56);
        let root = self.comp.CreateContainerVisual()?;
        self.surface.root.Children()?.InsertAtTop(&root)?;
        let (dur, delay) = (span(ms), span(START_DELAY));
        let v3 = |p: (f32, f32), z: f32| Vector3 { X: p.0, Y: p.1, Z: z };
        for i in 0..n {
            let s = self.comp.CreateSpriteVisual()?;
            let b = self.comp.CreateSurfaceBrushWithSurface(&surface)?;
            b.SetStretch(CompositionStretch::Fill)?;
            b.SetTransformMatrix(Matrix3x2 { M11: 1.0, M12: 0.0, M21: 0.0, M22: n as f32, M31: 0.0, M32: -(i as f32) * sh })?;
            s.SetBrush(&b)?;
            s.SetSize(Vector2 { X: w.w, Y: sh })?;
            s.SetCenterPoint(Vector3 { X: 0.0, Y: 0.0, Z: 0.0 })?;
            let (o0, s0) = genie::slice(i, n, genie::tau_at(0.0, reverse), w, ic);
            s.SetOffset(v3(o0, 0.0))?;
            s.SetScale(v3(s0, 1.0))?;
            root.Children()?.InsertAtTop(&s)?;

            let ao = self.comp.CreateVector3KeyFrameAnimation()?;
            let asc = self.comp.CreateVector3KeyFrameAnimation()?;
            for k in 0..samples {
                let t = k as f32 / (samples - 1) as f32;
                let (o, sc) = genie::slice(i, n, genie::tau_at(t, reverse), w, ic);
                ao.InsertKeyFrame(t, v3(o, 0.0))?;
                asc.InsertKeyFrame(t, v3(sc, 1.0))?;
            }
            for a in [&ao, &asc] {
                a.SetDuration(dur)?;
                a.SetDelayTime(delay)?;
                a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
            }
            let obj: CompositionObject = s.cast()?;
            obj.StartAnimation(&HSTRING::from("Offset"), &ao)?;
            obj.StartAnimation(&HSTRING::from("Scale"), &asc)?;
        }
        let fade = self.comp.CreateScalarKeyFrameAnimation()?;
        if reverse {
            fade.InsertKeyFrame(0.0, 0.0)?;
            fade.InsertKeyFrame(0.08, 1.0)?;
            fade.InsertKeyFrame(1.0, 1.0)?;
        } else {
            fade.InsertKeyFrame(0.0, 1.0)?;
            fade.InsertKeyFrame(0.88, 1.0)?;
            fade.InsertKeyFrame(1.0, 0.0)?;
        }
        fade.SetDuration(dur)?;
        fade.SetDelayTime(delay)?;
        fade.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
        root.SetOpacity(if reverse { 0.0 } else { 1.0 })?;
        root.cast::<CompositionObject>()?.StartAnimation(&HSTRING::from("Opacity"), &fade)?;
        self.genie = Some(root);
        Ok(())
    }

    fn begin_open(&mut self, h: isize) {
        if self.opened.contains(&h) || self.opening.as_ref().is_some_and(|o| o.hwnd == h) {
            return;
        }
        if !openable(h, self.screen) {
            return;
        }
        self.opened.insert(h);
        if self.opened.len() > 600 {
            self.opened.retain(|x| focus::is_alive(*x));
        }
        self.end_open();
        let Some(target) = snapshot::frame_rect(h) else { return };
        flag(h);
        let Some(p) = park::park(h) else { return };
        if !park::is_parked(h) {
            park::unpark(&p);
            return;
        }
        hold_parked(Some(p));
        self.opening = Some(Opening { hwnd: h, target, since: std::time::Instant::now(), playing: false });
        // SAFETY: `self.hwnd` is our live FX message window created in `init`.
        unsafe {
            SetTimer(Some(self.hwnd), T_OPEN_POLL, 16, None);
            SetTimer(Some(self.hwnd), T_OPEN_SAFE, OPEN_SAFE_MS, None);
        }
    }

    fn poll_open(&mut self) {
        let Some((h, target, waited, playing)) = self.opening.as_ref().map(|o| (o.hwnd, o.target, o.since.elapsed().as_millis(), o.playing)) else {
            unsafe {
                let _ = KillTimer(Some(self.hwnd), T_OPEN_POLL);
            }
            return;
        };
        if playing {
            return;
        }
        if !focus::is_alive(h) || !park::is_parked(h) {
            self.end_open_with("poll_changed");
            return;
        }
        let shot = snapshot::capture(h, 1).filter(|s| !crate::stage::blank(&s.bmp));
        match shot {
            Some(shot) => {
                unsafe {
                    let _ = KillTimer(Some(self.hwnd), T_OPEN_POLL);
                }
                match self.gfx.surface_from_bgra(shot.bmp.w, shot.bmp.h, &shot.bmp.bgra) {
                    Ok(surface) => {
                        if let Some(o) = self.opening.as_mut() {
                            o.playing = true;
                        }
                        self.play(surface.clone(), target, target, Kind::Open);
                        self.snap = Some(Snap { hwnd: h, rect: target, surface });
                        unsafe {
                            SetTimer(Some(self.hwnd), T_OPEN_END, START_DELAY + Kind::Open.ms() - 16, None);
                        }
                    }
                    Err(_) => self.end_open_with("surface_err"),
                }
            }
            None if waited > OPEN_WAIT_MS => self.end_open_with("wait_timeout"),
            None => {}
        }
    }

    fn end_open(&mut self) {
        self.end_open_with("end_open");
    }

    fn end_open_with(&mut self, reason: &str) {
        // SAFETY: `self.hwnd` is our live FX message window created in `init`.
        unsafe {
            let _ = KillTimer(Some(self.hwnd), T_OPEN_POLL);
            let _ = KillTimer(Some(self.hwnd), T_OPEN_END);
            let _ = KillTimer(Some(self.hwnd), T_OPEN_SAFE);
        }
        if self.opening.take().is_some() {
            release_parked(reason);
        }
    }

    fn capture_current(&mut self, log_it: bool) {
        let h = self.current;
        if h == 0 || !enabled() || !eligible(h) || focus::is_minimized(h) || park::is_parked(h) {
            return;
        }
        let Some(shot) = snapshot::capture(h, 1) else { return };
        if let Ok(surface) = self.gfx.surface_from_bgra(shot.bmp.w, shot.bmp.h, &shot.bmp.bgra) {
            if log_it {
                log::line("fx", &format!("tangkap hwnd={h} {}x{} (px {}x{})", shot.rect.2, shot.rect.3, shot.bmp.w, shot.bmp.h));
            }
            self.snap = Some(Snap { hwnd: h, rect: shot.rect, surface });
        }
    }

    fn icon_rect(&self, hwnd: isize) -> (i32, i32, i32, i32) {
        crate::dock::icon_rect_for(hwnd).unwrap_or((self.screen.0 / 2 - 24, self.screen.1 - 70, 48, 48))
    }

    fn on_event(&mut self, event: u32, h: isize) {
        self.on_look_event(event, h);
        if !enabled() {
            return;
        }
        match event {
            tracker::EV_SHOW | tracker::EV_UNCLOAKED => self.begin_open(h),
            tracker::EV_FOREGROUND => {
                if eligible(h) {
                    flag(h);
                    self.seen.insert(h);
                    self.current = h;
                    unsafe {
                        SetTimer(Some(self.hwnd), T_CAPTURE, 350, None);
                    }
                }
            }
            tracker::EV_MOVESIZE_END if h == self.current => unsafe {
                SetTimer(Some(self.hwnd), T_CAPTURE, 350, None);
            },
            tracker::EV_MINIMIZE_START if min_anim_on() => {
                if let Some(s) = &self.snap {
                    if s.hwnd == h && self.pending_restore.is_none() {
                        let (surface, rect) = (s.surface.clone(), s.rect);
                        crate::dock::reveal_for(START_DELAY + Kind::Minimize.ms() + 450);
                        let icon = self.icon_rect(h);
                        let keep = s.clone();
                        self.play(surface, rect, icon, Kind::Minimize);
                        self.parked.retain(|p| p.hwnd != h);
                        self.parked.push(keep);
                        if self.parked.len() > 2 {
                            self.parked.remove(0);
                        }
                    }
                }
            }
            tracker::EV_DESTROY => {
                self.parked.retain(|p| p.hwnd != h);
                self.opened.remove(&h);
                if self.opening.as_ref().is_some_and(|o| o.hwnd == h) {
                    self.end_open_with("destroy");
                }
                if let Some(s) = &self.snap {
                    if s.hwnd == h && !focus::is_alive(h) {
                        let (surface, rect) = (s.surface.clone(), s.rect);
                        self.play(surface, rect, rect, Kind::Close);
                        self.snap = None;
                        if self.current == h {
                            self.current = 0;
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn hide_shadow(&mut self) {
        self.shadow_target = 0;
        unsafe {
            let _ = KillTimer(Some(self.hwnd), T_SHADOW_WATCH);
        }
        if let Some(s) = &self.shadow {
            unsafe {
                let _ = ShowWindow(s.hwnd, SW_HIDE);
            }
        }
    }

    fn watch_shadow(&mut self) {
        let t = self.shadow_target;
        if t == 0 {
            self.hide_shadow();
            return;
        }
        let fg = focus::foreground();
        if fg != t {
            if eligible(fg) {
                self.update_shadow(fg, true);
            } else {
                self.hide_shadow();
            }
            return;
        }
        let gone = unsafe { IsIconic(HWND(t as *mut _)).as_bool() } || enumerate::cloaked(t);
        if gone {
            self.hide_shadow();
            return;
        }
        if snapshot::frame_rect(t) != Some(self.shadow_rect) {
            self.update_shadow(t, true);
        }
    }

    fn on_look_event(&mut self, event: u32, h: isize) {
        match event {
            tracker::EV_FOREGROUND => {
                if eligible(h) {
                    self.update_shadow(h, true);
                } else {
                    self.hide_shadow();
                }
            }
            tracker::EV_LOCATION if h == self.shadow_target => {
                self.update_shadow(h, false);
                unsafe {
                    SetTimer(Some(self.hwnd), T_SHADOW, 120, None);
                }
            }
            tracker::EV_MOVESIZE_END if h == self.shadow_target => {
                self.update_shadow(h, true);
            }
            tracker::EV_MINIMIZE_START | tracker::EV_DESTROY if h == self.shadow_target => self.hide_shadow(),
            _ => {}
        }
    }

    fn ensure_shadow_window(&mut self) -> windows_core::Result<()> {
        if self.shadow.is_some() {
            return Ok(());
        }
        unsafe {
            let hi: HINSTANCE = GetModuleHandleW(None)?.into();
            let class = w!("ArchytShadow");
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(shadow_proc), hInstance: hi, lpszClassName: class, ..Default::default() });
            let hwnd = CreateWindowExW(
                WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED,
                class,
                w!("archyt-shadow"),
                WS_POPUP,
                0, 0, 100, 100,
                None, None, Some(hi), None,
            )?;
            let _ = SetLayeredWindowAttributes(hwnd, windows::Win32::Foundation::COLORREF(0), 255, LWA_ALPHA);
            let surface = attach(&self.comp, hwnd, (100.0, 100.0))?;
            let sprite = self.comp.CreateSpriteVisual()?;
            surface.root.Children()?.InsertAtTop(&sprite)?;
            self.shadow = Some(ShadowWin { hwnd, surface, sprite });
        }
        Ok(())
    }

    fn update_shadow(&mut self, h: isize, full: bool) {
        let p = prefs::get();
        if !p.win_shadow || h == 0 || !eligible(h) {
            self.hide_shadow();
            return;
        }
        unsafe {
            let hw = HWND(h as *mut _);
            if IsZoomed(hw).as_bool() || IsIconic(hw).as_bool() {
                self.hide_shadow();
                return;
            }
        }
        let Some((x, y, w, ht)) = snapshot::frame_rect(h) else { return };
        if w < 80 || ht < 60 {
            self.hide_shadow();
            return;
        }
        if self.ensure_shadow_window().is_err() {
            return;
        }
        let scale = unsafe { windows::Win32::UI::HiDpi::GetDpiForSystem() }.max(96) as f32 / 96.0;
        let (m, dy, radius) = ((SHADOW_MARGIN as f32 * scale) as i32, 10.0 * scale, 8.0 * scale);
        let (fw, fh) = (w + 2 * m, ht + 2 * m);
        let key = (fw, fh, radius as i32);
        let go = |this: &mut Fx| -> windows_core::Result<()> {
            let Some(sh) = &this.shadow else { return Ok(()) };
            if full && key != this.shadow_key {
                let (bw, bh, data) = shadow_bitmap(w, ht, m, dy, radius, 4);
                let surface = this.gfx.surface_from_bgra(bw, bh, &data)?;
                let brush = this.comp.CreateSurfaceBrushWithSurface(&surface)?;
                brush.SetStretch(CompositionStretch::Fill)?;
                sh.sprite.SetBrush(&brush)?;
                sh.sprite.SetSize(Vector2 { X: fw as f32, Y: fh as f32 })?;
                sh.surface.root.SetSize(Vector2 { X: fw as f32, Y: fh as f32 })?;
                this.shadow_key = key;
            }
            unsafe {
                let below = GetWindow(HWND(h as *mut _), GW_HWNDNEXT).unwrap_or(HWND_BOTTOM);
                let _ = SetWindowPos(sh.hwnd, Some(below), x - m, y - m, fw, fh, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            }
            Ok(())
        };
        if go(self).is_ok() {
            self.shadow_target = h;
            self.shadow_rect = (x, y, w, ht);
            unsafe {
                SetTimer(Some(self.hwnd), T_SHADOW_WATCH, 250, None);
            }
        }
    }

    fn hide_overlay(&mut self) {
        if let Some(old) = self.genie.take() {
            if let Ok(k) = self.surface.root.Children() {
                let _ = k.Remove(&old);
            }
        }
        if let Some(old) = self.sprite.take() {
            if let Ok(k) = self.surface.root.Children() {
                let _ = k.Remove(&old);
            }
        }
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
    }

    fn apply_prefs(&mut self) {
        let fg = focus::foreground();
        if eligible(fg) {
            self.update_shadow(fg, true);
        } else if !prefs::get().win_shadow {
            self.hide_shadow();
        }
        unsafe {
            if enabled() {
                SetTimer(Some(self.hwnd), T_REFRESH, 4000, None);
                if self.current == 0 {
                    let fg = focus::foreground();
                    if eligible(fg) {
                        flag(fg);
                        self.current = fg;
                        SetTimer(Some(self.hwnd), T_CAPTURE, 200, None);
                    }
                }
            } else {
                let _ = KillTimer(Some(self.hwnd), T_REFRESH);
                self.end_open();
                self.snap = None;
                self.hide_overlay();
                restore_all();
            }
        }
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_FX => {
            with_fx(|fx| fx.on_event(wp.0 as u32, lp.0));
            LRESULT(0)
        }
        prefs::WM_PREFS => {
            with_fx(|fx| fx.apply_prefs());
            LRESULT(0)
        }
        WM_TIMER => {
            let id = wp.0;
            match id {
                T_HIDE | T_CAPTURE | T_RESTORE | T_SHADOW | T_OPEN_END | T_OPEN_SAFE => {
                    let _ = KillTimer(Some(hwnd), id);
                }
                _ => {}
            }
            with_fx(|fx| match id {
                T_SHADOW => {
                    let t = fx.shadow_target;
                    if t != 0 {
                        fx.update_shadow(t, true);
                    }
                }
                T_SHADOW_WATCH => fx.watch_shadow(),
                T_OPEN_POLL => fx.poll_open(),
                T_OPEN_END => fx.end_open_with("open_end"),
                T_OPEN_SAFE => {
                    if fx.opening.is_some() {
                        log::line("fx", "batas waktu aman animasi buka terlampaui; memulihkan jendela");
                        fx.end_open_with("safe_timeout");
                    }
                }
                T_CAPTURE => fx.capture_current(true),
                T_REFRESH => fx.capture_current(false),
                T_HIDE => {
                    fx.hide_overlay();
                    fx.pending_restore = None;
                }
                T_RESTORE => {
                    if let Some((t, dock)) = fx.pending_restore {
                        let ok = focus::activate(t, dock);
                        log::line("fx", &format!("restore hwnd={t} ok={ok}"));
                    }
                }
                _ => {}
            });
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe extern "system" fn shadow_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_NCHITTEST => LRESULT(-1),
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

#[cfg(test)]
mod tests {
    use super::{needs_force_unpark, should_animate_open};

    #[test]
    fn should_animate_open_rejects_invalid_and_non_top_level_windows() {
        let scr = (1920, 1080);
        assert!(should_animate_open(true, false, false, true, false, false, Some((100, 100, 900, 600)), scr));
        assert!(!should_animate_open(false, false, false, true, false, false, Some((100, 100, 900, 600)), scr));
        assert!(!should_animate_open(true, true, false, true, false, false, Some((100, 100, 900, 600)), scr));
        assert!(!should_animate_open(true, false, true, true, false, false, Some((100, 100, 900, 600)), scr));
        assert!(!should_animate_open(true, false, false, false, false, false, Some((100, 100, 900, 600)), scr));
        assert!(!should_animate_open(true, false, false, true, true, false, Some((100, 100, 900, 600)), scr));
        assert!(!should_animate_open(true, false, false, true, false, true, Some((100, 100, 900, 600)), scr));
        assert!(!should_animate_open(true, false, false, true, false, false, Some((100, 100, 0, 0)), scr));
        assert!(!should_animate_open(true, false, false, true, false, false, Some((0, 0, 1920, 1080)), scr));
        assert!(!should_animate_open(true, false, false, true, false, false, Some((-900, -600, 800, 500)), scr));
        assert!(!should_animate_open(true, false, false, true, false, false, None, scr));
    }

    #[test]
    fn needs_force_unpark_catches_self_resized_parked_windows_but_not_onscreen_moves() {
        let origin = (-1276, -716); // parked 1280x720 at SLIVER=4
        // Exact parked sliver
        assert!(needs_force_unpark((-1276, -716, 4, 4), origin));
        // App resized wider (+40px) while parked -> right=44 (> SLIVER+2), still off-screen!
        assert!(needs_force_unpark((-1276, -716, 44, 24), origin));
        // App resized narrower (-40px) while parked -> right=-36 (<= 0), still off-screen!
        assert!(needs_force_unpark((-1276, -716, -36, -16), origin));
        // App moved itself cleanly onto the visible screen -> do NOT force-unpark
        assert!(!needs_force_unpark((200, 120, 1480, 840), origin));
        // Minimized to (-32000, -32000) -> far from parked origin, do NOT force-unpark
        assert!(!needs_force_unpark((-32000, -32000, -31840, -31970), origin));
    }
}
