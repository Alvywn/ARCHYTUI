use crate::settings::Settings;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;

pub const MAX_BUNDLE_BYTES: usize = 8 * 1024 * 1024;
const MAX_SECTIONS: usize = 16;
const MAX_SECTION_NAME: usize = 64;
const MAX_LINE_BYTES: usize = 4096;
const MAX_SECTION_BYTES: usize = MAX_BUNDLE_BYTES / 2;
const MAX_SETTING_KEY: usize = 128;
const MAX_SETTING_VALUE: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BundleType {
    Settings,
    Theme,
    Iconpack,
}

impl BundleType {
    fn key(self) -> &'static str {
        match self {
            Self::Settings => "settings",
            Self::Theme => "theme",
            Self::Iconpack => "iconpack",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        match value {
            "settings" => Some(Self::Settings),
            "theme" => Some(Self::Theme),
            "iconpack" => Some(Self::Iconpack),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BundleSection {
    pub name: String,
    pub body: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bundle {
    pub bundle_type: BundleType,
    pub sections: Vec<BundleSection>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BundleError {
    Empty,
    TooLarge,
    InvalidUtf8,
    InvalidHeader,
    UnsupportedVersion,
    InvalidType,
    InvalidSyntax,
    InvalidCharacter,
    TooManySections,
    SectionTooLong,
    DuplicateSection,
    DuplicateKey,
    MissingSection,
    InvalidSetting,
    InvalidLayout,
    InvalidWidget,
    InvalidAction,
    UnsafeProgramPath,
    InvalidTheme,
    InvalidIconpack,
    IconTooLarge,
}

impl fmt::Display for BundleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Empty => "bundle kosong",
            Self::TooLarge => "bundle melebihi batas 8 MiB",
            Self::InvalidUtf8 => "bundle bukan UTF-8 yang valid",
            Self::InvalidHeader => "header bundle tidak valid",
            Self::UnsupportedVersion => "versi bundle lebih baru atau tidak dikenal",
            Self::InvalidType => "jenis bundle tidak dikenal",
            Self::InvalidSyntax => "sintaks bundle tidak valid",
            Self::InvalidCharacter => "bundle berisi karakter terlarang",
            Self::TooManySections => "jumlah bagian bundle melewati batas",
            Self::SectionTooLong => "nama, kunci, nilai, atau baris terlalu panjang",
            Self::DuplicateSection => "nama bagian bundle ganda",
            Self::DuplicateKey => "kunci setelan ganda",
            Self::MissingSection => "bagian wajib tidak ditemukan",
            Self::InvalidSetting => "nilai setelan tidak sesuai skema",
            Self::InvalidLayout => "format layout Quick Panel tidak valid",
            Self::InvalidWidget => "format posisi widget tidak valid",
            Self::InvalidAction => "format shortcut Quick Search tidak valid",
            Self::UnsafeProgramPath => "path program tidak aman untuk diimpor",
            Self::InvalidTheme => "data tema tidak sesuai allowlist atau rentang",
            Self::InvalidIconpack => {
                "paket ikon bukan PNG yang valid atau berisi nama ikon tak dikenal"
            }
            Self::IconTooLarge => "ukuran ikon atau paket ikon melewati batas",
        })
    }
}

impl std::error::Error for BundleError {}

pub fn parse_bundle(bytes: &[u8]) -> Result<Bundle, BundleError> {
    if bytes.is_empty() {
        return Err(BundleError::Empty);
    }
    if bytes.len() > MAX_BUNDLE_BYTES {
        return Err(BundleError::TooLarge);
    }
    let text = std::str::from_utf8(bytes).map_err(|_| BundleError::InvalidUtf8)?;
    if text.starts_with('\u{feff}') {
        return Err(BundleError::InvalidHeader);
    }
    let mut lines = text.lines();
    let header = lines.next().ok_or(BundleError::InvalidHeader)?;
    if header != "ARCHYT-BUNDLE 1" {
        return Err(if header.starts_with("ARCHYT-BUNDLE ") {
            BundleError::UnsupportedVersion
        } else {
            BundleError::InvalidHeader
        });
    }
    let type_line = lines.next().ok_or(BundleError::InvalidType)?;
    let bundle_type = BundleType::parse(
        type_line
            .strip_prefix("type=")
            .ok_or(BundleError::InvalidType)?,
    )
    .ok_or(BundleError::InvalidType)?;

    let mut sections: Vec<BundleSection> = Vec::new();
    let mut current: Option<usize> = None;
    let mut names = HashSet::new();
    for line in lines {
        if line.is_empty() && sections.is_empty() {
            continue;
        }
        if line.starts_with('[') {
            let Some(name) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) else {
                return Err(BundleError::InvalidSyntax);
            };
            if name.is_empty()
                || name.len() > MAX_SECTION_NAME
                || !name
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
            {
                return Err(BundleError::InvalidSyntax);
            }
            if !names.insert(name.to_string()) {
                return Err(BundleError::DuplicateSection);
            }
            if sections.len() >= MAX_SECTIONS {
                return Err(BundleError::TooManySections);
            }
            sections.push(BundleSection {
                name: name.to_string(),
                body: String::new(),
            });
            current = Some(sections.len() - 1);
            continue;
        }
        let Some(index) = current else {
            if line.is_empty() {
                continue;
            }
            return Err(BundleError::InvalidSyntax);
        };
        let tiles = bundle_type == BundleType::Settings && sections[index].name == "tiles";
        if line.len()
            > if tiles {
                crate::tiles::MAX_LINE_BYTES
            } else {
                MAX_LINE_BYTES
            }
        {
            return Err(BundleError::SectionTooLong);
        }
        if line.chars().any(|c| c.is_control() && c != '\t') {
            return Err(BundleError::InvalidCharacter);
        }
        if let Some((key, value)) = line.split_once('=') {
            if !tiles
                && (key.is_empty()
                    || key.len() > MAX_SETTING_KEY
                    || value.len() > MAX_SETTING_VALUE)
            {
                return Err(BundleError::SectionTooLong);
            }
        }
        let section_limit = if tiles {
            crate::tiles::MAX_FILE_BYTES
        } else {
            MAX_SECTION_BYTES
        };
        if sections[index].body.len().saturating_add(line.len()) > section_limit {
            return Err(BundleError::SectionTooLong);
        }
        if !sections[index].body.is_empty() {
            sections[index].body.push('\n');
        }
        sections[index].body.push_str(line);
    }
    if sections.is_empty() {
        return Err(BundleError::MissingSection);
    }
    Ok(Bundle {
        bundle_type,
        sections,
    })
}

