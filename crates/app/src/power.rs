#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Power {
    Sleep,
    Restart,
    Shutdown,
}

impl Power {
    pub(crate) fn hint(self) -> &'static str {
        crate::prefs::tr(match self {
            Self::Sleep => "Klik lagi untuk tidur",
            Self::Restart => "Klik lagi untuk mulai ulang",
            Self::Shutdown => "Klik lagi untuk mematikan",
        })
    }

    pub(crate) fn execute(self) {
        let (file, args) = match self {
            Self::Sleep => ("rundll32.exe", "powrprof.dll,SetSuspendState 0,1,0"),
            Self::Restart => ("shutdown.exe", "/r /t 0"),
            Self::Shutdown => ("shutdown.exe", "/s /t 0"),
        };
        nacre_platform::launch::run(file, args);
    }

    pub(crate) fn confirm(self, pending: &mut Option<Self>) -> bool {
        if *pending == Some(self) {
            *pending = None;
            return true;
        }
        *pending = Some(self);
        false
    }
}

#[cfg(test)]
mod tests {
    use super::Power::*;

    #[test]
    fn only_repeating_the_selected_action_confirms_it_once() {
        let mut pending = None;
        assert!(!Shutdown.confirm(&mut pending));
        assert!(!Sleep.confirm(&mut pending));
        assert!(!Restart.confirm(&mut pending));
        assert!(Restart.confirm(&mut pending));
        assert!(!Restart.confirm(&mut pending));
    }
}
