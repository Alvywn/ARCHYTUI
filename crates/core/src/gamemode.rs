pub mod rules;
use std::time::Duration;

/// Return the session trigger (true for automatic detection), or disable the controller.
pub fn session_trigger(
    safe: bool,
    manual_flag: bool,
    auto_flag: bool,
    enabled: bool,
    automatic: bool,
) -> Option<bool> {
    if safe {
        None
    } else if auto_flag {
        Some(true)
    } else if manual_flag {
        Some(false)
    } else {
        enabled.then_some(automatic)
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum GameHotkey {
    #[default]
    Off,
    CtrlShiftG,
    CtrlAltG,
}
impl GameHotkey {
    pub fn key(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::CtrlShiftG => "ctrl_shift_g",
            Self::CtrlAltG => "ctrl_alt_g",
        }
    }
    pub fn parse(key: &str) -> Option<Self> {
        [Self::Off, Self::CtrlShiftG, Self::CtrlAltG]
            .into_iter()
            .find(|choice| choice.key() == key)
    }
}

pub fn manual_toggle(active: bool, waiting: bool) -> Override {
    if active || waiting {
        Override::ForceOff
    } else {
        Override::ForceOn
    }
}

const ENTER_DELAY: Duration = Duration::from_secs(1);
const EXIT_DELAY: Duration = Duration::from_secs(2);
const MIN_TRANSITION_INTERVAL: Duration = Duration::from_secs(2);
// With the planned one-second sampling interval, a longer gap cannot establish stability.
const MAX_SAMPLE_GAP: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotificationState {
    Normal,
    ExclusiveD3dFullscreen,
    Busy,
    Presentation,
    NotPresent,
    QuietTime,
    StoreApp,
    Unknown,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Override {
    #[default]
    Auto,
    ForceOn,
    ForceOff,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Inactive,
    Active,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    ExclusiveFullscreen,
    WindowRule,
    ForegroundNotFullscreen,
    Notification(NotificationState),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    ManualOverride,
    Stable(Signal),
    Debouncing(Signal),
    RateLimited(Signal),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Decision {
    pub state: State,
    pub reason: Reason,
}

#[derive(Clone, Copy, Debug)]
pub struct Input {
    pub notification: NotificationState,
    /// Whether an eligible external foreground window covers its monitor.
    pub foreground_fullscreen: bool,
    pub window_match: bool,
    pub override_mode: Override,
    /// Monotonic time since an arbitrary origin shared by all samples.
    pub now: Duration,
}

#[derive(Debug, Default)]
pub struct GameMode {
    state: State,
    candidate_since: Option<Duration>,
    last_sample: Option<Duration>,
    last_transition: Option<Duration>,
}

impl GameMode {
    /// Discard the pending transition on an explicit observation interruption, such as sleep.
    pub fn reset_observations(&mut self) {
        self.candidate_since = None;
    }

    pub fn evaluate(&mut self, input: Input) -> Decision {
        let now = input.now;
        if let Some(previous) = self.last_sample.replace(now) {
            match now.checked_sub(previous) {
                None => {
                    self.reset_observations();
                    self.last_transition = self.last_transition.map(|_| now);
                }
                Some(gap) if gap > MAX_SAMPLE_GAP => self.reset_observations(),
                Some(_) => {}
            }
        }

        let forced = match input.override_mode {
            Override::Auto => None,
            Override::ForceOn => Some(State::Active),
            Override::ForceOff => Some(State::Inactive),
        };
        if let Some(state) = forced {
            self.transition(state, now);
            return self.decision(Reason::ManualOverride);
        }

        let signal = match input.notification {
            _ if input.window_match => Signal::WindowRule,
            NotificationState::ExclusiveD3dFullscreen if input.foreground_fullscreen => {
                Signal::ExclusiveFullscreen
            }
            NotificationState::ExclusiveD3dFullscreen => Signal::ForegroundNotFullscreen,
            notification => Signal::Notification(notification),
        };
        let (target, delay) = if matches!(signal, Signal::WindowRule | Signal::ExclusiveFullscreen)
        {
            (State::Active, ENTER_DELAY)
        } else {
            (State::Inactive, EXIT_DELAY)
        };

        if self.state == target {
            self.reset_observations();
            return self.decision(Reason::Stable(signal));
        }

        let since = *self.candidate_since.get_or_insert(now);
        if now.saturating_sub(since) < delay {
            return self.decision(Reason::Debouncing(signal));
        }
        if self
            .last_transition
            .is_some_and(|last| now.saturating_sub(last) < MIN_TRANSITION_INTERVAL)
        {
            return self.decision(Reason::RateLimited(signal));
        }
        self.transition(target, now);
        self.decision(Reason::Stable(signal))
    }

    fn transition(&mut self, state: State, now: Duration) {
        self.reset_observations();
        if self.state != state {
            self.state = state;
            self.last_transition = Some(now);
        }
    }

    fn decision(&self, reason: Reason) -> Decision {
        Decision {
            state: self.state,
            reason,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn evaluate(
        mode: &mut GameMode,
        now_ms: u64,
        notification: NotificationState,
        foreground_fullscreen: bool,
        override_mode: Override,
    ) -> Decision {
        mode.evaluate(Input {
            notification,
            foreground_fullscreen,
            window_match: false,
            override_mode,
            now: Duration::from_millis(now_ms),
        })
    }

    fn auto(mode: &mut GameMode, now_ms: u64, fullscreen: bool) -> Decision {
        evaluate(
            mode,
            now_ms,
            if fullscreen {
                NotificationState::ExclusiveD3dFullscreen
            } else {
                NotificationState::Normal
            },
            fullscreen,
            Override::Auto,
        )
    }

    #[test]
    fn manual_toggle_can_cancel_a_deferred_entry() {
        assert_eq!(manual_toggle(false, true), Override::ForceOff);
        assert_eq!(manual_toggle(false, false), Override::ForceOn);
        assert_eq!(manual_toggle(true, false), Override::ForceOff);
        assert_eq!(GameHotkey::parse("ctrl_space"), None);
        for key in [
            GameHotkey::Off,
            GameHotkey::CtrlShiftG,
            GameHotkey::CtrlAltG,
        ] {
            assert_eq!(GameHotkey::parse(key.key()), Some(key));
        }
    }

    #[test]
    fn flags_override_local_preferences_and_safe_mode_wins() {
        assert_eq!(session_trigger(false, false, false, false, true), None);
        assert_eq!(session_trigger(false, false, false, true, true), Some(true));
        assert_eq!(session_trigger(false, true, false, true, true), Some(false));
        assert_eq!(session_trigger(false, true, true, false, false), Some(true));
        assert_eq!(session_trigger(true, true, true, true, true), None);
    }

    #[test]
    fn exclusive_game_requires_one_second_and_crash_requires_two_seconds_to_exit() {
        let mut mode = GameMode::default();
        assert_eq!(
            auto(&mut mode, 0, true),
            Decision {
                state: State::Inactive,
                reason: Reason::Debouncing(Signal::ExclusiveFullscreen),
            }
        );
        assert_eq!(auto(&mut mode, 999, true).state, State::Inactive);
        assert_eq!(
            auto(&mut mode, 1_000, true),
            Decision {
                state: State::Active,
                reason: Reason::Stable(Signal::ExclusiveFullscreen),
            }
        );
        assert_eq!(auto(&mut mode, 1_100, false).state, State::Active);
        assert_eq!(auto(&mut mode, 3_099, false).state, State::Active);
        assert_eq!(auto(&mut mode, 3_100, false).state, State::Inactive);
    }

    #[test]
    fn quick_alt_tab_resets_pending_changes_in_both_directions() {
        let mut mode = GameMode::default();
        for (ms, fullscreen) in [(0, true), (600, false), (700, true), (1_699, true)] {
            assert_eq!(auto(&mut mode, ms, fullscreen).state, State::Inactive);
        }
        assert_eq!(auto(&mut mode, 1_700, true).state, State::Active);
        for (ms, fullscreen) in [
            (1_800, false),
            (2_300, true),
            (2_400, false),
            (3_000, true),
            (3_100, false),
            (5_099, false),
        ] {
            assert_eq!(auto(&mut mode, ms, fullscreen).state, State::Active);
        }
        assert_eq!(auto(&mut mode, 5_100, false).state, State::Inactive);
    }

    #[test]
    fn browser_f11_and_other_shell_states_do_not_enter() {
        for notification in [
            NotificationState::Normal,
            NotificationState::Busy,
            NotificationState::Presentation,
            NotificationState::NotPresent,
            NotificationState::QuietTime,
            NotificationState::StoreApp,
            NotificationState::Unknown,
        ] {
            let mut mode = GameMode::default();
            for ms in [0, 1_000, 2_000] {
                assert_eq!(
                    evaluate(&mut mode, ms, notification, true, Override::Auto),
                    Decision {
                        state: State::Inactive,
                        reason: Reason::Stable(Signal::Notification(notification)),
                    }
                );
            }
        }
    }

    #[test]
    fn exclusive_status_without_fullscreen_foreground_is_insufficient() {
        let mut mode = GameMode::default();
        assert_eq!(
            evaluate(
                &mut mode,
                0,
                NotificationState::ExclusiveD3dFullscreen,
                false,
                Override::Auto,
            ),
            Decision {
                state: State::Inactive,
                reason: Reason::Stable(Signal::ForegroundNotFullscreen),
            }
        );
    }

    #[test]
    fn manual_overrides_apply_immediately_and_auto_debounces_afterwards() {
        let mut mode = GameMode::default();
        for (ms, override_mode, expected) in [
            (10, Override::ForceOn, State::Active),
            (20, Override::ForceOff, State::Inactive),
            (30, Override::ForceOn, State::Active),
        ] {
            assert_eq!(
                evaluate(
                    &mut mode,
                    ms,
                    NotificationState::Normal,
                    false,
                    override_mode
                ),
                Decision {
                    state: expected,
                    reason: Reason::ManualOverride
                }
            );
        }
        assert_eq!(auto(&mut mode, 40, false).state, State::Active);
        assert_eq!(auto(&mut mode, 2_039, false).state, State::Active);
        assert_eq!(auto(&mut mode, 2_040, false).state, State::Inactive);
    }

    #[test]
    fn automatic_reentry_is_rate_limited_after_exit() {
        let mut mode = GameMode::default();
        auto(&mut mode, 0, true);
        auto(&mut mode, 1_000, true);
        auto(&mut mode, 1_001, false);
        assert_eq!(auto(&mut mode, 3_001, false).state, State::Inactive);
        auto(&mut mode, 3_002, true);
        assert_eq!(
            auto(&mut mode, 4_002, true),
            Decision {
                state: State::Inactive,
                reason: Reason::RateLimited(Signal::ExclusiveFullscreen),
            }
        );
        assert_eq!(auto(&mut mode, 5_001, true).state, State::Active);
    }

    #[test]
    fn clock_rewind_and_long_gap_restart_debounce() {
        let mut mode = GameMode::default();
        auto(&mut mode, 1_000, true);
        auto(&mut mode, 1_999, true);
        assert_eq!(auto(&mut mode, 200, true).state, State::Inactive);
        assert_eq!(auto(&mut mode, 1_199, true).state, State::Inactive);
        assert_eq!(auto(&mut mode, 1_200, true).state, State::Active);

        auto(&mut mode, 1_300, false);
        assert_eq!(auto(&mut mode, 60_000, false).state, State::Active);
        assert_eq!(auto(&mut mode, 61_999, false).state, State::Active);
        assert_eq!(auto(&mut mode, 62_000, false).state, State::Inactive);
    }

    #[test]
    fn explicit_resume_discards_pending_transition() {
        let mut mode = GameMode::default();
        auto(&mut mode, 0, true);
        mode.reset_observations();
        assert_eq!(auto(&mut mode, 1_000, true).state, State::Inactive);
        assert_eq!(auto(&mut mode, 2_000, true).state, State::Active);
    }
    #[test]
    fn borderless_rule_uses_entry_and_exit_delays() {
        let mut mode = GameMode::default();
        let mut sample = |ms, window_match| {
            mode.evaluate(Input {
                notification: NotificationState::Normal,
                foreground_fullscreen: false,
                window_match,
                override_mode: Override::Auto,
                now: Duration::from_millis(ms),
            })
        };
        assert_eq!(sample(0, true).state, State::Inactive);
        assert_eq!(sample(999, true).state, State::Inactive);
        assert_eq!(
            sample(1000, true).reason,
            Reason::Stable(Signal::WindowRule)
        );
        assert_eq!(sample(1100, false).state, State::Active);
        assert_eq!(sample(3100, false).state, State::Inactive);
    }
}
