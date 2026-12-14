use nacre_core::bundle::{self, BundleError, IconAsset};
use nacre_platform::{log, pick, wic};
use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    MessageBoxW, IDYES, MB_DEFBUTTON2, MB_ICONERROR, MB_ICONINFORMATION, MB_ICONWARNING, MB_OK,
    MB_YESNO, MESSAGEBOX_RESULT, MESSAGEBOX_STYLE,
};

fn message(owner: HWND, title: &str, body: &str, flags: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    let title = HSTRING::from(title);
    let body = HSTRING::from(body);
    // SAFETY: Both HSTRING buffers remain alive through the synchronous call and owner is the Settings window.
    unsafe {
        MessageBoxW(
            Some(owner),
            PCWSTR(body.as_ptr()),
            PCWSTR(title.as_ptr()),
            flags,
        )
    }
}

fn text_error(key: &'static str, error: impl ToString) -> String {
    crate::prefs::tr(key).replace("{error}", &error.to_string())
}

fn save_to_dialog(owner: HWND, bytes: &[u8], name: &str) {
    let Some(path) = pick::save_file(
        crate::prefs::tr("Ekspor berkas ARCHYT"),
        name,
        "archyt",
        &[("ARCHYT bundle", "*.archyt")],
    ) else {
        return;
    };
    if let Err(error) = fs::write(path, bytes) {
        message(
            owner,
            "ARCHYT",
            &text_error("Berkas ekspor gagal disimpan: {error}", error),
            MB_OK | MB_ICONERROR,
        );
    } else {
        message(
            owner,
            "ARCHYT",
            crate::prefs::tr("Ekspor selesai."),
            MB_OK | MB_ICONINFORMATION,
        );
    }
}

fn open_bundle(owner: HWND, title: &'static str) -> Option<Vec<u8>> {
    let path = pick::open_file(crate::prefs::tr(title), &[("ARCHYT bundle", "*.archyt")])?;
    let read = crate::bundle_io::read_file(path);
    match read {
        Ok(bytes) => Some(bytes),
        Err(error) => {
            message(
                owner,
                "ARCHYT",
                &text_error("Berkas tidak dapat dibaca: {error}", error),
                MB_OK | MB_ICONERROR,
            );
            None
        }
    }
}

fn save_appearance(
    settings: nacre_core::settings::Settings,
    overlay: impl FnOnce(&str) -> Result<String, BundleError>,
) -> std::io::Result<()> {
    let current = match fs::read_to_string(crate::paths::config_dir().join("settings.cfg")) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => crate::prefs::get().serialize(),
        Err(e) => return Err(e),
    };
    let text = overlay(&current).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    crate::settings_bundle::apply_files(&BTreeMap::from([("settings.cfg".into(), text)]))?;
    crate::prefs::replace_imported(settings);
    Ok(())
}

fn write_settings(settings: nacre_core::settings::Settings) -> std::io::Result<()> {
    save_appearance(settings, |disk| bundle::overlay_theme_settings(disk, &settings))
}

pub fn apply_material(owner: HWND, material: nacre_core::material::MaterialParams, accent: u8) -> bool {
    let settings = nacre_core::settings::Settings {
        material,
        accent,
        ..crate::prefs::get()
    };
    if let Err(error) = save_appearance(settings, |disk| bundle::overlay_material(disk, material, accent)) {
        message(
            owner,
            "ARCHYT",
            &text_error("Tema gagal diterapkan: {error}", error),
            MB_OK | MB_ICONERROR,
        );
        return false;
    }
    true
}

fn unique_path(directory: &Path, stem: &str, extension: &str) -> PathBuf {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    directory.join(format!(
        "{stem}-{timestamp}-{}.{}",
        std::process::id(),
        extension
    ))
}

fn store_theme(bytes: &[u8]) -> std::io::Result<PathBuf> {
    let directory = crate::paths::config_dir().join("themes");
    fs::create_dir_all(&directory)?;
    let target = unique_path(&directory, "theme", "archyt");
    let temp = unique_path(&directory, "theme-import", "tmp");
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    if let Err(error) = fs::rename(&temp, &target) {
        let _ = fs::remove_file(temp);
        return Err(error);
    }
    Ok(target)
}

pub fn export_theme(owner: HWND) {
    match bundle::encode_theme_bundle(&crate::prefs::get()) {
        Ok(bytes) => save_to_dialog(owner, &bytes, "ARCHYT-Theme.archyt"),
        Err(error) => {
            message(
                owner,
                "ARCHYT",
                &text_error("Ekspor gagal: {error}", error),
                MB_OK | MB_ICONERROR,
            );
        }
    }
}