pub fn encode_bundle(bundle: &Bundle) -> Result<Vec<u8>, BundleError> {
    let mut text = format!("ARCHYT-BUNDLE 1\ntype={}\n", bundle.bundle_type.key());
    for section in &bundle.sections {
        text.push('\n');
        text.push('[');
        text.push_str(&section.name);
        text.push_str("]\n");
        text.push_str(&section.body);
        text.push('\n');
    }
    let bytes = text.into_bytes();
    parse_bundle(&bytes)?;
    Ok(bytes)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingsFiles {
    pub cc_layout: String,
    pub widgets: String,
    pub tiles: Option<String>,
    pub actions: String,
    pub pins: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingsPlan {
    pub settings: Settings,
    pub files: BTreeMap<String, String>,
    pub changed_settings: usize,
    pub program_paths: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThemePlan {
    pub settings: Settings,
    pub changed_settings: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IconAsset {
    /// Slug lowercase dari daftar ikon ARCHYT yang diizinkan.
    pub name: String,
    pub png: Vec<u8>,
}

const THEME_KEYS: &[&str] = &[
    "theme",
    "accent",
    "dock_material",
    "notch_material",
    "blur",
    "transparency",
    "dock_round",
    "notch_round",
    "menubar_material",
    "menubar_style",
    "refraction",
    "dock_plates",
    "icon_style",
    "icon_tint",
    "icon_variant",
    "widget_style",
];

const ICON_NAMES: &[(&str, &str)] = &[
    ("finder", "Finder"),
    ("calculator", "Calculator"),
    ("textedit", "TextEdit"),
    ("activity-monitor", "Activity Monitor"),
    ("terminal", "Terminal"),
    ("system-settings", "System Settings"),
    ("screenshot", "Screenshot"),
    ("magnifier", "Magnifier"),
    ("font-book", "Font Book"),
    ("system-information", "System Information"),
    ("stickies", "Stickies"),
    ("music", "Music"),
    ("screen-sharing", "Screen Sharing"),
    ("voice-memos", "Voice Memos"),
    ("clock", "Clock"),
    ("mail", "Mail"),
    ("calendar", "Calendar"),
    ("maps", "Maps"),
    ("photos", "Photos"),
    ("tv", "TV"),
    ("weather", "Weather"),
    ("news", "News"),
    ("app-store", "App Store"),
    ("tips", "Tips"),
    ("photo-booth", "Photo Booth"),
    ("iphone-mirroring", "iPhone Mirroring"),
    ("reminders", "Reminders"),
    ("contacts", "Contacts"),
    ("games", "Games"),
    ("apps", "Apps"),
];

const ICON_CHUNK_BYTES: usize = 1024;
const MAX_ICON_BYTES: usize = 256 * 1024;
const PNG_SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";

pub fn icon_filename(slug: &str) -> Option<&'static str> {
    ICON_NAMES
        .iter()
        .find(|(key, _)| *key == slug)
        .map(|(_, name)| *name)
}

pub fn icon_names() -> &'static [(&'static str, &'static str)] {
    ICON_NAMES
}

fn png_header_dimensions(png: &[u8]) -> Option<(u32, u32)> {
    if png.len() < 24 || &png[..8] != PNG_SIGNATURE || &png[12..16] != b"IHDR" {
        return None;
    }
    let w = u32::from_be_bytes(png[16..20].try_into().ok()?);
    let h = u32::from_be_bytes(png[20..24].try_into().ok()?);
    (w > 0 && h > 0 && w <= 512 && h <= 512).then_some((w, h))
}

fn validate_icon_asset(icon: &IconAsset) -> Result<(), BundleError> {
    if icon_filename(&icon.name).is_none() {
        return Err(BundleError::InvalidIconpack);
    }
    if icon.png.len() > MAX_ICON_BYTES {
        return Err(BundleError::IconTooLarge);
    }
    png_header_dimensions(&icon.png).ok_or(BundleError::InvalidIconpack)?;
    Ok(())
}

pub fn theme_settings(settings: &Settings) -> Result<BTreeMap<String, String>, BundleError> {
    let pairs = settings_pairs(&settings.serialize())?;
    Ok(pairs
        .into_iter()
        .filter(|(key, _)| THEME_KEYS.contains(&key.as_str()))
        .filter(|(key, _)| key != "accent" || settings.accent != crate::settings::ACCENT_MULTI)
        .collect())
}

pub fn overlay_theme_settings(current_text: &str, settings: &Settings) -> Result<String, BundleError> {
    let mut replacements = theme_settings(settings)?;
    replacements.insert("material_style".into(), settings.material.setting_value());
    Ok(overlay_pairs(current_text, replacements))
}

pub fn overlay_material(
    current_text: &str,
    material: crate::material::MaterialParams,
    accent: u8,
) -> Result<String, BundleError> {
    if !material.validate()
        || (accent != crate::settings::ACCENT_MULTI && usize::from(accent) >= crate::settings::ACCENTS.len())
    {
        return Err(BundleError::InvalidTheme);
    }
    Ok(overlay_pairs(
        current_text,
        BTreeMap::from([
            ("material_style".into(), material.setting_value()),
            ("accent".into(), accent.to_string()),
        ]),
    ))
}

fn overlay_pairs(current_text: &str, replacements: BTreeMap<String, String>) -> String {
    let mut seen = HashSet::new();
    let mut lines = Vec::new();
    for line in current_text.lines() {
        let Some((key, _)) = line.split_once('=') else {
            lines.push(line.to_string());
            continue;
        };
        let key = key.trim();
        if let Some(value) = replacements.get(key) {
            if seen.insert(key.to_string()) {
                lines.push(format!("{key}={value}"));
            }
        } else {
            lines.push(line.to_string());
        }
    }
    for (key, value) in replacements {
        if seen.insert(key.clone()) {
            lines.push(format!("{key}={value}"));
        }
    }
    format!("{}\n", lines.join("\n"))
}

pub fn encode_theme_bundle(settings: &Settings) -> Result<Vec<u8>, BundleError> {
    let body = theme_settings(settings)?
        .into_iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect::<Vec<_>>()
        .join("\n");
    let mut sections = vec![BundleSection { name: "appearance".into(), body }];
    if !settings.material.validate() {
        return Err(BundleError::InvalidTheme);
    }
    if settings.material.style != crate::material::Style::Glass {
        sections.push(BundleSection { name: "material".into(), body: settings.material.encode() });
    }
    encode_bundle(&Bundle { bundle_type: BundleType::Theme, sections })
}

pub fn plan_theme_import(bundle: &Bundle, current: &Settings) -> Result<ThemePlan, BundleError> {
    if bundle.bundle_type != BundleType::Theme
        || !(1..=2).contains(&bundle.sections.len())
        || bundle.sections[0].name != "appearance"
    {
        return Err(BundleError::InvalidTheme);
    }
    let material = match bundle.sections.get(1) {
        None => crate::material::Style::Glass.preset(),
        Some(section) if section.name == "material" => crate::material::MaterialParams::decode(&section.body)
            .map_err(|_| BundleError::InvalidTheme)?,
        Some(_) => return Err(BundleError::InvalidTheme),
    };
    let mut incoming = BTreeMap::new();
    for line in bundle.sections[0]
        .body
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
    {
        let (key, value) = line.split_once('=').ok_or(BundleError::InvalidTheme)?;
        if !THEME_KEYS.contains(&key) {
            return Err(BundleError::InvalidTheme);
        }
        if incoming
            .insert(key.to_string(), value.to_string())
            .is_some()
        {
            return Err(BundleError::DuplicateKey);
        }
        if key == "accent" && value.parse::<u8>().ok().filter(|n| *n <= 7).is_none()
            || matches!(key, "blur" | "transparency" | "dock_round" | "notch_round")
                && value.parse::<u8>().ok().filter(|n| *n <= 100).is_none()
            || key == "icon_tint" && value.parse::<u8>().ok().filter(|n| *n <= 4).is_none()
            || key == "icon_variant" && value.parse::<u8>().ok().filter(|n| *n <= 2).is_none()
            || key == "widget_style" && value.parse::<u8>().ok().filter(|n| *n <= 1).is_none()
        {
            return Err(BundleError::InvalidTheme);
        }
        canonical_setting(key, value).map_err(|_| BundleError::InvalidTheme)?;
    }
    if incoming.is_empty() {
        return Err(BundleError::InvalidTheme);
    }
    incoming.insert("material_style".into(), material.setting_value());
    let mut merged = settings_pairs(&current.serialize())?;
    let mut changed_settings = 0;
    for (key, value) in incoming {
        if merged.get(&key) != Some(&value) {
            changed_settings += 1;
        }
        merged.insert(key, value);
    }
    let text = merged
        .iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect::<Vec<_>>()
        .join("\n");
    Ok(ThemePlan {
        settings: Settings::parse(&text),
        changed_settings,
    })
}

pub fn reset_theme(current: &Settings) -> ThemePlan {
    let current_pairs = settings_pairs(&current.serialize()).unwrap_or_default();
    let defaults = settings_pairs(&Settings::default().serialize()).unwrap_or_default();
    let mut merged = current_pairs;
    let mut changed_settings = 0;
    for key in THEME_KEYS.iter().chain([&"material_style"]) {
        if let Some(value) = defaults.get(*key) {
            if merged.get(*key) != Some(value) {
                changed_settings += 1;
            }
            merged.insert((*key).to_string(), value.clone());
        }
    }
    let text = merged
        .iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect::<Vec<_>>()
        .join("\n");
    ThemePlan {
        settings: Settings::parse(&text),
        changed_settings,
    }
}

pub fn encode_iconpack_bundle(icons: &[IconAsset]) -> Result<Vec<u8>, BundleError> {
    if icons.is_empty() || icons.len() > ICON_NAMES.len() {
        return Err(BundleError::InvalidIconpack);
    }
    let mut unique = HashSet::new();
    let mut total = 0usize;
    let mut lines = Vec::new();
    for icon in icons {
        validate_icon_asset(icon)?;
        if !unique.insert(icon.name.as_str()) {
            return Err(BundleError::DuplicateKey);
        }
        total = total
            .checked_add(icon.png.len())
            .ok_or(BundleError::TooLarge)?;
        if total > MAX_BUNDLE_BYTES {
            return Err(BundleError::TooLarge);
        }
        for (index, chunk) in icon.png.chunks(ICON_CHUNK_BYTES).enumerate() {
            let hex = chunk
                .iter()
                .map(|byte| format!("{byte:02X}"))
                .collect::<String>();
            lines.push(format!("{}.{index:04}={hex}", icon.name));
        }
    }
    encode_bundle(&Bundle {
        bundle_type: BundleType::Iconpack,
        sections: vec![BundleSection {
            name: "icons".into(),
            body: lines.join("\n"),
        }],
    })
}

pub fn parse_iconpack_bundle(bundle: &Bundle) -> Result<Vec<IconAsset>, BundleError> {
    if bundle.bundle_type != BundleType::Iconpack
        || bundle.sections.len() != 1
        || bundle.sections[0].name != "icons"
    {
        return Err(BundleError::InvalidIconpack);
    }
    let mut chunks: BTreeMap<String, BTreeMap<usize, Vec<u8>>> = BTreeMap::new();
    for line in bundle.sections[0]
        .body
        .lines()
        .filter(|line| !line.is_empty())
    {
        let (key, value) = line.split_once('=').ok_or(BundleError::InvalidIconpack)?;
        let (slug, index) = key.rsplit_once('.').ok_or(BundleError::InvalidIconpack)?;
        if icon_filename(slug).is_none()
            || index.len() != 4
            || !index.bytes().all(|b| b.is_ascii_digit())
            || value.is_empty()
            || value.len() > ICON_CHUNK_BYTES * 2
            || value.len() % 2 != 0
        {
            return Err(BundleError::InvalidIconpack);
        }
        let mut decoded = Vec::with_capacity(value.len() / 2);
        for pair in value.as_bytes().chunks(2) {
            let hex = std::str::from_utf8(pair).map_err(|_| BundleError::InvalidIconpack)?;
            decoded.push(u8::from_str_radix(hex, 16).map_err(|_| BundleError::InvalidIconpack)?);
        }
        if chunks
            .entry(slug.into())
            .or_default()
            .insert(
                index.parse().map_err(|_| BundleError::InvalidIconpack)?,
                decoded,
            )
            .is_some()
        {
            return Err(BundleError::DuplicateKey);
        }
    }
    if chunks.is_empty() {
        return Err(BundleError::InvalidIconpack);
    }
    let mut output = Vec::with_capacity(chunks.len());
    let mut total = 0usize;
    for (name, parts) in chunks {
        if parts.keys().copied().ne(0..parts.len()) {
            return Err(BundleError::InvalidIconpack);
        }
        let mut png = Vec::new();
        for bytes in parts.into_values() {
            png.extend_from_slice(&bytes);
        }
        total = total.checked_add(png.len()).ok_or(BundleError::TooLarge)?;
        let icon = IconAsset { name, png };
        validate_icon_asset(&icon)?;
        if total > MAX_BUNDLE_BYTES {
            return Err(BundleError::TooLarge);
        }
        output.push(icon);
    }
    Ok(output)
}

const SETTINGS_KEYS: &[&str] = &[
    "material_style",
    "takeover",
    "dock",
    "notch",
    "blur",
    "style",
    "transparency",
    "theme",
    "lang",
    "dock_material",
    "dock_round",
    "notch_material",
    "notch_round",
    "autostart",
    "dock_size",
    "dock_gap",
    "dock_zoom",
    "dock_margin",
    "anim",
    "refraction",
    "dock_enabled",
    "notch_enabled",
    "notch_hover_open",
    "win_shadow",
    "menubar",
    "menubar_behavior",
    "clock_24h",
    "menubar_glass",
    "menubar_material",
    "hot_tl",
    "hot_tr",
    "hot_bl",
    "hot_br",
    "stage",
    "switcher",
    "stage_right",
    "stage_size",
    "stage_gap",
    "stage_count",
    "stage_speed",
    "stage_desktop_click",
    "stage_media",
    "stage_icons",
    "stage_titles",
    "hide_desktop_icons",
    "menubar_style",
    "dock_plates",
    "above_fullscreen",
    "clipboard_history",
    "clipboard_save_pins",
    "clipboard_images",
    "icon_style",
    "icon_tint",
    "accent",
    "icon_variant",
    "min_effect",
    "notch_idle",
    "greet_name",
    "greet_text",
    "lyrics_compact",
    "lyrics_online",
    "lyrics_highlight",
    "lyrics_local",
    "notch_downloads",
    "notch_send",
    "mac_shortcuts",
    "downloads_stack",
    "recent_apps",
    "icon_pack",
    "ui_scale",
    "notch_island",
    "widget_style",
    "battery_pct",
    "key_osd",
    "monitor_scope",
    "selected_monitor",
    "dock_monitor_mode",
    "update_check",
    "update_prompted",
    "update_last_check",
    "update_skip_version",
    "update_last_status",
    "weather_enabled",
    "weather_latitude",
    "weather_longitude",
    "weather_fahrenheit",
    "game_mode",
    "game_mode_trigger",
    "game_hotkey",
    "desktop_tiles",
];

fn protected_setting(key: &str) -> bool {
    key.starts_with("update_")
        || key.starts_with("weather_")
        || matches!(
            key,
            "lyrics_online"
                | "lyrics_local"
                | "clipboard_history"
                | "clipboard_save_pins"
                | "clipboard_images"
                | "game_hotkey"
                | "desktop_tiles"
                | "selected_monitor"
        )
}

fn settings_pairs(text: &str) -> Result<BTreeMap<String, String>, BundleError> {
    let mut pairs = BTreeMap::new();
    for line in text
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
    {
        let (key, value) = line.split_once('=').ok_or(BundleError::InvalidSetting)?;
        if key.len() > MAX_SETTING_KEY || value.len() > MAX_SETTING_VALUE {
            return Err(BundleError::SectionTooLong);
        }
        if SETTINGS_KEYS.contains(&key)
            && pairs.insert(key.to_string(), value.to_string()).is_some()
        {
            return Err(BundleError::DuplicateKey);
        }
    }
    Ok(pairs)
}

fn canonical_setting(key: &str, value: &str) -> Result<String, BundleError> {
    let input = format!("{key}={value}\n");
    let parsed = Settings::parse(&input);
    let canonical = settings_pairs(&parsed.serialize())?
        .remove(key)
        .ok_or(BundleError::InvalidSetting)?;
    if canonical != value {
        return Err(BundleError::InvalidSetting);
    }
    Ok(canonical)
}

fn export_settings(settings: &Settings) -> Result<String, BundleError> {
    let pairs = settings_pairs(&settings.serialize())?;
    Ok(pairs
        .into_iter()
        .filter(|(key, _)| !protected_setting(key))
        .map(|(key, value)| format!("{key}={value}"))
        .collect::<Vec<_>>()
        .join("\n"))
}

pub fn encode_settings_bundle(
    settings: &Settings,
    files: SettingsFiles,
) -> Result<Vec<u8>, BundleError> {
    let cc_layout = clean_cc_layout(&files.cc_layout)?;
    let widgets = clean_widgets(&files.widgets)?;
    let actions = clean_actions(&files.actions)?;
    let pins = clean_pins(&files.pins)?.0;
    let mut sections = vec![
        BundleSection {
            name: "settings".into(),
            body: export_settings(settings)?,
        },
        BundleSection {
            name: "cc_layout".into(),
            body: cc_layout,
        },
        BundleSection {
            name: "widgets".into(),
            body: widgets,
        },
        BundleSection {
            name: "actions".into(),
            body: actions,
        },
        BundleSection {
            name: "pins".into(),
            body: pins,
        },
    ];
    if let Some(body) = files
        .tiles
        .as_deref()
        .map(portable_tiles)
        .transpose()?
        .flatten()
    {
        sections.push(BundleSection {
            name: "tiles".into(),
            body,
        });
    }
    encode_bundle(&Bundle {
        bundle_type: BundleType::Settings,
        sections,
    })
}

// Canonicalize both directions. A bundle never grants launch trust or permission for UNC.
fn portable_tiles(text: &str) -> Result<Option<String>, BundleError> {
    let tiles = crate::tiles::parse(text.as_bytes(), crate::tiles::FileOrigin::Imported)
        .map_err(|_| BundleError::InvalidSyntax)?;
    if tiles.is_empty() {
        return Ok(None);
    }
    crate::tiles::serialize(&tiles)
        .map(Some)
        .map_err(|_| BundleError::TooLarge)
}

pub fn plan_settings_import(
    bundle: &Bundle,
    current: &Settings,
) -> Result<SettingsPlan, BundleError> {
    if bundle.bundle_type != BundleType::Settings {
        return Err(BundleError::InvalidType);
    }
    let section = |name: &str| {
        bundle
            .sections
            .iter()
            .find(|section| section.name == name)
            .map(|section| section.body.as_str())
            .ok_or(BundleError::MissingSection)
    };
    let tile_section = bundle.sections.iter().find(|s| s.name == "tiles");
    if bundle.sections.len() != 5 + usize::from(tile_section.is_some()) {
        return Err(BundleError::InvalidSyntax);
    }
    let imported = settings_pairs(section("settings")?)?;
    let mut merged = settings_pairs(&current.serialize())?;
    let mut changed_settings = 0;
    for (key, value) in imported {
        if !SETTINGS_KEYS.contains(&key.as_str()) || protected_setting(&key) || matches!(key.as_str(),"game_mode" | "game_mode_trigger") {
            continue;
        }
        let value = canonical_setting(&key, &value)?;
        if merged.get(&key) != Some(&value) {
            changed_settings += 1;
        }
        merged.insert(key, value);
    }
    let settings_text = merged
        .iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect::<Vec<_>>()
        .join("\n");
    let settings = Settings::parse(&settings_text);
    let cc_layout = clean_cc_layout(section("cc_layout")?)?;
    let widgets = clean_widgets(section("widgets")?)?;
    let actions = clean_actions(section("actions")?)?;
    let (pins, program_paths) = clean_pins(section("pins")?)?;
    let mut files = BTreeMap::from([
        ("settings.cfg".into(), settings.serialize()),
        ("cc_layout.txt".into(), cc_layout),
        ("widgets.txt".into(), widgets),
        ("actions.txt".into(), actions),
        ("pins.txt".into(), pins),
    ]);
    if let Some(body) = tile_section
        .map(|s| portable_tiles(&s.body))
        .transpose()?
        .flatten()
    {
        files.insert("tiles.txt".into(), body);
    }
    Ok(SettingsPlan {
        settings,
        files,
        changed_settings,
        program_paths,
    })
}

fn clean_cc_layout(text: &str) -> Result<String, BundleError> {
    if text.len() > MAX_BUNDLE_BYTES / 2 {
        return Err(BundleError::TooLarge);
    }
    let mut kinds = Vec::new();
    let mut sizes = HashMap::new();
    for token in text.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let mut pieces = token.split(':');
        let name = pieces.next().unwrap_or_default().trim();
        let size = pieces.next();
        if pieces.next().is_some() {
            return Err(BundleError::InvalidLayout);
        }
        let Some(kind) = crate::controls::Kind::parse(name) else {
            continue;
        };
        if !kinds.contains(&kind) {
            kinds.push(kind);
        }
        if let Some(raw_size) = size {
            let size = crate::controls::Size::parse(raw_size).ok_or(BundleError::InvalidLayout)?;
            let maximum = kind.max_size();
            if size.w == 0 || size.h == 0 || size.w > maximum.w || size.h > maximum.h {
                return Err(BundleError::InvalidLayout);
            }
            sizes.insert(kind, size);
        }
    }
    Ok(crate::controls::to_text_sized(&kinds, &sizes))
}

fn clean_widgets(text: &str) -> Result<String, BundleError> {
    if text.len() > MAX_BUNDLE_BYTES / 2 {
        return Err(BundleError::TooLarge);
    }
    let mut placed = Vec::new();
    let mut seen = HashSet::new();
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let mut fields = line.split_whitespace();
        let name = fields.next().unwrap_or_default();
        let Some(kind) = crate::widgets::Kind::parse(name) else {
            continue;
        };
        let x = fields
            .next()
            .and_then(|v| v.parse::<i32>().ok())
            .ok_or(BundleError::InvalidWidget)?;
        let y = fields
            .next()
            .and_then(|v| v.parse::<i32>().ok())
            .ok_or(BundleError::InvalidWidget)?;
        let monitor = fields.next().unwrap_or_default();
        if fields.next().is_some()
            || x.unsigned_abs() > 100_000
            || y.unsigned_abs() > 100_000
            || monitor.len() > 128
            || monitor.chars().any(char::is_control)
            || !seen.insert((kind, monitor.to_string()))
        {
            return Err(BundleError::InvalidWidget);
        }
        placed.push(crate::widgets::Placed {
            kind,
            x,
            y,
            monitor_device: crate::settings::ShortText::new(monitor),
        });
        if placed.len() > 256 {
            return Err(BundleError::InvalidWidget);
        }
    }
    Ok(crate::widgets::to_text(&placed))
}

