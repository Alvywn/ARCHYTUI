use crate::monitor::MonitorRect;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowClass {
    Fullscreen,
    CaptionedMaximized,
    Maximized,
    CustomFrameMaximized,
    Overlapping,
    Other,
}

fn contains(outer: MonitorRect, inner: MonitorRect) -> bool {
    outer.is_valid()
        && inner.is_valid()
        && outer.left <= inner.left
        && outer.top <= inner.top
        && outer.right >= inner.right
        && outer.bottom >= inner.bottom
}

/// Diagnostic-only classification. It does not participate in visibility decisions.
pub fn classify_window(
    frame: MonitorRect,
    monitor: MonitorRect,
    work: MonitorRect,
    is_zoomed: bool,
    has_caption: bool,
    intersects_bar: bool,
) -> WindowClass {
    let covers_monitor = contains(frame, monitor);
    let captioned_maximized = is_zoomed && has_caption;
    if captioned_maximized {
        WindowClass::CaptionedMaximized
    } else if covers_monitor {
        WindowClass::Fullscreen
    } else if is_zoomed {
        WindowClass::Maximized
    } else if work != monitor && contains(frame, work) {
        WindowClass::CustomFrameMaximized
    } else if intersects_bar {
        WindowClass::Overlapping
    } else {
        WindowClass::Other
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MONITOR: MonitorRect = MonitorRect {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    };
    const WORK: MonitorRect = MonitorRect {
        left: 0,
        top: 40,
        right: 1920,
        bottom: 1040,
    };

    #[test]
    fn distinguishes_fullscreen_from_captioned_maximized() {
        assert_eq!(
            classify_window(MONITOR, MONITOR, WORK, false, false, false),
            WindowClass::Fullscreen
        );
        assert_eq!(
            classify_window(WORK, MONITOR, WORK, true, true, false),
            WindowClass::CaptionedMaximized
        );
    }

    #[test]
    fn identifies_custom_frame_covering_work_area_without_zoom_state() {
        assert_eq!(
            classify_window(WORK, MONITOR, WORK, false, false, false),
            WindowClass::CustomFrameMaximized
        );
    }

    #[test]
    fn keeps_zoomed_captionless_window_separate_from_fullscreen() {
        assert_eq!(
            classify_window(WORK, MONITOR, WORK, true, false, false),
            WindowClass::Maximized
        );
    }
}
