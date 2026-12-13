use nacre_core::gamemode::Decision;
use std::cell::Cell;

const SESSION_LIMIT: u16 = 200;
// All controller callbacks, including late registrations, run on the main UI thread.
thread_local! { static REMAINING:Cell<u16>=const{Cell::new(0)}; }

pub fn configure(enabled: bool) {
    REMAINING.set(if enabled { SESSION_LIMIT } else { 0 });
}
pub(super) fn line(detail: impl FnOnce() -> String) {
    if let Some(count) = REMAINING.get().checked_sub(1) {
        REMAINING.set(count);
        nacre_platform::log::line("game-debug", &detail());
    }
}

fn quoted(value: &str) -> String {
    let mut out = String::from("\"");
    for c in value.chars().take(128) {
        match c {
            '"' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            c if c.is_control()
                || matches!(c,'\u{061c}'|'\u{200e}'|'\u{200f}'|'\u{2028}'..='\u{202e}'|'\u{2066}'..='\u{2069}') =>
            {
                out.extend(c.escape_unicode())
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

pub(super) fn transition(d: Decision, observed: Option<&(String, String)>) {
    line(|| {
        let mut event = format!("state={:?} reason={:?}", d.state, d.reason);
        if let Some((class, title)) = observed {
            event.push_str(&format!(" class={} title={}", quoted(class), quoted(title)));
        }
        event
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounds_session_and_escapes_untrusted_window_text() {
        assert_eq!(quoted("猫\\\"\n\u{202e}"), "\"猫\\\\\\\"\\u{a}\\u{202e}\"");
        let mut count = 0;
        configure(false);
        line(|| panic!());
        configure(true);
        for _ in 0..250 {
            line(|| {
                count += 1;
                String::new()
            });
        }
        assert_eq!(count, 200);
    }
}
