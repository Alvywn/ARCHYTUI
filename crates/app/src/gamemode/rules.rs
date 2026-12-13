use super::{is_active, CONTROLLER};
use crate::{desktop_tiles::dialog, prefs};
use nacre_core::gamemode::rules::{Rule, Rules, FILE_LIMIT, TITLE_LIMIT};
use std::{
    cell::Cell,
    fs,
    io::{self, Read, Write},
    time::{Duration, Instant},
};
use windows::{
    core::{w, HSTRING, PCWSTR},
    Win32::{Foundation::HWND, UI::WindowsAndMessaging::*},
};

pub const CAPTURE_TIMER: usize = 0x4761;
thread_local! {
    static ALLOWED:Cell<bool>=const{Cell::new(false)};
    static DEADLINE:Cell<Option<(HWND,Instant)>>=const{Cell::new(None)};
}

pub fn allow_capture(allowed: bool) {
    ALLOWED.set(allowed);
}

pub(super) fn load() -> io::Result<Rules> {
    let file = match fs::File::open(crate::paths::config_dir().join("game_windows.txt")) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Rules::default()),
        Err(e) => return Err(e),
    };
    let mut s = String::new();
    file.take((FILE_LIMIT + 1) as u64).read_to_string(&mut s)?;
    Rules::decode(&s).ok_or(io::ErrorKind::InvalidData.into())
}

fn save(rules: Rules) -> io::Result<()> {
    let dir = crate::paths::config_dir();
    fs::create_dir_all(&dir)?;
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let tmp = dir.join(format!("game_windows.{}.{nonce}.tmp", std::process::id()));
    let file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)?;
    let result = (|| {
        let mut file = file;
        file.write_all(rules.encode().as_bytes())?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp, dir.join("game_windows.txt"))
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result?;
    CONTROLLER.with(|slot| {
        if let Some(c) = slot.borrow_mut().as_mut() {
            c.rules = rules;
            c.mode.reset_observations();
        }
    });
    Ok(())
}

fn message(hwnd: HWND, text: &str, flags: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    let text = HSTRING::from(text);
    // SAFETY: Settings owns this UI-thread dialog and the UTF-16 buffer lives through the call.
    unsafe { MessageBoxW(Some(hwnd), PCWSTR(text.as_ptr()), w!("ARCHYT"), flags) }
}

pub fn button_label() -> String {
    if let Some((_, deadline)) = DEADLINE.get() {
        let seconds = deadline
            .saturating_duration_since(Instant::now())
            .as_millis()
            .div_ceil(1000);
        return format!("{} ({seconds} s)", prefs::tr("Pilih jendela game"));
    }
    prefs::tr("Tambahkan jendela aktif").into()
}

pub fn start(hwnd: HWND) {
    if !ALLOWED.get() || is_active() {
        message(
            hwnd,
            prefs::tr("Pengambilan jendela tidak tersedia."),
            MB_OK,
        );
        return;
    }
    if DEADLINE.get().is_some() {
        cancel(hwnd);
        return;
    }
    // SAFETY: Settings owns this timer ID. WM_NCDESTROY and completion both cancel it.
    if unsafe { SetTimer(Some(hwnd), CAPTURE_TIMER, 1000, None) } != 0 {
        DEADLINE.set(Some((hwnd, Instant::now() + Duration::from_secs(5))));
    } else {
        message(
            hwnd,
            prefs::tr("Pengambilan jendela tidak tersedia."),
            MB_OK,
        );
    }
}

pub(super) fn cancel_pending() {
    if let Some((hwnd, _)) = DEADLINE.get() {
        cancel(hwnd);
    }
}

pub fn cancel(hwnd: HWND) {
    if DEADLINE.get().is_some_and(|(owner, _)| owner == hwnd) {
        DEADLINE.set(None);
        // SAFETY: This timer was registered on the same Settings HWND.
        unsafe {
            let _ = KillTimer(Some(hwnd), CAPTURE_TIMER);
        }
    }
}

pub fn tick(hwnd: HWND) {
    let Some((owner, deadline)) = DEADLINE.get() else {
        return;
    };
    if owner != hwnd {
        return;
    }
    if is_active() {
        cancel(hwnd);
        return;
    }
    if Instant::now() < deadline {
        return;
    }
    cancel(hwnd);
    let Some((class, title)) = nacre_platform::gamemode::foreground_identity() else {
        message(
            hwnd,
            prefs::tr("Pilih jendela aplikasi lain dan coba lagi."),
            MB_OK,
        );
        return;
    };
    let initial: String = title.chars().take(TITLE_LIMIT).collect();
    let Some(fragment) = dialog::text(
        hwnd,
        "Judul mengandung (kosong untuk class saja)",
        &initial,
        TITLE_LIMIT,
        true,
    ) else {
        return;
    };
    let Some(rule) = Rule::new(&class, &fragment) else {
        message(hwnd, prefs::tr("Aturan jendela tidak valid."), MB_OK);
        return;
    };
    let summary = format!(
        "{}\n\nClass: {}\n{}: {}",
        prefs::tr("Simpan aturan jendela ini?"),
        rule.class(),
        prefs::tr("Judul mengandung"),
        if rule.title().is_empty() {
            prefs::tr("Semua judul")
        } else {
            rule.title()
        }
    );
    if message(hwnd, &summary, MB_YESNO | MB_DEFBUTTON2) != IDYES || is_active() {
        return;
    }
    let result = load().and_then(|mut rules| {
        if !rules.add(rule) {
            message(
                hwnd,
                prefs::tr("Aturan sudah ada atau batas 32 aturan tercapai."),
                MB_OK,
            );
            return Ok(());
        }
        save(rules)
    });
    if result.is_err() {
        message(
            hwnd,
            prefs::tr("Gagal membaca atau menyimpan aturan."),
            MB_OK,
        );
    }
}

pub fn remove(hwnd: HWND) {
    if !ALLOWED.get() || is_active() {
        return;
    }
    let Ok(mut rules) = load() else {
        message(
            hwnd,
            prefs::tr("Gagal membaca atau menyimpan aturan."),
            MB_OK,
        );
        return;
    };
    if rules.items().is_empty() {
        message(hwnd, prefs::tr("Belum ada aturan."), MB_OK);
        return;
    }
    let names: Vec<_> = rules
        .items()
        .iter()
        .map(|r| {
            format!(
                "{} · {}",
                r.class(),
                if r.title().is_empty() {
                    prefs::tr("Semua judul")
                } else {
                    r.title()
                }
            )
        })
        .collect();
    if let Some(index) = dialog::choose(
        hwnd,
        "Hapus aturan",
        names.iter().map(String::as_str).collect(),
    ) {
        if let Some(rule) = rules.items().get(index).cloned() {
            rules.remove(&rule);
            if save(rules).is_err() {
                message(
                    hwnd,
                    prefs::tr("Gagal membaca atau menyimpan aturan."),
                    MB_OK,
                );
            }
        }
    }
}
