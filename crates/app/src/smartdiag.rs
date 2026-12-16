use nacre_core::monitor::MonitorRect;
use nacre_platform::wins::overlap::{Diagnostic, Overlap, WindowSnapshot};

fn rect(r: MonitorRect) -> String {
    format!("{},{},{},{}", r.left, r.top, r.right, r.bottom)
}

fn monitor_fields(bounds: MonitorRect) -> (String, String, String) {
    let found = nacre_platform::monitor::enumerate()
        .into_iter()
        .find(|m| m.rect == bounds);
    let Some(m) = found else {
        return (rect(bounds), "unknown".into(), "unknown".into());
    };
    let delta = format!(
        "L{} R{} T{} B{}",
        m.work_area.left - m.rect.left,
        m.rect.right - m.work_area.right,
        m.work_area.top - m.rect.top,
        m.rect.bottom - m.work_area.bottom,
    );
    (rect(m.rect), rect(m.work_area), delta)
}

fn modes() -> String {
    let p = crate::prefs::get();
    format!(
        "rail={:?}/enabled:{}/reserve:{} visor={:?}/enabled:{}/reserve:{} deck={}",
        p.menubar_behavior,
        p.menubar,
        p.menubar_behavior.reserves(),
        p.notch,
        p.notch_enabled,
        p.notch.reserves(),
        crate::dock::smart_diagnostics_state(),
    )
}

fn appbar_state() -> String {
    let slots = nacre_platform::shell::appbar::snapshot();
    format!(
        "appbar_top={} appbar_bottom={} deck_appbar_registered={} taskbar_hidden={} taskbar_registered_by_archyt=false taskbar_appbar=Windows-Shell-owned",
        if slots.top_hwnd == 0 {
            "none".to_string()
        } else {
            format!("{:#x}", slots.top_hwnd)
        },
        if slots.bottom_hwnd == 0 {
            "none".to_string()
        } else {
            format!("{:#x}", slots.bottom_hwnd)
        },
        slots.bottom_hwnd != 0,
        nacre_platform::shell::taskbar::is_hidden(),
    )
}

fn window(value: Option<&WindowSnapshot>) -> String {
    let Some(w) = value else { return "none".into() };
    let r = w.rect.map(rect).unwrap_or_else(|| "unknown".into());
    format!(
        "hwnd={:#x},pid={},class={:?},exe={:?},rect={},IsZoomed={},IsIconic={},style={:#x},caption={},thickframe={},exstyle={:#x}",
        w.hwnd,
        w.pid,
        w.class,
        std::path::Path::new(&w.exe).file_name().and_then(|s| s.to_str()),
        r,
        w.is_zoomed,
        w.is_iconic,
        w.style,
        w.style & 0x00C0_0000 != 0,
        w.style & 0x0004_0000 != 0,
        w.ex_style,
    )
}

pub fn snapshot(reason: &str) {
    if !nacre_platform::log::smart_diagnostics_enabled() {
        return;
    }
    nacre_platform::log::smart_line(&format!(
        "snapshot event={reason} {} {}",
        modes(),
        appbar_state()
    ));
    for m in nacre_platform::monitor::enumerate() {
        let delta = format!(
            "L{} R{} T{} B{}",
            m.work_area.left - m.rect.left,
            m.rect.right - m.work_area.right,
            m.work_area.top - m.rect.top,
            m.rect.bottom - m.work_area.bottom,
        );
        nacre_platform::log::smart_line(&format!(
            "monitor event={reason} device={:?} primary={} rcMonitor={} rcWork={} work_delta={delta}",
            m.device_name,
            m.primary,
            rect(m.rect),
            rect(m.work_area),
        ));
    }
}

pub fn decision(
    bar: &str,
    bounds: MonitorRect,
    effective: Overlap,
    hide: bool,
    forced_off: bool,
    diag: &Diagnostic,
) {
    if !nacre_platform::log::smart_diagnostics_enabled() {
        return;
    }
    let (monitor, work, delta) = monitor_fields(bounds);
    nacre_platform::log::smart_line(&format!(
        "decision bar={bar} {} rcMonitor={monitor} rcWork={work} work_delta={delta} source={} raw_overlap={} raw_fullscreen={} effective_overlap={} effective_fullscreen={} class={} reason={:?} should_hide={hide} forced_off={forced_off} foreground=[{}] evaluated=[{}]",
        modes(),
        diag.source,
        diag.result.overlapped,
        diag.result.fullscreen,
        effective.overlapped,
        effective.fullscreen,
        diag.classification,
        diag.reason,
        window(diag.foreground.as_ref()),
        window(diag.evaluated.as_ref()),
    ));
}

pub fn event(event: &str) {
    if nacre_platform::log::smart_diagnostics_enabled() {
        snapshot(event);
    }
}
