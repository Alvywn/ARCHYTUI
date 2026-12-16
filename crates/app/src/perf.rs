//! Opt-in observers. Only fixed labels, numeric fields and filtered class names enter the log.
use nacre_core::{
    monitor::MonitorRect,
    perf::{age_ms, HEARTBEAT_MS, LATE_DECISION_MS, SLOW_HANDLER_MS},
    visibility::policy::Inputs,
};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::{HWND, RECT},
    System::SystemInformation::GetTickCount,
    UI::{Input::KeyboardAndMouse::GetCapture, WindowsAndMessaging::*},
};

pub const TIMER: usize = 0x5046;
static ENABLED: AtomicBool = AtomicBool::new(false);
thread_local! {
    static MAIN:Cell<isize>=const {Cell::new(0)};
    static RUNNING:Cell<bool>=const {Cell::new(false)};
    static HEART:Cell<Option<Instant>>=const {Cell::new(None)};
    static MONITORS:RefCell<Vec<(MonitorRect,MonitorRect)>>=const {RefCell::new(Vec::new())};
    static LAST_SCAN:Cell<Option<Instant>>=const {Cell::new(None)};
    static RATE:RefCell<Budget>=RefCell::new(Budget::default());
    static EVENT:Cell<Option<Event>>=const {Cell::new(None)};
    static BARS:RefCell<HashMap<isize,Bar>>=RefCell::new(HashMap::new());
    static START:Cell<Option<Start>>=const {Cell::new(None)};
    static PAINT:Cell<Option<(isize,u32)>>=const {Cell::new(None)};
    static KEY_TRIGGER:Cell<Option<u32>>=const {Cell::new(None)};
    static PRESS:Cell<Option<(isize,u32)>>=const {Cell::new(None)};
}
#[derive(Default)]
struct Budget {
    lines: usize,
    groups: HashMap<(&'static str, usize), (Instant, u32)>,
}
fn emit(group: &'static str, id: usize, interval: u64, detail: impl FnOnce() -> String) {
    let allowed = RATE.with_borrow_mut(|b| {
        if b.lines >= 400 {
            return None;
        }
        let key = (group, id);
        if let Some((last, n)) = b.groups.get_mut(&key) {
            if last.elapsed() < Duration::from_millis(interval) {
                *n = n.saturating_add(1);
                return None;
            }
        }
        b.lines += 1;
        Some(
            b.groups
                .insert(key, (Instant::now(), 0))
                .map_or(0, |(_, n)| n),
        )
    });
    if let Some(skipped) = allowed {
        nacre_platform::log::line(
            "perf",
            &format!("tick={} {} suppressed={skipped}", tick(), detail()),
        );
    }
}
fn tick() -> u32 {
    // SAFETY: reads the system uptime counter without pointers.
    unsafe { GetTickCount() }
}
pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed) && RUNNING.get()
}
pub fn mark() -> Option<Instant> {
    enabled().then(Instant::now)
}
pub fn init(hwnd: HWND, on: bool) {
    if on {
        MAIN.set(hwnd.0 as isize);
        ENABLED.store(true, Ordering::Relaxed);
        nacre_platform::wins::tracker::observe_foreground(event);
        resume();
    }
}
pub fn resume() {
    if !ENABLED.load(Ordering::Relaxed) || RUNNING.replace(true) {
        return;
    }
    HEART.set(Some(Instant::now()));
    // SAFETY: owned UI HWND, dedicated timer ID, no callback.
    unsafe {
        SetTimer(
            Some(HWND(MAIN.get() as *mut _)),
            TIMER,
            HEARTBEAT_MS as u32,
            None,
        );
    }
}
pub fn pause() {
    if !RUNNING.replace(false) {
        return;
    }
    // SAFETY: removes only the diagnostics timer from its owning window.
    unsafe {
        let _ = KillTimer(Some(HWND(MAIN.get() as *mut _)), TIMER);
    }
    EVENT.set(None);
    PRESS.set(None);
    HEART.set(None);
}
pub fn shutdown() {
    pause();
    ENABLED.store(false, Ordering::Relaxed);
}
pub struct Dispatch(&'static str, u32, Instant);
pub fn dispatch(class: &'static str, msg: u32) -> Option<Dispatch> {
    mark().map(|t| Dispatch(class, msg, t))
}
impl Drop for Dispatch {
    fn drop(&mut self) {
        let ms = self.2.elapsed();
        if ms > Duration::from_millis(SLOW_HANDLER_MS) {
            emit(self.0, 0, 500, || {
                format!(
                    "handler class={} msg={:#x} duration_ms={}",
                    self.0,
                    self.1,
                    ms.as_millis()
                )
            })
        }
    }
}
#[derive(Clone, Copy)]
struct Event {
    hwnd: isize,
    time: u32,
    source: &'static str,
}
struct Bar {
    name: &'static str,
    seen: bool,
    evaluated: bool,
    reported: bool,
    bounds: MonitorRect,
}
fn missing(e: Event, expired: bool) {
    let age = age_ms(tick(), e.time);

    BARS.with_borrow_mut(|bars| {
        for (&hwnd, b) in bars {
            if nacre_core::perf::missing_geometry(b.evaluated, b.reported, age, !expired) {
                b.reported = true;
                emit("missing", hwnd as usize, 200, || {
                    format!(
                        "no-decision reason=no-correlated-geometry bar={} monitor={:?} foreground={:#x} source={} age_ms={age}",
                        b.name, b.bounds, e.hwnd, e.source
                    )
                });
            }
        }
    });
}
fn begin(e: Event) {
    if let Some(prev) = EVENT.replace(Some(e)) {
        missing(prev, false)
    }
    BARS.with_borrow_mut(|bars| {
        for b in bars.values_mut() {
            b.seen = false;
            b.evaluated = false;
            b.reported = false;
        }
    });
}
fn event(hwnd: isize, time: u32) {
    if enabled() {
        begin(Event {
            hwnd,
            time,
            source: "WinEvent",
        })
    }
}
pub fn heartbeat() {
    if let Some(prev) = HEART.replace(Some(Instant::now())) {
        let ms = prev.elapsed().as_millis();
        if ms > 200 {
            emit("heartbeat", 0, 500, || format!("heartbeat gap_ms={ms}"));
        }
    }
    // SAFETY: queries foreground identity only, with writable local PID storage.
    let (fg, pid) = unsafe {
        let h = GetForegroundWindow();
        let mut p = 0;
        GetWindowThreadProcessId(h, Some(&mut p));
        (h.0 as isize, p)
    };
    if fg != 0 && pid != std::process::id() && EVENT.get().is_none_or(|e| e.hwnd != fg) {
        begin(Event {
            hwnd: fg,
            time: tick(),
            source: "heartbeat",
        });
    }
    if let Some(e) = EVENT.get() {
        missing(e, true)
    }
    if LAST_SCAN
        .get()
        .is_none_or(|t| t.elapsed() >= Duration::from_secs(1))
    {
        LAST_SCAN.set(Some(Instant::now()));
        let rects: Vec<_> = nacre_platform::monitor::enumerate()
            .into_iter()
            .map(|m| (m.rect, m.work_area))
            .collect();
        MONITORS.with_borrow_mut(|old| {
            if *old != rects {
                emit("monitors", 0, 0, || {
                    format!("monitors (rcMonitor,rcWork)={rects:?}")
                });
                *old = rects;
            }
        });
    }
}
pub fn forget(hwnd: HWND) {
    if ENABLED.load(Ordering::Relaxed) {
        BARS.with_borrow_mut(|b| b.remove(&(hwnd.0 as isize)));
    }
}
pub fn evaluated(
    name: &'static str,
    hwnd: HWND,
    bounds: MonitorRect,
    raw: nacre_platform::wins::overlap::Overlap,
) {
    if !enabled() {
        return;
    }
    let tracked = nacre_platform::wins::tracker::external_foreground();
    let event = EVENT.get().filter(|e| e.hwnd == tracked);
    BARS.with_borrow_mut(|bars| {
        let bar = bars.entry(hwnd.0 as isize).or_insert(Bar {
            name,
            seen: false,
            evaluated: false,
            reported: false,
            bounds,
        });
        bar.evaluated |= event.is_some();
        bar.bounds = bounds;
    });
    emit("geometry", hwnd.0 as usize, 250, || {
        format!(
        "geometry bar={name} monitor={bounds:?} tracker_fg={tracked:#x} overlap={} fullscreen={} event_age_ms={:?}",
        raw.overlapped,raw.fullscreen,event.map(|e| age_ms(tick(),e.time)))
    });
}

pub fn decision(
    name: &'static str,
    hwnd: HWND,
    smart: bool,
    bounds: MonitorRect,
    i: Inputs,
    hide: bool,
) {
    if !enabled() {
        return;
    }
    if !smart {
        forget(hwnd);
        return;
    }
    let id = hwnd.0 as isize;
    // SAFETY: read-only instantaneous HWND query. No process handle is opened.
    let fg = unsafe { GetForegroundWindow() };
    let e = EVENT.get().filter(|e| e.hwnd == fg.0 as isize);
    let first = BARS.with_borrow_mut(|bars| {
        let b = bars.entry(id).or_insert(Bar {
            name,
            seen: false,
            evaluated: false,
            reported: false,
            bounds,
        });
        let first = !b.seen && e.is_some();
        b.seen |= e.is_some();
        b.bounds = bounds;
        first
    });
    let age = e.map(|e| age_ms(tick(), e.time));
    emit(
        if first { "first-decision" } else { "decision" },
        id as usize,
        if first { 150 } else { 1500 },
        || {
            let mut class = [0u16; 96];
            let mut rect = RECT::default();
            // SAFETY: all output buffers are local. A disappeared HWND yields missing fields.
            let (n, ok, z, m) = unsafe {
                (
                    GetClassNameW(fg, &mut class),
                    GetWindowRect(fg, &mut rect).is_ok(),
                    IsZoomed(fg).as_bool(),
                    IsIconic(fg).as_bool(),
                )
            };
            let class = String::from_utf16_lossy(&class[..n.max(0) as usize]);
            let class = if class.contains(['/', '\\', ':']) {
                "<redacted>".into()
            } else {
                class.chars().take(40).collect::<String>()
            };
            format!("decision bar={name} monitor={bounds:?} fg={:#x} class={class:?} rect={:?} IsZoomed={z} IsIconic={m} {i:?} should_hide={hide} source={:?} age_ms={age:?} late={}",fg.0 as usize,ok.then_some((rect.left,rect.top,rect.right,rect.bottom)),e.map(|e|e.source),first&&age.is_some_and(|a|a>LATE_DECISION_MS))
        },
    );
}
pub fn animation(name: &'static str, hwnd: HWND) {
    if enabled() && BARS.with_borrow(|b| b.contains_key(&(hwnd.0 as isize))) {
        emit("animation", hwnd.0 as usize, 100, || {
            format!(
                "hide-start bar={name} event_age_ms={:?}",
                EVENT.get().map(|e| age_ms(tick(), e.time))
            )
        });
    }
}
pub fn deck_hit(hwnd: HWND, code: isize) {
    emit("hit-test", hwnd.0 as usize, 2000, || {
        // SAFETY: only queries capture on the input thread.
        let capture = unsafe { GetCapture() };
        let (popup, hook) = nacre_platform::input::dismiss_diagnostics();
        format!(
            "deck hit-test code={code} capture={:#x} popup={popup} hook={hook}",
            capture.0 as usize
        )
    });
}

pub fn deck(hwnd: HWND, stage: &'static str, hit: impl FnOnce() -> bool) {
    if !enabled() {
        return;
    }
    // SAFETY: reads the current thread's input message time and capture state.
    let (time, capture) = unsafe { (GetMessageTime() as u32, GetCapture()) };
    if stage == "down" {
        PRESS.set(Some((hwnd.0 as isize, time)))
    }
    let press = PRESS.get().filter(|(h, _)| *h == hwnd.0 as isize);
    emit(stage, hwnd.0 as usize, 80, || {
        let (popup, hook) = nacre_platform::input::dismiss_diagnostics();
        format!("deck {stage} hit_or_pressed={} capture={:#x} own_capture={} popup={popup} hook={hook} queue_ms={} since_down_ms={:?}",hit(),capture.0 as usize,capture==hwnd,age_ms(tick(),time),press.map(|(_,t)|age_ms(tick(),t)))
    });
}
#[derive(Clone, Copy, Default)]
struct Start {
    trigger: u32,
    apps: Duration,
    tray: Duration,
    icons: Duration,
    layout: Duration,
    show: Duration,
}
pub fn key_trigger(time: Option<u32>) {
    if enabled() {
        KEY_TRIGGER.set(time);
    }
}

pub fn paint(hwnd: HWND) {
    if !enabled() {
        return;
    }
    if let Some((h, trigger)) = PAINT.get() {
        if h == hwnd.0 as isize {
            PAINT.set(None);
            emit("paint", 0, 50, || {
                format!(
                    "start first_paint trigger_tick={trigger} trigger_to_paint_ms={}",
                    age_ms(tick(), trigger)
                )
            });
        }
    }
}

pub fn cancel_paint() {
    if enabled() {
        PAINT.set(None);
    }
}
pub struct Sample;
pub fn start_sample() -> Option<Sample> {
    if !enabled() {
        return None;
    }
    // SAFETY: obtains the timestamp of the message that triggered this UI operation.
    START.set(Some(Start {
        trigger: KEY_TRIGGER
            .get()
            .unwrap_or_else(|| unsafe { GetMessageTime() } as u32),
        ..Default::default()
    }));
    Some(Sample)
}
impl Drop for Sample {
    fn drop(&mut self) {
        START.set(None)
    }
}
pub fn phase(label: &str, t: Option<Instant>) {
    if let (Some(mut s), Some(t)) = (START.get(), t) {
        let d = t.elapsed();
        match label {
            "apps" => s.apps = d,
            "tray" => s.tray = d,
            "icons" => s.icons += d,
            "layout" => s.layout = d,
            "show" => s.show = d,
            _ => return,
        }
        START.set(Some(s));
    }
}
pub fn visible(hwnd: HWND) {
    if let Some(s) = START.get() {
        // SAFETY: reads the popup visibility flag without waiting for a DWM frame.
        let visible = unsafe { IsWindowVisible(hwnd) }.as_bool();
        if visible {
            PAINT.set(Some((hwnd.0 as isize, s.trigger)));
        }
        emit("start", 0, 50, || {
            format!("start first_show visible={visible} trigger_tick={} trigger_to_show_ms={} apps_us={} tray_us={} icons_us={} layout_excl_icons_us={} show_us={}",s.trigger,age_ms(tick(),s.trigger),s.apps.as_micros(),s.tray.as_micros(),s.icons.as_micros(),s.layout.saturating_sub(s.icons).as_micros(),s.show.as_micros())
        });
    }
}
