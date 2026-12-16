//! Timing thresholds shared by the optional UI diagnostics.
pub const HEARTBEAT_MS: u64 = 100;
pub const SLOW_HANDLER_MS: u64 = 40;
pub const LATE_DECISION_MS: u64 = 400;

/// Windows message and accessibility timestamps use wrapping millisecond ticks.
pub fn age_ms(now: u32, event: u32) -> u64 {
    u64::from(now.wrapping_sub(event))
}

/// A superseding event closes the observation interval even if it was short.
pub fn missing_geometry(evaluated: bool, reported: bool, age: u64, superseded: bool) -> bool {
    !evaluated && !reported && (superseded || age > LATE_DECISION_MS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_geometry_requires_an_unanswered_event() {
        assert!(!missing_geometry(false, false, 400, false));
        assert!(missing_geometry(false, false, 401, false));
        assert!(missing_geometry(false, false, 60, true));
        assert!(!missing_geometry(true, false, 401, true));
        assert!(!missing_geometry(false, true, 401, true));
    }

    #[test]
    fn event_age_crosses_tick_rollover() {
        assert_eq!(age_ms(5, u32::MAX - 4), 10);
        assert_eq!(age_ms(100, 100), 0);
    }
}
