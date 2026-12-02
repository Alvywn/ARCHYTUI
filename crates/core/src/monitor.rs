#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MonitorRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl MonitorRect {
    pub fn is_valid(self) -> bool {
        self.right > self.left && self.bottom > self.top
    }

    pub fn contains(self, point: (i32, i32)) -> bool {
        point.0 >= self.left && point.0 < self.right && point.1 >= self.top && point.1 < self.bottom
    }
}

/// Selects the monitor containing `point`, falling back to the primary and then the first entry.
pub fn select_for_point(monitors: &[(MonitorRect, bool)], point: (i32, i32)) -> Option<usize> {
    monitors
        .iter()
        .position(|(rect, _)| rect.is_valid() && rect.contains(point))
        .or_else(|| monitors.iter().position(|(_, primary)| *primary))
        .or_else(|| (!monitors.is_empty()).then_some(0))
}

/// Returns whether at least `min_visible` pixels in both dimensions remain on a monitor.
pub fn has_visible_area(window: MonitorRect, monitors: &[MonitorRect], min_visible: i32) -> bool {
    if !window.is_valid() {
        return false;
    }
    let min_visible = i64::from(min_visible.max(1));
    let window_w = i64::from(window.right) - i64::from(window.left);
    let window_h = i64::from(window.bottom) - i64::from(window.top);
    let required_w = min_visible.min(window_w);
    let required_h = min_visible.min(window_h);
    monitors.iter().any(|monitor| {
        if !monitor.is_valid() {
            return false;
        }
        let visible_w = (i64::from(window.right.min(monitor.right)) - i64::from(window.left.max(monitor.left))).max(0);
        let visible_h = (i64::from(window.bottom.min(monitor.bottom)) - i64::from(window.top.max(monitor.top))).max(0);
        visible_w >= required_w && visible_h >= required_h
    })
}

/// Clamps a window into a work area, shrinking it if it is larger than that area.
pub fn clamp_to_work_area(window: MonitorRect, work: MonitorRect) -> Option<MonitorRect> {
    if !window.is_valid() || !work.is_valid() {
        return None;
    }

    let work_left = i64::from(work.left);
    let work_top = i64::from(work.top);
    let work_right = i64::from(work.right);
    let work_bottom = i64::from(work.bottom);
    let width = (i64::from(window.right) - i64::from(window.left)).min(work_right - work_left);
    let height = (i64::from(window.bottom) - i64::from(window.top)).min(work_bottom - work_top);
    let left = i64::from(window.left).clamp(work_left, work_right - width);
    let top = i64::from(window.top).clamp(work_top, work_bottom - height);

    Some(MonitorRect {
        left: left as i32,
        top: top as i32,
        right: (left + width) as i32,
        bottom: (top + height) as i32,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const PRIMARY: MonitorRect = MonitorRect {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    };
    const LEFT: MonitorRect = MonitorRect {
        left: -1280,
        top: 0,
        right: 0,
        bottom: 1024,
    };

    #[test]
    fn selects_monitor_with_signed_coordinates() {
        let monitors = [(PRIMARY, true), (LEFT, false)];
        assert_eq!(select_for_point(&monitors, (-500, 300)), Some(1));
        assert_eq!(select_for_point(&monitors, (1920, 300)), Some(0));
    }

    #[test]
    fn falls_back_to_primary_then_first_monitor() {
        let monitors = [(LEFT, false), (PRIMARY, true)];
        assert_eq!(select_for_point(&monitors, (9000, 9000)), Some(1));
        assert_eq!(select_for_point(&[(LEFT, false)], (9000, 9000)), Some(0));
        assert_eq!(select_for_point(&[], (9000, 9000)), None);
    }

    #[test]
    fn detects_windows_that_are_effectively_offscreen() {
        let right = MonitorRect { left: 0, top: 0, right: 1920, bottom: 1080 };
        let sliver = MonitorRect { left: -470, top: 100, right: -400, bottom: 180 };
        let mostly_offscreen = MonitorRect { left: -450, top: 100, right: 50, bottom: 600 };
        assert!(!has_visible_area(sliver, &[right], 48));
        assert!(has_visible_area(mostly_offscreen, &[right], 48));
        assert!(!has_visible_area(mostly_offscreen, &[], 48));
    }

    #[test]
    fn clamps_window_and_keeps_negative_monitor_coordinates() {
        let work = MonitorRect {
            left: -1280,
            top: 30,
            right: 0,
            bottom: 1024,
        };
        let window = MonitorRect {
            left: -1500,
            top: -100,
            right: -900,
            bottom: 500,
        };
        assert_eq!(
            clamp_to_work_area(window, work),
            Some(MonitorRect {
                left: -1280,
                top: 30,
                right: -680,
                bottom: 630
            })
        );
    }

    #[test]
    fn shrinks_oversized_window_and_rejects_invalid_rectangles() {
        let work = MonitorRect {
            left: 10,
            top: 20,
            right: 110,
            bottom: 70,
        };
        assert_eq!(
            clamp_to_work_area(
                MonitorRect {
                    left: -5,
                    top: -5,
                    right: 500,
                    bottom: 500
                },
                work
            ),
            Some(work)
        );
        assert_eq!(clamp_to_work_area(MonitorRect::default(), work), None);
        assert_eq!(clamp_to_work_area(work, MonitorRect::default()), None);
    }
}