fn clean_actions(text: &str) -> Result<String, BundleError> {
    if text.len() > MAX_BUNDLE_BYTES / 2 {
        return Err(BundleError::TooLarge);
    }
    let mut keys = HashMap::new();
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let (id, key) = line.split_once('=').ok_or(BundleError::InvalidAction)?;
        let id = id.trim();
        let key = key.trim().to_ascii_lowercase();
        if !crate::spotlight::ACTIONS
            .iter()
            .any(|action| action.id == id)
        {
            continue;
        }
        if key.len() > 6 || !key.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return Err(BundleError::InvalidAction);
        }
        if keys.insert(id.to_string(), key).is_some() {
            return Err(BundleError::DuplicateKey);
        }
    }
    Ok(crate::spotlight::quick_keys_to_text(&keys))
}

fn safe_pin_path(path: &str) -> bool {
    if let Some(app_id) = path.strip_prefix("shell:AppsFolder\\") {
        return !app_id.is_empty()
            && !app_id.contains("..")
            && !app_id.starts_with('\\')
            && !app_id.ends_with('\\')
            && app_id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-!{}\\".contains(&b));
    }
    crate::monitor::validate_program_path(path).is_some()
}

fn clean_pins(text: &str) -> Result<(String, usize), BundleError> {
    if text.len() > MAX_BUNDLE_BYTES / 2 {
        return Err(BundleError::TooLarge);
    }
    let mut pins = Vec::new();
    let mut seen = HashSet::new();
    for line in text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
    {
        let (path, name) = line.split_once('\t').unwrap_or((line, ""));
        let path = path.trim();
        let name = name.trim();
        if path.is_empty()
            || path.len() > 1024
            || !safe_pin_path(path)
            || path.chars().any(char::is_control)
            || name.len() > 128
            || name.chars().any(char::is_control)
        {
            return Err(BundleError::UnsafeProgramPath);
        }
        let normalized = path.to_ascii_lowercase();
        if seen.insert(normalized) {
            pins.push((path.to_string(), name.to_string()));
        }
        if pins.len() > 256 {
            return Err(BundleError::UnsafeProgramPath);
        }
    }
    let program_paths = pins.len();
    Ok((
        pins.into_iter()
            .map(|(path, name)| format!("{path}\t{name}"))
            .collect::<Vec<_>>()
            .join("\n"),
        program_paths,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files() -> SettingsFiles {
        SettingsFiles {
            cc_layout: "wifi,sound".into(),
            tiles: None,
            widgets: "clock 100 200 DISPLAY#1".into(),
            actions: "note=nn\nunknown=cmd".into(),
            pins: "C:\\Windows\\explorer.exe\tExplorer".into(),
        }
    }

    #[test]
    fn bundle_round_trip_merges_settings_and_keeps_local_privacy_values() {
        let mut source = Settings::parse("theme=dark\ndock_size=64\nupdate_check=true\nlyrics_online=false\nlyrics_local=true\nclipboard_history=false\nselected_monitor=DISPLAY#2\n");
        source.update_check = true;
        source.weather_enabled = true;
        source.weather_latitude = crate::settings::ShortText::new("-6.2");
        source.weather_longitude = crate::settings::ShortText::new("106.8");
        source.weather_fahrenheit = true;
        let bytes = encode_settings_bundle(&source, files()).unwrap();
        let parsed = parse_bundle(&bytes).unwrap();
        assert!(!String::from_utf8_lossy(&bytes).contains("weather_"));
        assert!(!String::from_utf8_lossy(&bytes).contains("lyrics_local"));
        let local = Settings {
            update_check: false,
            lyrics_online: true,
            lyrics_local: false,
            clipboard_history: true,
            weather_enabled: true,
            weather_latitude: crate::settings::ShortText::new("-7.0"),
            weather_longitude: crate::settings::ShortText::new("110.0"),
            weather_fahrenheit: false,
            ..Settings::default()
        };
        let plan = plan_settings_import(&parsed, &local).unwrap();
        assert_eq!(plan.settings.theme, source.theme);
        assert_eq!(plan.settings.dock_size, source.dock_size);
        assert_eq!(plan.settings.update_check, local.update_check);
        assert_eq!(plan.settings.lyrics_online, local.lyrics_online);
        assert_eq!(plan.settings.lyrics_local, local.lyrics_local);
        assert_eq!(plan.settings.clipboard_history, local.clipboard_history);
        assert_eq!(plan.settings.selected_monitor, local.selected_monitor);
        assert!(plan.settings.weather_enabled);
        assert_eq!(plan.settings.weather_latitude, local.weather_latitude);
        assert_eq!(plan.settings.weather_longitude, local.weather_longitude);
        assert!(!plan.settings.weather_fahrenheit);
        assert_eq!(plan.changed_settings, 2);
        assert_eq!(plan.program_paths, 1);
        assert_eq!(plan.files["actions.txt"], "note=nn");
        assert_eq!(plan.files["pins.txt"], files().pins);
    }

    #[test]
    fn tile_bundle_resets_nested_and_standalone_trust_and_preserves_local_opt_in() {
        use crate::tiles::{
            self, AppTarget, FileOrigin, Folder, FolderItem, Rect, Tile, TileKind, Trust,
        };
        let app = AppTarget::from_dialog(r"C:\Apps\tool.exe").unwrap();
        let bounds = Rect {
            x: 1,
            y: 2,
            width: 120,
            height: 90,
        };
        let mut folder = Folder::default();
        folder.push(FolderItem::new("Shortcut", app.clone()).unwrap());
        let original = vec![
            Tile::new(1, "App", "", bounds, TileKind::App(app)).unwrap(),
            Tile::new(2, "Group", "", bounds, TileKind::Folder(folder)).unwrap(),
        ];
        let trusted = tiles::serialize(&original).unwrap();
        let mut source_files = files();
        source_files.tiles = Some(trusted.clone());
        let bytes = encode_settings_bundle(&Settings::default(), source_files).unwrap();
        let mut bundle = parse_bundle(&bytes).unwrap();
        let section = bundle
            .sections
            .iter_mut()
            .find(|s| s.name == "tiles")
            .unwrap();
        assert!(!section.body.contains("trust=trusted"));
        section.body = trusted;
        bundle
            .sections
            .iter_mut()
            .find(|s| s.name == "settings")
            .unwrap()
            .body
            .push_str("\ndesktop_tiles=true");
        let plan = plan_settings_import(&bundle, &Settings::default()).unwrap();
        assert!(!plan.settings.desktop_tiles);
        let imported = tiles::parse(plan.files["tiles.txt"].as_bytes(), FileOrigin::Local).unwrap();
        assert!(matches!(&imported[0].kind,TileKind::App(a) if a.trust()==Trust::Unconfirmed));
        assert!(
            matches!(&imported[1].kind,TileKind::Folder(f) if f.items()[0].app.trust()==Trust::Unconfirmed)
        );
        bundle.sections.retain(|s| s.name != "tiles");
        let local = Settings {
            desktop_tiles: true,
            ..Settings::default()
        };
        let legacy = plan_settings_import(&bundle, &local).unwrap();
        assert!(legacy.settings.desktop_tiles);
        assert!(!legacy.files.contains_key("tiles.txt"));
    }

    #[test]
    fn nonportable_tiles_cannot_replace_an_existing_collection_with_an_empty_one() {
        let mut source = files();
        source.tiles=Some("format=1\ntile\tid=1\tkind=app\tname=Remote\tmonitor=\tx=0\ty=0\tw=90\th=90\ttarget=dialog-unc\tvalue=\\\\server\\share\\app.exe\ttrust=trusted".into());
        let bytes = encode_settings_bundle(&Settings::default(), source).unwrap();
        let mut bundle = parse_bundle(&bytes).unwrap();
        assert!(bundle.sections.iter().all(|s| s.name != "tiles"));
        bundle.sections.push(BundleSection {
            name: "tiles".into(),
            body: "format=1\ninvalid".into(),
        });
        assert!(!plan_settings_import(&bundle, &Settings::default())
            .unwrap()
            .files
            .contains_key("tiles.txt"));
    }

    #[test]
    fn game_preferences_export_but_import_preserves_local_consent() {
        let source=Settings::parse("game_mode=true\ngame_mode_trigger=auto");
        let bytes=encode_settings_bundle(&source, files()).unwrap();
        let text=std::str::from_utf8(&bytes).unwrap();
        assert!(text.contains("game_mode=true") && text.contains("game_mode_trigger=auto"));
        let bundle=parse_bundle(&bytes).unwrap();
        let local=Settings::parse("");
        let plan=plan_settings_import(&bundle,&local).unwrap();
        assert!(!plan.settings.game_mode && !plan.settings.game_mode_auto);
        assert_eq!(Settings::parse(&source.serialize()),source);
    }

    #[test]
    fn malformed_bundle_inputs_fail_closed() {
        assert_eq!(parse_bundle(b"").unwrap_err(), BundleError::Empty);
        assert_eq!(
            parse_bundle(b"ARCHYT-BUNDLE 1\n").unwrap_err(),
            BundleError::InvalidType
        );
        assert_eq!(
            parse_bundle(b"ARCHYT-BUNDLE 1\ntype=settings\n").unwrap_err(),
            BundleError::MissingSection
        );
        assert_eq!(
            parse_bundle(b"ARCHYT-BUNDLE 2\ntype=settings\n[x]\n").unwrap_err(),
            BundleError::UnsupportedVersion
        );
        assert_eq!(
            parse_bundle(b"ARCHYT-BUNDLE 1\ntype=settings\n[x]\na\n[x]\nb").unwrap_err(),
            BundleError::DuplicateSection
        );
        assert_eq!(
            parse_bundle(b"ARCHYT-BUNDLE 1\ntype=settings\n[x]\n\xff").unwrap_err(),
            BundleError::InvalidUtf8
        );
        assert_eq!(
            parse_bundle(b"ARCHYT-BUNDLE 1\ntype=settings\n[x]\nvalue=bad\0value").unwrap_err(),
            BundleError::InvalidCharacter
        );
        assert_eq!(
            parse_bundle(&vec![b'x'; MAX_BUNDLE_BYTES + 1]).unwrap_err(),
            BundleError::TooLarge
        );
        let mut oversized_section = b"ARCHYT-BUNDLE 1\ntype=settings\n[x]\n".to_vec();
        let row = vec![b'a'; 3999];
        while oversized_section.len() < MAX_SECTION_BYTES + 4100 {
            oversized_section.extend_from_slice(&row);
            oversized_section.push(b'\n');
        }
        assert_eq!(
            parse_bundle(&oversized_section).unwrap_err(),
            BundleError::SectionTooLong
        );
    }

    #[test]
    fn unknown_settings_are_ignored_and_known_bad_values_are_rejected() {
        let mut b =
            parse_bundle(&encode_settings_bundle(&Settings::default(), files()).unwrap()).unwrap();
        b.sections[0]
            .body
            .push_str("\nfuture_setting=ignored\nprogram_path=C:\\evil.exe");
        assert!(plan_settings_import(&b, &Settings::default()).is_ok());
        b.sections[0].body = b.sections[0]
            .body
            .replace("dock_size=48", "dock_size=999999");
        assert_eq!(
            plan_settings_import(&b, &Settings::default()).unwrap_err(),
            BundleError::InvalidSetting
        );
    }

    #[test]
    fn duplicate_known_keys_and_unsafe_paths_are_rejected() {
        let mut b =
            parse_bundle(&encode_settings_bundle(&Settings::default(), files()).unwrap()).unwrap();
        b.sections[0].body.push_str("\ntheme=dark\ntheme=light");
        assert_eq!(
            plan_settings_import(&b, &Settings::default()).unwrap_err(),
            BundleError::DuplicateKey
        );
        let bad = SettingsFiles {
            pins: "\\\\server\\evil.exe\tRun".into(),
            ..files()
        };
        assert_eq!(
            encode_settings_bundle(&Settings::default(), bad).unwrap_err(),
            BundleError::UnsafeProgramPath
        );
    }

    fn png_header(width: u32, height: u32) -> Vec<u8> {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        png.extend_from_slice(&width.to_be_bytes());
        png.extend_from_slice(&height.to_be_bytes());
        png
    }

    #[test]
    fn theme_bundle_only_imports_allowlisted_appearance_values() {
        let source = Settings::parse(
            "accent=2\ntheme=dark\ndock_round=80\nui_scale=150%\nupdate_check=true\n",
        );
        let encoded = encode_theme_bundle(&source).unwrap();
        let text = std::str::from_utf8(&encoded).unwrap();
        assert!(text.contains("accent=2"));
        assert!(!text.contains("ui_scale"));
        assert!(!text.contains("update_check"));
        let current = Settings {
            update_check: false,
            ui_scale: 125,
            ..Settings::default()
        };
        let plan = plan_theme_import(&parse_bundle(&encoded).unwrap(), &current).unwrap();
        assert_eq!(plan.settings.theme, source.theme);
        assert_eq!(plan.settings.accent, source.accent);
        assert_eq!(plan.settings.dock_round, source.dock_round);
        assert_eq!(plan.settings.ui_scale, current.ui_scale);
        assert_eq!(plan.settings.update_check, current.update_check);
        assert_eq!(plan.changed_settings, 3);

        let reset = reset_theme(&Settings {
            theme: crate::settings::Theme::Dark,
            dock_round: 90,
            ui_scale: 150,
            update_check: true,
            ..Settings::default()
        });
        assert_eq!(reset.settings.theme, Settings::default().theme);
        assert_eq!(reset.settings.dock_round, Settings::default().dock_round);
        assert_eq!(reset.settings.ui_scale, 150);
        assert!(reset.settings.update_check);
    }

    #[test]
    fn theme_bundle_rejects_unknown_keys_and_out_of_range_values() {
        let mut bundle = parse_bundle(&encode_theme_bundle(&Settings::default()).unwrap()).unwrap();
        bundle.sections[0].body = "dock_round=101".into();
        assert_eq!(
            plan_theme_import(&bundle, &Settings::default()).unwrap_err(),
            BundleError::InvalidTheme
        );
        bundle.sections[0].body = "program_path=C:\\evil.exe".into();
        assert_eq!(
            plan_theme_import(&bundle, &Settings::default()).unwrap_err(),
            BundleError::InvalidTheme
        );
        bundle.sections[0].body = "accent=2\naccent=3".into();
        assert_eq!(
            plan_theme_import(&bundle, &Settings::default()).unwrap_err(),
            BundleError::DuplicateKey
        );
    }

    #[test]
    fn material_apply_preserves_other_settings_and_can_restore_system_accent() {
        let input = "  accent =2\naccent=5\nmaterial_style=glow\ngame_mode=true\nunknown=keep\n";
        let pixel = crate::material::Style::Pixel.preset();
        let output = overlay_material(input, pixel, crate::settings::ACCENT_MULTI).unwrap();
        let parsed = Settings::parse(&output);
        assert_eq!(parsed.material, pixel);
        assert_eq!(parsed.accent, crate::settings::ACCENT_MULTI);
        assert!(parsed.game_mode);
        assert!(output.contains("unknown=keep"));
        assert_eq!(output.matches("accent=").count(), 1);
        assert!(overlay_material(input, pixel, 22).is_err());
    }

    #[test]
    fn theme_overlay_preserves_unknown_and_private_local_settings() {
        let current = Settings {
            accent: crate::settings::ACCENT_MULTI,
            update_check: true,
            lyrics_online: false,
            ..Settings::default()
        };
        let disk = "custom_future_setting=keep\nupdate_check=true\nlyrics_online=false\naccent=255\ndock_round=20\n";
        let next = Settings {
            theme: crate::settings::Theme::Dark,
            dock_round: 80,
            ..current
        };
        let text = overlay_theme_settings(disk, &next).unwrap();
        assert!(text.contains("custom_future_setting=keep"));
        assert!(text.contains("update_check=true"));
        assert!(text.contains("lyrics_online=false"));
        assert!(text.contains("accent=255"));
        assert!(text.contains("dock_round=80"));
        assert_eq!(text.matches("dock_round=").count(), 1);
    }

    #[test]
    fn iconpack_bundle_round_trips_only_safe_png_names_and_chunks() {
        let mut png = png_header(128, 128);
        png.extend(std::iter::repeat_n(0xA5, 2500));
        let icons = vec![IconAsset {
            name: "finder".into(),
            png,
        }];
        let bytes = encode_iconpack_bundle(&icons).unwrap();
        let parsed = parse_iconpack_bundle(&parse_bundle(&bytes).unwrap()).unwrap();
        assert_eq!(parsed, icons);
        assert_eq!(icon_filename("finder"), Some("Finder"));
        assert_eq!(icon_filename("../../evil"), None);
    }

    #[test]
    fn iconpack_rejects_unknown_names_bad_dimensions_and_oversized_icons() {
        let unknown = IconAsset {
            name: "browser".into(),
            png: png_header(32, 32),
        };
        assert_eq!(
            encode_iconpack_bundle(&[unknown]).unwrap_err(),
            BundleError::InvalidIconpack
        );
        let too_wide = IconAsset {
            name: "finder".into(),
            png: png_header(513, 32),
        };
        assert_eq!(
            encode_iconpack_bundle(&[too_wide]).unwrap_err(),
            BundleError::InvalidIconpack
        );
        let too_large = IconAsset {
            name: "finder".into(),
            png: png_header(32, 32)
                .into_iter()
                .chain(std::iter::repeat_n(0, MAX_ICON_BYTES))
                .collect(),
        };
        assert_eq!(
            encode_iconpack_bundle(&[too_large]).unwrap_err(),
            BundleError::IconTooLarge
        );

        let mut bundle = parse_bundle(
            &encode_iconpack_bundle(&[IconAsset {
                name: "finder".into(),
                png: png_header(32, 32),
            }])
            .unwrap(),
        )
        .unwrap();
        bundle.sections[0].body.push_str("\n../../evil.0000=00");
        assert_eq!(
            parse_iconpack_bundle(&bundle).unwrap_err(),
            BundleError::InvalidIconpack
        );
    }
}