pub fn read_theme(owner: HWND) -> Option<(Vec<u8>, bundle::ThemePlan)> {
    let bytes = open_bundle(owner, "Impor tema ARCHYT")?;
    let plan = theme_plan(owner, &bytes)?;
    Some((bytes, plan))
}

fn theme_plan(owner: HWND, bytes: &[u8]) -> Option<bundle::ThemePlan> {
    match bundle::parse_bundle(bytes).and_then(|b| bundle::plan_theme_import(&b, &crate::prefs::get())) {
        Ok(plan) => Some(plan),
        Err(error) => {
            message(
                owner,
                "ARCHYT",
                &text_error("Tema ditolak: {error}", error),
                MB_OK | MB_ICONERROR,
            );
            None
        }
    }
}

pub fn apply_theme(owner:HWND,bytes:&[u8])->bool {
    let Some(plan)=theme_plan(owner,bytes) else {return false};
    let s = plan.settings;
    let preview = crate::prefs::tr("Pratinjau tema: {count} nilai tampilan akan berubah. Mode {theme}, aksen {accent}, material Deck/Visor {dock_material}/{notch_material}, blur {blur}, transparansi {transparency}. Pengaturan aksesibilitas, fitur, jaringan, dan perangkat tetap lokal. Terapkan tema ini?")
        .replace("{count}", &plan.changed_settings.to_string())
        .replace("{theme}", s.theme.key())
        .replace("{accent}", &s.accent.to_string())
        .replace("{dock_material}", s.dock_material.key())
        .replace("{notch_material}", s.notch_material.key())
        .replace("{blur}", &s.blur.to_string())
        .replace("{transparency}", &s.transparency.to_string());
    if message(
        owner,
        crate::prefs::tr("Pratinjau tema ARCHYT"),
        &preview,
        MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
    ) != IDYES
    {
        return false;
    }
    let archive = match store_theme(bytes) {
        Ok(path) => path,
        Err(error) => {
            message(
                owner,
                "ARCHYT",
                &text_error("Tema tidak dapat disimpan: {error}", error),
                MB_OK | MB_ICONERROR,
            );
            return false;
        }
    };
    // The dialog pumps Windows messages. Merge against current preferences again
    // so an unrelated local update during confirmation is preserved.
    let Some(current_plan)=theme_plan(owner,bytes) else {
        let _=fs::remove_file(archive);
        return false;
    };
    if let Err(error) = write_settings(current_plan.settings) {
        let _ = fs::remove_file(archive);
        log::line("appearance-bundle", &format!("impor tema gagal: {error}"));
        message(
            owner,
            "ARCHYT",
            &text_error("Tema gagal diterapkan: {error}", error),
            MB_OK | MB_ICONERROR,
        );
        return false;
    }
    message(
        owner,
        "ARCHYT",
        crate::prefs::tr("Tema diterapkan dan disimpan di folder themes."),
        MB_OK | MB_ICONINFORMATION,
    );
    true
}

pub fn reset_theme(owner: HWND) -> bool {
    let plan = bundle::reset_theme(&crate::prefs::get());
    let body = crate::prefs::tr("Kembalikan {count} pengaturan tampilan ke bawaan ARCHYT? Preferensi aksesibilitas, perangkat, dan fitur tetap seperti sekarang.")
        .replace("{count}", &plan.changed_settings.to_string());
    if message(
        owner,
        crate::prefs::tr("Kembali ke tema bawaan"),
        &body,
        MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
    ) != IDYES
    {
        return false;
    }
    if let Err(error) = write_settings(plan.settings) {
        log::line("appearance-bundle", &format!("reset tema gagal: {error}"));
        message(
            owner,
            "ARCHYT",
            &text_error("Tema gagal direset: {error}", error),
            MB_OK | MB_ICONERROR,
        );
        false
    } else {
        message(
            owner,
            "ARCHYT",
            crate::prefs::tr("Tampilan dikembalikan ke bawaan."),
            MB_OK | MB_ICONINFORMATION,
        );
        true
    }
}

fn validate_png(icon: &IconAsset) -> Result<(u32, u32), BundleError> {
    let dimensions = wic::png_dimensions(&icon.png).ok_or(BundleError::InvalidIconpack)?;
    // WIC conversion verifies decoding beyond the PNG header and bounds its output buffer to 64×64.
    wic::decode_square(&icon.png, 64).ok_or(BundleError::InvalidIconpack)?;
    Ok(dimensions)
}

