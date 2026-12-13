use nacre_core::bundle::{self, SettingsFiles};
use nacre_platform::{log, pick};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    MessageBoxW, IDYES, MB_DEFBUTTON2, MB_ICONERROR, MB_ICONINFORMATION, MB_ICONWARNING, MB_OK,
    MB_YESNO, MESSAGEBOX_RESULT, MESSAGEBOX_STYLE,
};

fn message(owner: HWND, title: &str, body: &str, flags: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    let title = HSTRING::from(title);
    let body = HSTRING::from(body);
    // SAFETY: Both HSTRING buffers live through the synchronous MessageBoxW call and owner is the live Settings window.
    unsafe {
        MessageBoxW(
            Some(owner),
            PCWSTR(body.as_ptr()),
            PCWSTR(title.as_ptr()),
            flags,
        )
    }
}

fn config_file(name: &str) -> PathBuf {
    crate::paths::config_dir().join(name)
}

fn read_optional(name: &str) -> String {
    fs::read_to_string(config_file(name)).unwrap_or_default()
}

fn export_files() -> std::io::Result<SettingsFiles> {
    let pins = crate::dock::pins::load(&config_file("pins.txt"))
        .into_iter()
        .map(|pin| format!("{}\t{}", pin.path, pin.name))
        .collect::<Vec<_>>()
        .join("\n");
    let tiles = crate::desktop_tiles::read()?;
    let tiles = if tiles.is_empty() {
        None
    } else {
        Some(nacre_core::tiles::serialize(&tiles).map_err(|_| std::io::ErrorKind::InvalidData)?)
    };
    Ok(SettingsFiles {
        tiles,
        cc_layout: read_optional("cc_layout.txt"),
        widgets: read_optional("widgets.txt"),
        actions: read_optional("actions.txt"),
        pins,
    })
}

pub fn export(owner: HWND) {
    let Ok(files) = export_files() else {
        message(
            owner,
            "ARCHYT",
            crate::prefs::tr("Berkas ubin tidak dapat dibaca atau disimpan."),
            MB_OK | MB_ICONERROR,
        );
        return;
    };
    if files.tiles.is_some()
        && message(
            owner,
            "ARCHYT",
            crate::prefs::tr("Ekspor ubin dapat memuat path lokal dan nama pengguna. Lanjutkan?"),
            MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
        ) != IDYES
    {
        return;
    }
    let bytes = match bundle::encode_settings_bundle(&crate::prefs::get(), files) {
        Ok(bytes) => bytes,
        Err(e) => {
            let text = crate::prefs::tr("Ekspor gagal: {error}").replace("{error}", &e.to_string());
            message(owner, "ARCHYT", &text, MB_OK | MB_ICONERROR);
            return;
        }
    };
    let Some(path) = pick::save_file(
        crate::prefs::tr("Ekspor setelan ARCHYT"),
        "ARCHYT-Settings.archyt",
        "archyt",
        &[("ARCHYT settings", "*.archyt")],
    ) else {
        return;
    };
    let target = PathBuf::from(path);
    let temp = target.with_extension("archyt-export-tmp");
    let result = (|| -> std::io::Result<()> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        if target.exists() {
            fs::remove_file(&target)?;
        }
        fs::rename(&temp, &target)
    })();
    if let Err(e) = result {
        let _ = fs::remove_file(&temp);
        log::line("settings-bundle", &format!("ekspor gagal: {e}"));
        let text = crate::prefs::tr("File ekspor gagal disimpan: {error}")
            .replace("{error}", &e.to_string());
        message(owner, "ARCHYT", &text, MB_OK | MB_ICONERROR);
    } else {
        message(
            owner,
            "ARCHYT",
            crate::prefs::tr("Setelan berhasil diekspor."),
            MB_OK | MB_ICONINFORMATION,
        );
    }
}

fn stage_file(target: &Path, contents: &[u8], staged: &mut Vec<PathBuf>) -> std::io::Result<()> {
    let temp = target.with_extension("archyt-import-tmp");
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)?;
    file.write_all(contents)?;
    file.sync_all()?;
    staged.push(temp);
    Ok(())
}

