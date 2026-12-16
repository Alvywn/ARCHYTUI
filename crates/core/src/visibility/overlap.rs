use crate::monitor::MonitorRect;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Overlap {
    pub overlapped: bool,
    pub fullscreen: bool,
}

/// All rectangles use virtual-desktop pixels. A candidate belongs to the
/// monitor containing its centre; the caller can try the next window otherwise.
pub fn evaluate_frame(
    frame: MonitorRect,
    monitor: MonitorRect,
    bar: (i32, i32, i32, i32),
    zoomed: bool,
    caption: bool,
) -> Option<Overlap> {
    let midpoint = |a: i32, b: i32| ((i64::from(a) + i64::from(b)) / 2) as i32;
    if !monitor.contains((
        midpoint(frame.left, frame.right),
        midpoint(frame.top, frame.bottom),
    )) {
        return None;
    }
    let fullscreen = frame.left <= monitor.left
        && frame.top <= monitor.top
        && frame.right >= monitor.right
        && frame.bottom >= monitor.bottom
        && !(zoomed && caption);
    let intersects =
        frame.bottom > bar.1 && frame.top < bar.3 && frame.right > bar.0 && frame.left < bar.2;
    Some(Overlap {
        overlapped: fullscreen || zoomed || intersects,
        fullscreen,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEFT: MonitorRect = MonitorRect {
        left: -1920,
        top: 0,
        right: 0,
        bottom: 1080,
    };
    const RIGHT: MonitorRect = MonitorRect {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    };

    #[test]
    fn following_cursor_switches_the_decks_overlap_to_the_new_monitor() {
        let frame = MonitorRect {
            top: 32,
            bottom: 1060,
            ..LEFT
        };
        assert_eq!(
            evaluate_frame(frame, LEFT, (-1200, 1024, -720, 1080), false, false),
            Some(Overlap {
                overlapped: true,
                fullscreen: false
            })
        );
        assert_eq!(
            evaluate_frame(frame, RIGHT, (720, 1024, 1200, 1080), false, false),
            None
        );
        assert_eq!(
            evaluate_frame(RIGHT, RIGHT, (720, 1024, 1200, 1080), false, false),
            Some(Overlap {
                overlapped: true,
                fullscreen: true
            })
        );
    }

    #[test]
    fn custom_frame_uses_actual_intersection_and_captioned_max_is_not_fullscreen() {
        let frame = MonitorRect {
            top: 32,
            bottom: 1040,
            ..RIGHT
        };
        assert_eq!(
            evaluate_frame(frame, RIGHT, (0, 0, 1920, 32), false, false),
            Some(Overlap::default())
        );
        assert_eq!(
            evaluate_frame(frame, RIGHT, (0, 0, 1920, 40), false, false),
            Some(Overlap {
                overlapped: true,
                fullscreen: false
            })
        );
        assert_eq!(
            evaluate_frame(RIGHT, RIGHT, (0, 0, 1920, 32), true, true),
            Some(Overlap {
                overlapped: true,
                fullscreen: false
            })
        );
    }
}
