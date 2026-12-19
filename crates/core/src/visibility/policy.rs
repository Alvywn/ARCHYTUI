#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Always,
    AutoHide,
    OnDemand,
}

impl Mode {
    pub fn parse(s: &str) -> Option<Mode> {
        match s {
            "always" | "fixed" => Some(Mode::Always),
            "auto" | "smart" | "auto-hide" => Some(Mode::AutoHide),
            "peek" | "demand" => Some(Mode::OnDemand),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Inputs {
    pub overlapped: bool,
    pub interacting: bool,
    pub edge_armed: bool,
    pub starting: bool,
    pub fullscreen: bool,
    pub revealing: bool,
}

pub fn follow_rail_reveal(mode: Mode, monitor: crate::monitor::MonitorRect, rail: Option<crate::monitor::MonitorRect>) -> bool {
    mode == Mode::AutoHide && rail == Some(monitor)
}

/// Hover and its leave delay keep the Deck usable over ordinary windows.
/// In smart fullscreen only an active operation keeps it open.
pub fn deck_interacting(mode: Mode, fullscreen: bool, active: bool, hovering_or_grace: bool) -> bool {
    active || (hovering_or_grace && !(mode == Mode::AutoHide && fullscreen))
}

pub fn should_hide(mode: Mode, i: &Inputs) -> bool {
    if i.revealing {
        return false;
    }
    if i.fullscreen {
        return !i.interacting;
    }
    if i.starting {
        return false;
    }
    match mode {
        Mode::Always => false,
        Mode::AutoHide => i.overlapped && !i.interacting && !i.edge_armed,
        Mode::OnDemand => !i.interacting && !i.edge_armed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn i() -> Inputs {
        Inputs::default()
    }

    #[test]
    fn smart_deck_hides_on_fullscreen_with_stationary_pointer() {
        let hide = |fullscreen, active| should_hide(Mode::AutoHide, &Inputs {
            fullscreen,
            overlapped: true,
            interacting: deck_interacting(Mode::AutoHide, fullscreen, active, true),
            ..i()
        });
        assert!(!hide(false, false));
        assert!(hide(true, false));
        assert!(!hide(true, true));
        assert!(deck_interacting(Mode::Always, true, false, true));
    }

    #[test]
    fn always_never_hides_except_fullscreen() {
        assert!(!should_hide(Mode::Always, &Inputs { overlapped: true, ..i() }));
        assert!(should_hide(Mode::Always, &Inputs { fullscreen: true, ..i() }));
    }

    #[test]
    fn autohide_hides_only_when_overlapped_and_idle() {
        assert!(!should_hide(Mode::AutoHide, &i()));
        assert!(should_hide(Mode::AutoHide, &Inputs { overlapped: true, ..i() }));
        assert!(!should_hide(Mode::AutoHide, &Inputs { overlapped: true, interacting: true, ..i() }));
        assert!(!should_hide(Mode::AutoHide, &Inputs { overlapped: true, edge_armed: true, ..i() }));
    }

    #[test]
    fn ondemand_hides_unless_used_or_edge_touched() {
        assert!(should_hide(Mode::OnDemand, &i()));
        assert!(!should_hide(Mode::OnDemand, &Inputs { interacting: true, ..i() }));
        assert!(!should_hide(Mode::OnDemand, &Inputs { edge_armed: true, ..i() }));
    }

    #[test]
    fn startup_animation_blocks_hiding() {
        assert!(!should_hide(Mode::OnDemand, &Inputs { starting: true, ..i() }));
    }

    #[test]
    fn fullscreen_hides_even_when_edge_is_armed() {
        assert!(should_hide(Mode::AutoHide, &Inputs { fullscreen: true, edge_armed: true, ..i() }));
        assert!(!should_hide(Mode::AutoHide, &Inputs { fullscreen: true, interacting: true, ..i() }));
    }

    #[test]
    fn smart_visor_follows_only_an_active_rail_on_its_monitor() {
        use crate::monitor::MonitorRect;
        let left = MonitorRect { left: -1920, top: 0, right: 0, bottom: 1080 };
        let right = MonitorRect { left: 0, right: 1920, ..left };
        for (mode, rail, hidden) in [
            (Mode::AutoHide, Some(left), false),
            (Mode::AutoHide, None, true),
            (Mode::AutoHide, Some(right), true),
            (Mode::OnDemand, Some(left), true),
            (Mode::Always, Some(left), true),
        ] {
            let inputs = Inputs { fullscreen: true, overlapped: true, revealing: follow_rail_reveal(mode, left, rail), ..i() };
            assert_eq!(should_hide(mode, &inputs), hidden);
        }
    }

    #[test]
    fn minimize_reveal_shows_surface_in_every_mode() {
        for mode in [Mode::Always, Mode::AutoHide, Mode::OnDemand] {
            assert!(!should_hide(mode, &Inputs { revealing: true, overlapped: true, fullscreen: true, ..i() }));
        }
    }

    #[test]
    fn legacy_mode_names_map_to_one_policy() {
        assert_eq!(Mode::parse("fixed"), Some(Mode::Always));
        assert_eq!(Mode::parse("smart"), Some(Mode::AutoHide));
        assert_eq!(Mode::parse("peek"), Some(Mode::OnDemand));
        assert_eq!(Mode::parse("???"), None);
    }
}