fn read_installed_icons() -> Result<Vec<IconAsset>, BundleError> {
    let directory = crate::paths::config_dir().join("iconpack");
    let mut icons = Vec::new();
    for (slug, filename) in bundle::icon_names() {
        let path = directory.join(format!("{filename}.png"));
        let Ok(metadata) = fs::symlink_metadata(&path) else {
            continue;
        };
        if metadata.file_type().is_symlink() || !metadata.is_file() {
            continue;
        }
        if metadata.len() > 256 * 1024 {
            return Err(BundleError::IconTooLarge);
        }
        let file = fs::File::open(path).map_err(|_| BundleError::InvalidIconpack)?;
        let mut png = Vec::new();
        file.take((256 * 1024 + 1) as u64)
            .read_to_end(&mut png)
            .map_err(|_| BundleError::InvalidIconpack)?;
        if png.len() > 256 * 1024 {
            return Err(BundleError::IconTooLarge);
        }
        let icon = IconAsset {
            name: (*slug).to_string(),
            png,
        };
        validate_png(&icon)?;
        icons.push(icon);
    }
    Ok(icons)
}

pub fn export_iconpack(owner: HWND) {
    let result = read_installed_icons().and_then(|icons| bundle::encode_iconpack_bundle(&icons));
    match result {
        Ok(bytes) => save_to_dialog(owner, &bytes, "ARCHYT-Iconpack.archyt"),
        Err(error) => {
            message(
                owner,
                "ARCHYT",
                &text_error("Ekspor paket ikon gagal: {error}", error),
                MB_OK | MB_ICONERROR,
            );
        }
    }
}

fn install_iconpack(icons: &[IconAsset]) -> std::io::Result<PathBuf> {
    let root = crate::paths::config_dir();
    fs::create_dir_all(&root)?;
    let staging = unique_path(&root, "iconpack-stage", "tmp");
    fs::create_dir(&staging)?;
    let build = (|| -> std::io::Result<()> {
        for icon in icons {
            let name = bundle::icon_filename(&icon.name).ok_or_else(|| {
                std::io::Error::new(std::io::ErrorKind::InvalidInput, "invalid icon name")
            })?;
            let path = staging.join(format!("{name}.png"));
            let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
            file.write_all(&icon.png)?;
            file.sync_all()?;
        }
        Ok(())
    })();
    if let Err(error) = build {
        let _ = fs::remove_dir_all(&staging);
        return Err(error);
    }

    let target = root.join("iconpack");
    let backup = unique_path(&root, "iconpack", "bak");
    if target.exists() {
        if let Err(error) = fs::rename(&target, &backup) {
            let _ = fs::remove_dir_all(&staging);
            return Err(error);
        }
    }
    if let Err(error) = fs::rename(&staging, &target) {
        if backup.exists() {
            let _ = fs::rename(&backup, &target);
        }
        let _ = fs::remove_dir_all(&staging);
        return Err(error);
    }
    Ok(backup)
}

pub fn import_iconpack(owner: HWND) {
    let Some(bytes) = open_bundle(owner, "Impor paket ikon ARCHYT") else {
        return;
    };
    let icons = match bundle::parse_bundle(&bytes)
        .and_then(|parsed| bundle::parse_iconpack_bundle(&parsed))
    {
        Ok(icons) => icons,
        Err(error) => {
            message(
                owner,
                "ARCHYT",
                &text_error("Paket ikon ditolak: {error}", error),
                MB_OK | MB_ICONERROR,
            );
            return;
        }
    };
    let mut lines = Vec::new();
    for icon in &icons {
        let dimensions = match validate_png(icon) {
            Ok(size) => size,
            Err(error) => {
                message(
                    owner,
                    "ARCHYT",
                    &text_error("Paket ikon ditolak: {error}", error),
                    MB_OK | MB_ICONERROR,
                );
                return;
            }
        };
        let filename = bundle::icon_filename(&icon.name).unwrap_or("?");
        lines.push(format!("{filename} — {}×{}", dimensions.0, dimensions.1));
    }
    let preview = crate::prefs::tr("Paket berisi {count} ikon. Impor akan mengganti paket aktif; backup folder lama tetap disimpan. Periksa nama dan dimensi berikut, lalu terapkan? ")
        .replace("{count}", &icons.len().to_string());
    let preview = format!("{preview}\n\n{}", lines.join("\n"));
    if message(
        owner,
        crate::prefs::tr("Pratinjau paket ikon"),
        &preview,
        MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
    ) != IDYES
    {
        return;
    }
    match install_iconpack(&icons) {
        Ok(_) => {
            crate::dock::refresh_iconpack();
            message(
                owner,
                "ARCHYT",
                crate::prefs::tr(
                    "Paket ikon diterapkan. Status aktif/nonaktif paket tidak berubah.",
                ),
                MB_OK | MB_ICONINFORMATION,
            );
        }
        Err(error) => {
            log::line(
                "appearance-bundle",
                &format!("impor paket ikon gagal: {error}"),
            );
            message(
                owner,
                "ARCHYT",
                &text_error("Paket ikon gagal diterapkan: {error}", error),
                MB_OK | MB_ICONERROR,
            );
        }
    }
}