pub(crate) fn apply_files(
    files: &std::collections::BTreeMap<String, String>,
) -> std::io::Result<()> {
    let dir = crate::paths::config_dir();
    fs::create_dir_all(&dir)?;
    let mut staged = Vec::new();
    let mut changes = Vec::new();
    for (name, contents) in files {
        let target = dir.join(name);
        if target.parent() != Some(dir.as_path()) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "invalid settings file name",
            ));
        }
        if let Err(e) = stage_file(&target, contents.as_bytes(), &mut staged) {
            for path in staged {
                let _ = fs::remove_file(path);
            }
            return Err(e);
        }
        let backup = target.with_extension(format!(
            "{}.bak",
            target.extension().and_then(|s| s.to_str()).unwrap_or("cfg")
        ));
        let rollback = target.with_extension("archyt-rollback-tmp");
        changes.push((target, staged.last().cloned().unwrap(), backup, rollback));
    }

    // Preserve recovery copies before replacing any live file.
    for (target, _, backup, _) in &changes {
        if target.exists() {
            if let Err(e) = fs::copy(target, backup) {
                for path in &staged {
                    let _ = fs::remove_file(path);
                }
                return Err(e);
            }
        }
    }

    for (applied, (target, temp, _, rollback)) in changes.iter().enumerate() {
        if target.exists() {
            if let Err(e) = fs::rename(target, rollback) {
                restore_changes(&changes, applied);
                for path in &staged {
                    let _ = fs::remove_file(path);
                }
                return Err(e);
            }
        }
        if let Err(e) = fs::rename(temp, target) {
            if rollback.exists() {
                let _ = fs::rename(rollback, target);
            }
            restore_changes(&changes, applied);
            for path in &staged {
                let _ = fs::remove_file(path);
            }
            return Err(e);
        }
    }
    for (_, _, _, rollback) in changes {
        let _ = fs::remove_file(rollback);
    }
    Ok(())
}

fn restore_changes(changes: &[(PathBuf, PathBuf, PathBuf, PathBuf)], applied: usize) {
    for (target, _, _, rollback) in changes.iter().take(applied).rev() {
        let _ = fs::remove_file(target);
        if rollback.exists() {
            let _ = fs::rename(rollback, target);
        }
    }
}

pub fn import(owner: HWND) {
    let Some(path) = pick::open_file(
        crate::prefs::tr("Impor setelan ARCHYT"),
        &[("ARCHYT settings", "*.archyt")],
    ) else {
        return;
    };
    let bytes = match crate::bundle_io::read_file(path) {
        Ok(bytes) => bytes,
        Err(e) => {
            let text = crate::prefs::tr("File tidak dapat dibaca: {error}")
                .replace("{error}", &e.to_string());
            message(owner, "ARCHYT", &text, MB_OK | MB_ICONERROR);
            return;
        }
    };
    let plan = match bundle::parse_bundle(&bytes)
        .and_then(|bundle| bundle::plan_settings_import(&bundle, &crate::prefs::get()))
    {
        Ok(plan) => plan,
        Err(e) => {
            let text = crate::prefs::tr("File setelan ditolak: {error}")
                .replace("{error}", &e.to_string());
            message(owner, "ARCHYT", &text, MB_OK | MB_ICONERROR);
            return;
        }
    };
    if plan.program_paths > 0 {
        let body = crate::prefs::tr("File ini berisi {count} path program untuk daftar Rail. Path ini dapat membuka aplikasi ketika dipilih. Impor path tersebut?").replace("{count}", &plan.program_paths.to_string());
        if message(
            owner,
            crate::prefs::tr("Konfirmasi path program"),
            &body,
            MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
        ) != IDYES
        {
            return;
        }
    }
    let body = crate::prefs::tr("Impor ini akan mengubah {count} setelan serta file layout dan daftar Rail. Setiap file yang ada akan dicadangkan sebagai *.bak. Fitur jaringan dan privasi tetap mengikuti nilai di perangkat ini. Lanjutkan?").replace("{count}", &plan.changed_settings.to_string());
    let body = if plan.files.contains_key("tiles.txt") {
        format!("{}\n\n{}",body,crate::prefs::tr("Ubin desktop lokal akan diganti. Setiap aplikasi impor memerlukan konfirmasi pertama."))
    } else {
        body
    };
    if message(
        owner,
        crate::prefs::tr("Pratinjau impor ARCHYT"),
        &body,
        MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
    ) != IDYES
    {
        return;
    }
    if let Err(e) = apply_files(&plan.files) {
        log::line("settings-bundle", &format!("impor gagal: {e}"));
        let text = crate::prefs::tr("Impor gagal dan perubahan dibatalkan: {error}")
            .replace("{error}", &e.to_string());
        message(owner, "ARCHYT", &text, MB_OK | MB_ICONERROR);
        return;
    }
    crate::prefs::replace_imported(plan.settings);
    if plan.files.contains_key("tiles.txt") {
        crate::desktop_tiles::reload_imported();
    }
    message(
        owner,
        "ARCHYT",
        crate::prefs::tr(
            "Setelan diimpor. Mulai ulang ARCHYT untuk menerapkan layout dan daftar Rail.",
        ),
        MB_OK | MB_ICONINFORMATION,
    );
}
