/// Platform-neutral metadata used to choose a user-facing top-level app window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowCandidate {
    pub hwnd: isize,
    pub pid: u32,
    pub class_name: String,
    pub title: String,
    pub width: i32,
    pub height: i32,
    pub owner: isize,
    pub top_level: bool,
    pub tool_window: bool,
    pub message_only: bool,
    pub visible: bool,
    pub minimized: bool,
    pub cloaked: bool,
    pub offscreen: bool,
}

fn is_helper_class(class_name: &str) -> bool {
    let class = class_name.to_ascii_lowercase();
    [
        "ime",
        "default ime",
        "msctfime ui",
        "cicerouiwndframe",
        "tooltips_class32",
        "#32768",
        "combolbox",
        "ddeml_event",
        "applicationframeinputsinkwindow",
        "inputsitewindowclass",
    ]
    .iter()
    .any(|helper| class == *helper || class.starts_with(&format!("{helper}_")))
        || class.starts_with("msctfime")
        || class.starts_with("cicerouiwndframe")
}

fn eligible(candidate: &WindowCandidate) -> bool {
    candidate.top_level
        && candidate.owner == 0
        && !candidate.tool_window
        && !candidate.message_only
        && !candidate.cloaked
        && !candidate.offscreen
        && !is_helper_class(&candidate.class_name)
        && !candidate.title.trim().is_empty()
        && candidate.width >= 80
        && candidate.height >= 60
}

fn score(candidate: &WindowCandidate) -> i64 {
    let area = i64::from(candidate.width) * i64::from(candidate.height);
    i64::from(candidate.visible) * 20
        + i64::from(!candidate.minimized) * 10
        + (area / 100_000).min(20)
        + (candidate.title.chars().count().min(40) as i64 / 10)
}

/// Selects the best app window independent of Win32. Hidden and minimized windows remain eligible.
/// Equal scores use ascending PID and HWND, so selection is stable across calls.
pub fn select_window(candidates: &[WindowCandidate]) -> Option<&WindowCandidate> {
    candidates
        .iter()
        .filter(|candidate| eligible(candidate))
        .min_by(|a, b| {
            score(b)
                .cmp(&score(a))
                .then_with(|| a.pid.cmp(&b.pid))
                .then_with(|| a.hwnd.cmp(&b.hwnd))
        })
}

/// Selects only HWNDs owned by the supplied process set, even if another PID has the same executable.
pub fn select_window_for_pids<'a>(candidates: &'a [WindowCandidate], pids: &[u32]) -> Option<&'a WindowCandidate> {
    let owned: Vec<&WindowCandidate> = candidates
        .iter()
        .filter(|candidate| pids.contains(&candidate.pid))
        .collect();
    owned
        .into_iter()
        .filter(|candidate| eligible(candidate))
        .min_by(|a, b| {
            score(b)
                .cmp(&score(a))
                .then_with(|| a.pid.cmp(&b.pid))
                .then_with(|| a.hwnd.cmp(&b.hwnd))
        })
}

/// Descendant enumeration is needed only if target PIDs have no eligible window.
pub fn should_search_descendants(target_candidates: &[WindowCandidate]) -> bool {
    select_window(target_candidates).is_none()
}

/// A launch fallback is allowed only when verification failed and it has not run yet.
pub fn fallback_needed(visible_window_found: bool, fallback_already_used: bool) -> bool {
    !visible_window_found && !fallback_already_used
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(hwnd: isize, pid: u32, class_name: &str, title: &str) -> WindowCandidate {
        WindowCandidate {
            hwnd,
            pid,
            class_name: class_name.into(),
            title: title.into(),
            width: 800,
            height: 600,
            owner: 0,
            top_level: true,
            tool_window: false,
            message_only: false,
            visible: false,
            minimized: false,
            cloaked: false,
            offscreen: false,
        }
    }

    #[test]
    fn rejects_zero_sized_helper_and_ime_windows() {
        let mut zero = candidate(1, 7, "AppWindow", "App");
        zero.width = 0;
        zero.height = 0;
        let ime = candidate(2, 7, "IME", "Input Method");
        let helper = candidate(3, 7, "CiceroUIWndFrame", "Text Services");
        assert!(select_window(&[zero, ime, helper]).is_none());
    }

    #[test]
    fn accepts_hidden_titled_window_and_minimized_window() {
        let hidden = candidate(10, 3, "CustomFrame", "Hidden application");
        let mut minimized = candidate(11, 3, "MainWindow", "Minimized app");
        minimized.minimized = true;
        assert_eq!(select_window(std::slice::from_ref(&hidden)), Some(&hidden));
        assert_eq!(
            select_window(std::slice::from_ref(&minimized)),
            Some(&minimized)
        );
    }

    #[test]
    fn picks_highest_score_then_deterministic_pid_and_hwnd() {
        let mut hidden = candidate(20, 5, "Main", "Application");
        let mut visible = candidate(21, 8, "Main", "Application");
        visible.visible = true;
        assert_eq!(
            select_window(&[hidden.clone(), visible.clone()]),
            Some(&visible)
        );
        hidden.pid = 4;
        visible.visible = false;
        let same_score = candidate(19, 6, "Main", "Application");
        assert_eq!(
            select_window(&[same_score.clone(), hidden.clone()]),
            Some(&hidden)
        );
        assert_eq!(
            select_window(&[
                candidate(30, 5, "Main", "App"),
                candidate(29, 5, "Main", "App")
            ])
            .unwrap()
            .hwnd,
            29
        );
    }

    #[test]
    fn pid_selection_ignores_another_process_with_the_same_executable() {
        let target = candidate(10, 42, "Main", "Target app");
        let mut unrelated = candidate(11, 84, "Main", "Other instance");
        unrelated.visible = true;
        assert_eq!(select_window_for_pids(&[target.clone(), unrelated], &[42]), Some(&target));
        assert!(select_window_for_pids(&[target], &[99]).is_none());
    }

    #[test]
    fn descendants_are_searched_only_when_target_candidates_are_missing() {
        let target = candidate(10, 42, "Main", "Target app");
        let mut helper = candidate(11, 42, "IME", "Input");
        helper.visible = true;
        assert!(!should_search_descendants(std::slice::from_ref(&target)));
        assert!(should_search_descendants(std::slice::from_ref(&helper)));
        assert!(should_search_descendants(&[]));
    }

    #[test]
    fn rejects_owned_tool_offscreen_and_invalid_top_level_windows() {
        let mut owned = candidate(1, 1, "Main", "App");
        owned.owner = 2;
        let mut tool = candidate(2, 1, "Main", "App");
        tool.tool_window = true;
        let mut offscreen = candidate(3, 1, "Main", "App");
        offscreen.offscreen = true;
        let mut child = candidate(4, 1, "Main", "App");
        child.top_level = false;
        let mut message = candidate(5, 1, "Main", "App");
        message.message_only = true;
        assert!(select_window(&[owned, tool, offscreen, child, message]).is_none());
    }

    #[test]
    fn fallback_is_limited_to_one_failed_verification() {
        assert!(fallback_needed(false, false));
        assert!(!fallback_needed(true, false));
        assert!(!fallback_needed(false, true));
    }
}
