use crate::i18n::Lang;
use crate::visibility::policy::Mode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Behavior {
    Fixed,
    Overlay,
    Smart,
}

impl Behavior {
    pub fn parse(s: &str) -> Option<Behavior> {
        match s.trim().to_ascii_lowercase().as_str() {
            "fixed" | "tetap" | "permanent" => Some(Behavior::Fixed),
            "overlay" | "menimpa" => Some(Behavior::Overlay),
            "smart" | "autohide" | "auto-hide" | "auto" | "peek" | "hidden" => {
                Some(Behavior::Smart)
            }
            _ => None,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Behavior::Fixed => "fixed",
            Behavior::Overlay => "overlay",
            Behavior::Smart => "smart",
        }
    }

    pub fn mode(self) -> Mode {
        match self {
            Behavior::Fixed | Behavior::Overlay => Mode::Always,
            Behavior::Smart => Mode::AutoHide,
        }
    }

    pub fn reserves(self) -> bool {
        self == Behavior::Fixed
    }

    pub const ALL: [Behavior; 3] = [Behavior::Fixed, Behavior::Overlay, Behavior::Smart];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    Auto,
    Light,
    Dark,
}

impl Theme {
    pub fn parse(s: &str) -> Option<Theme> {
        match s.trim().to_ascii_lowercase().as_str() {
            "auto" | "system" => Some(Theme::Auto),
            "light" | "terang" => Some(Theme::Light),
            "dark" | "gelap" => Some(Theme::Dark),
            _ => None,
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Theme::Auto => "auto",
            Theme::Light => "light",
            Theme::Dark => "dark",
        }
    }
    pub const ALL: [Theme; 3] = [Theme::Auto, Theme::Light, Theme::Dark];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlurStyle {
    Frosted,
    Clear,
    Vivid,
}

impl BlurStyle {
    pub fn parse(s: &str) -> Option<BlurStyle> {
        match s.trim().to_ascii_lowercase().as_str() {
            "frosted" | "buram" => Some(BlurStyle::Frosted),
            "clear" | "bening" => Some(BlurStyle::Clear),
            "vivid" | "hidup" => Some(BlurStyle::Vivid),
            _ => None,
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            BlurStyle::Frosted => "frosted",
            BlurStyle::Clear => "clear",
            BlurStyle::Vivid => "vivid",
        }
    }
    pub const ALL: [BlurStyle; 3] = [BlurStyle::Frosted, BlurStyle::Clear, BlurStyle::Vivid];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Material {
    Blur,
    Glass,
    Black,
}

impl Material {
    pub fn parse(s: &str) -> Option<Material> {
        match s.trim().to_ascii_lowercase().as_str() {
            "blur" | "buram" | "frosted" => Some(Material::Blur),
            "glass" | "liquid" | "liquidglass" => Some(Material::Glass),
            "black" | "hitam" => Some(Material::Black),
            "clear" | "transparan" | "transparent" => Some(Material::Glass),
            _ => None,
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Material::Blur => "blur",
            Material::Glass => "glass",
            Material::Black => "black",
        }
    }
    pub const ALL: [Material; 3] = [Material::Blur, Material::Glass, Material::Black];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarStyle {
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MonitorScope {
    Primary,
    Selected,
}

impl MonitorScope {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "primary" => Some(Self::Primary),
            "selected" => Some(Self::Selected),
            _ => None,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Primary => "primary",
            Self::Selected => "selected",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DockMonitorMode {
    Primary,
    Selected,
    FollowCursor,
}

impl DockMonitorMode {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "primary" => Some(Self::Primary),
            "selected" => Some(Self::Selected),
            "cursor" => Some(Self::FollowCursor),
            _ => None,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Primary => "primary",
            Self::Selected => "selected",
            Self::FollowCursor => "cursor",
        }
    }
}

impl BarStyle {
    pub fn parse(s: &str) -> Option<BarStyle> {
        match s.trim().to_ascii_lowercase().as_str() {
            "light" | "terang" => Some(BarStyle::Light),
            "dark" | "gelap" => Some(BarStyle::Dark),
            _ => None,
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            BarStyle::Light => "light",
            BarStyle::Dark => "dark",
        }
    }
}

pub const ACCENT_MULTI: u8 = 255;

pub const ACCENTS: [[u8; 3]; 8] = [
    [10, 132, 255],
    [175, 82, 222],
    [255, 55, 95],
    [255, 69, 58],
    [255, 149, 10],
    [255, 204, 0],
    [48, 209, 88],
    [142, 142, 147],
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconStyle {
    Default,
    Dark,
    Clear,
    Tinted,
}

impl IconStyle {
    pub fn parse(s: &str) -> Option<IconStyle> {
        match s.trim().to_ascii_lowercase().as_str() {
            "default" | "bawaan" => Some(IconStyle::Default),
            "dark" | "gelap" => Some(IconStyle::Dark),
            "clear" | "bening" => Some(IconStyle::Clear),
            "tinted" | "berwarna" => Some(IconStyle::Tinted),
            _ => None,
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            IconStyle::Default => "default",
            IconStyle::Dark => "dark",
            IconStyle::Clear => "clear",
            IconStyle::Tinted => "tinted",
        }
    }
}

pub fn round_factor(round: u8) -> f32 {
    0.2 + 1.6 * (round.min(100) as f32 / 100.0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HotAction {
    None,
    Mission,
    Launchpad,
    Desktop,
    Stage,
    Notifications,
    Lock,
    SnapLeft,
    SnapRight,
    SnapMaximize,
    SnapCenter,
}

impl HotAction {
    pub const ALL: [HotAction; 11] = [
        HotAction::None,
        HotAction::Mission,
        HotAction::Launchpad,
        HotAction::Desktop,
        HotAction::Stage,
        HotAction::Notifications,
        HotAction::Lock,
        HotAction::SnapLeft,
        HotAction::SnapRight,
        HotAction::SnapMaximize,
        HotAction::SnapCenter,
    ];

    pub fn parse(s: &str) -> Option<HotAction> {
        Self::ALL
            .into_iter()
            .find(|a| a.key() == s.trim().to_ascii_lowercase())
    }
    pub fn key(self) -> &'static str {
        match self {
            HotAction::None => "none",
            HotAction::Mission => "mission",
            HotAction::Launchpad => "launchpad",
            HotAction::Desktop => "desktop",
            HotAction::Stage => "stage",
            HotAction::Notifications => "notifications",
            HotAction::Lock => "lock",
            HotAction::SnapLeft => "snap_left",
            HotAction::SnapRight => "snap_right",
            HotAction::SnapMaximize => "snap_maximize",
            HotAction::SnapCenter => "snap_center",
        }
    }
    pub fn next(self) -> HotAction {
        let i = Self::ALL.iter().position(|a| *a == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ShortText {
    len: u8,
    buf: [u8; 96],
}

impl ShortText {
    pub const EMPTY: ShortText = ShortText {
        len: 0,
        buf: [0; 96],
    };

    pub fn new(s: &str) -> ShortText {
        let clean: String = s.chars().filter(|c| !c.is_control()).collect();
        let clean = clean.trim();
        let mut end = clean.len().min(96);
        while !clean.is_char_boundary(end) {
            end -= 1;
        }
        let mut buf = [0u8; 96];
        buf[..end].copy_from_slice(&clean.as_bytes()[..end]);
        ShortText {
            len: end as u8,
            buf,
        }
    }

    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.buf[..self.len as usize]).unwrap_or("")
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

impl Default for ShortText {
    fn default() -> Self {
        ShortText::EMPTY
    }
}

impl std::fmt::Debug for ShortText {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", self.as_str())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    pub takeover: bool,
    pub dock: Behavior,
    pub notch: Behavior,
    pub blur: u8,
    pub style: BlurStyle,
    pub transparency: u8,
    pub theme: Theme,
    pub lang: Lang,
    pub dock_material: Material,
    pub dock_round: u8,
    pub notch_material: Material,
    pub notch_round: u8,
    pub autostart: bool,
    pub dock_size: u8,
    pub dock_gap: u8,
    pub dock_zoom: u8,
    pub dock_margin: u8,
    pub anim: bool,
    pub refraction: bool,
    pub dock_enabled: bool,
    pub notch_enabled: bool,
    pub notch_hover_open: bool,
    pub win_shadow: bool,
    pub menubar: bool,
    pub menubar_behavior: Behavior,
    pub clock_24h: bool,
    pub menubar_glass: bool,
    pub menubar_material: bool,
    pub menubar_style: BarStyle,
    pub hot: [HotAction; 4],
    pub stage: bool,
    pub switcher: bool,
    pub stage_right: bool,
    pub stage_size: u8,
    pub stage_gap: u8,
    pub stage_count: u8,
    pub stage_speed: u8,
    pub stage_desktop_click: bool,
    pub stage_media: bool,
    pub stage_icons: u8,
    pub stage_titles: bool,
    pub hide_desktop_icons: bool,
    pub dock_plates: bool,
    pub above_fullscreen: bool,
    pub clipboard_history: bool,
    pub clipboard_save_pins: bool,
    pub clipboard_images: bool,
    pub icon_style: IconStyle,
    pub icon_tint: u8,
    pub accent: u8,
    pub icon_variant: u8,
    pub min_effect: u8,
    pub notch_idle: u8,
    pub greet_name: ShortText,
    pub greet_text: ShortText,
    pub lyrics_compact: bool,
    pub lyrics_online: bool,
    pub lyrics_highlight: u8,
    pub lyrics_local: bool,
    pub notch_downloads: bool,
    pub notch_send: bool,
    pub mac_shortcuts: bool,
    pub downloads_stack: bool,
    pub recent_apps: bool,
    pub icon_pack: bool,
    pub ui_scale: u8,
    pub notch_island: bool,
    pub material: crate::material::MaterialParams,
    pub widget_style: u8,
    pub game_hotkey: crate::gamemode::GameHotkey,
    pub game_mode: bool,
    pub game_mode_auto: bool,
    pub desktop_tiles: bool,
    pub battery_pct: u8,
    pub key_osd: bool,
    pub monitor_scope: MonitorScope,
    pub selected_monitor: ShortText,
    pub dock_monitor_mode: DockMonitorMode,
    pub update_check: bool,
    pub update_prompted: bool,
    pub update_last_check: u64,
    pub update_skip_version: ShortText,
    pub update_last_status: ShortText,
    pub weather_enabled: bool,
    pub weather_latitude: ShortText,
    pub weather_longitude: ShortText,
    pub weather_fahrenheit: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            takeover: true,
            dock: Behavior::Smart,
            notch: Behavior::Fixed,
            blur: 100,
            style: BlurStyle::Clear,
            transparency: 50,
            theme: Theme::Auto,
            lang: Lang::Id,
            dock_material: Material::Glass,
            dock_round: 62,
            notch_material: Material::Black,
            notch_round: 60,
            autostart: false,
            dock_size: 48,
            dock_gap: 8,
            dock_zoom: 184,
            dock_margin: 8,
            anim: true,
            refraction: true,
            dock_enabled: true,
            notch_enabled: true,
            notch_hover_open: true,
            win_shadow: true,
            menubar: true,
            menubar_behavior: Behavior::Fixed,
            clock_24h: false,
            menubar_glass: false,
            menubar_material: true,
            menubar_style: BarStyle::Dark,
            hot: [HotAction::None; 4],
            stage: false,
            switcher: true,
            stage_right: false,
            stage_size: 152,
            stage_gap: 20,
            stage_count: 6,
            stage_speed: 100,
            stage_desktop_click: true,
            stage_media: false,
            stage_icons: 2,
            stage_titles: true,
            hide_desktop_icons: true,
            dock_plates: true,
            above_fullscreen: false,
            clipboard_history: true,
            clipboard_save_pins: false,
            clipboard_images: false,
            icon_style: IconStyle::Default,
            icon_tint: 0,
            accent: 0,
            icon_variant: 1,
            min_effect: 0,
            notch_idle: 0,
            greet_name: ShortText::EMPTY,
            greet_text: ShortText::EMPTY,
            lyrics_compact: true,
            lyrics_online: true,
            lyrics_highlight: 0,
            lyrics_local: false,
            notch_downloads: true,
            notch_send: true,
            mac_shortcuts: true,
            downloads_stack: true,
            recent_apps: false,
            icon_pack: true,
            ui_scale: 100,
            notch_island: false,
            material: crate::material::Style::Glass.preset(),
            widget_style: 0,
            game_hotkey: Default::default(),
            game_mode: false,
            game_mode_auto: false,
            desktop_tiles: false,
            battery_pct: 2,
            key_osd: true,
            monitor_scope: MonitorScope::Primary,
            selected_monitor: ShortText::EMPTY,
            dock_monitor_mode: DockMonitorMode::Primary,
            update_check: false,
            update_prompted: false,
            update_last_check: 0,
            update_skip_version: ShortText::EMPTY,
            update_last_status: ShortText::EMPTY,
            weather_enabled: false,
            weather_latitude: ShortText::EMPTY,
            weather_longitude: ShortText::EMPTY,
            weather_fahrenheit: false,
        }
    }
}

impl Settings {
    pub fn parse(text: &str) -> Settings {
        let mut s = Settings::default();
        let mut legacy_glass = false;
        for line in text.trim_start_matches('\u{feff}').lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let (k, v) = (k.trim(), v.trim());
            match k {
                "takeover" => {
                    if let Some(b) = parse_bool(v) {
                        s.takeover = b;
                    }
                }
                "dock" => s.dock = Behavior::parse(v).unwrap_or(s.dock),
                "notch" => s.notch = Behavior::parse(v).unwrap_or(s.notch),
                "blur" => {
                    s.blur = v
                        .parse::<i32>()
                        .map(|n| n.clamp(0, 100) as u8)
                        .unwrap_or(s.blur)
                }
                "style" => {}
                "transparency" => {
                    s.transparency = v
                        .parse::<i32>()
                        .map(|n| n.clamp(0, 100) as u8)
                        .unwrap_or(s.transparency)
                }
                "theme" => s.theme = Theme::parse(v).unwrap_or(s.theme),
                "lang" => s.lang = Lang::parse(v).unwrap_or(s.lang),
                "dock_material" => s.dock_material = Material::parse(v).unwrap_or(s.dock_material),
                "notch_material" => {
                    s.notch_material = Material::parse(v).unwrap_or(s.notch_material)
                }
                "dock_round" => {
                    s.dock_round = v
                        .parse::<i32>()
                        .map(|n| n.clamp(0, 100) as u8)
                        .unwrap_or(s.dock_round)
                }
                "notch_round" => {
                    s.notch_round = v
                        .parse::<i32>()
                        .map(|n| n.clamp(0, 100) as u8)
                        .unwrap_or(s.notch_round)
                }
                "dock_size" => {
                    s.dock_size = v
                        .parse::<i32>()
                        .map(|n| n.clamp(32, 72) as u8)
                        .unwrap_or(s.dock_size)
                }
                "dock_gap" => {
                    s.dock_gap = v
                        .parse::<i32>()
                        .map(|n| n.clamp(0, 24) as u8)
                        .unwrap_or(s.dock_gap)
                }
                "dock_zoom" => {
                    s.dock_zoom = v
                        .parse::<i32>()
                        .map(|n| n.clamp(100, 250) as u8)
                        .unwrap_or(s.dock_zoom)
                }
                "dock_margin" => {
                    s.dock_margin = v
                        .parse::<i32>()
                        .map(|n| n.clamp(0, 60) as u8)
                        .unwrap_or(s.dock_margin)
                }
                "dock_enabled" => {
                    if let Some(b) = parse_bool(v) {
                        s.dock_enabled = b;
                    }
                }
                "menubar" => {
                    if let Some(b) = parse_bool(v) {
                        s.menubar = b;
                    }
                }
                "menubar_behavior" => {
                    s.menubar_behavior = Behavior::parse(v).unwrap_or(s.menubar_behavior)
                }
                "hot_tl" => s.hot[0] = HotAction::parse(v).unwrap_or(s.hot[0]),
                "hot_tr" => s.hot[1] = HotAction::parse(v).unwrap_or(s.hot[1]),
                "hot_bl" => s.hot[2] = HotAction::parse(v).unwrap_or(s.hot[2]),
                "hot_br" => s.hot[3] = HotAction::parse(v).unwrap_or(s.hot[3]),
                "switcher" => {
                    if let Some(b) = parse_bool(v) {
                        s.switcher = b;
                    }
                }
                "stage" => {
                    if let Some(b) = parse_bool(v) {
                        s.stage = b;
                    }
                }
                "stage_right" => {
                    if let Some(b) = parse_bool(v) {
                        s.stage_right = b;
                    }
                }
                "stage_desktop_click" => {
                    if let Some(b) = parse_bool(v) {
                        s.stage_desktop_click = b;
                    }
                }
                "icon_style" => s.icon_style = IconStyle::parse(v).unwrap_or(s.icon_style),
                "downloads_stack" => {
                    if let Some(b) = parse_bool(v) {
                        s.downloads_stack = b;
                    }
                }
                "icon_pack" => {
                    if let Some(b) = parse_bool(v) {
                        s.icon_pack = b;
                    }
                }
                "recent_apps" => {}
                "mac_shortcuts" => {
                    if let Some(b) = parse_bool(v) {
                        s.mac_shortcuts = b;
                    }
                }
                "accent" => {
                    s.accent = v
                        .parse::<i32>()
                        .map(|n| {
                            if n == ACCENT_MULTI as i32 {
                                ACCENT_MULTI
                            } else {
                                n.clamp(0, 7) as u8
                            }
                        })
                        .unwrap_or(s.accent)
                }
                "min_effect" => {
                    s.min_effect = v
                        .parse::<i32>()
                        .map(|n| n.clamp(0, 2) as u8)
                        .unwrap_or(s.min_effect)
                }
                "notch_idle" => {
                    s.notch_idle = v
                        .parse::<i32>()
                        .map(|n| n.clamp(0, 2) as u8)
                        .unwrap_or(s.notch_idle)
                }
                "greet_name" => s.greet_name = ShortText::new(v),
                "greet_text" => s.greet_text = ShortText::new(v),
                "lyrics_compact" => {
                    if let Some(b) = parse_bool(v) {
                        s.lyrics_compact = b;
                    }
                }
                "lyrics_online" => {
                    if let Some(b) = parse_bool(v) {
                        s.lyrics_online = b;
                    }
                }
                "lyrics_highlight" => {
                    if let Ok(n) = v.parse::<u8>() {
                        if n <= 2 { s.lyrics_highlight = n; }
                    }
                }
                "lyrics_local" => {
                    if let Some(b) = parse_bool(v) { s.lyrics_local = b; }
                }
                "notch_downloads" => {
                    if let Some(b) = parse_bool(v) {
                        s.notch_downloads = b;
                    }
                }
                "notch_send" => {
                    if let Some(b) = parse_bool(v) {
                        s.notch_send = b;
                    }
                }
                "icon_variant" => {
                    s.icon_variant = v
                        .parse::<i32>()
                        .map(|n| n.clamp(0, 2) as u8)
                        .unwrap_or(s.icon_variant)
                }
                "icon_tint" => {
                    s.icon_tint = v
                        .parse::<i32>()
                        .map(|n| n.clamp(0, 4) as u8)
                        .unwrap_or(s.icon_tint)
                }
                "clipboard_history" => {
                    if let Some(b) = parse_bool(v) {
                        s.clipboard_history = b;
                    }
                }
                "clipboard_save_pins" => {
                    if let Some(b) = parse_bool(v) {
                        s.clipboard_save_pins = b;
                    }
                }
                "clipboard_images" => {
                    if let Some(b) = parse_bool(v) {
                        s.clipboard_images = b;
                    }
                }
                "above_fullscreen" => {
                    if let Some(b) = parse_bool(v) {
                        s.above_fullscreen = b;
                    }
                }
                "dock_plates" => {
                    if let Some(b) = parse_bool(v) {
                        s.dock_plates = b;
                    }
                }
                "hide_desktop_icons" => {
                    if let Some(b) = parse_bool(v) {
                        s.hide_desktop_icons = b;
                    }
                }
                "stage_media" => {
                    if let Some(b) = parse_bool(v) {
                        s.stage_media = b;
                    }
                }
                "stage_titles" => {
                    if let Some(b) = parse_bool(v) {
                        s.stage_titles = b;
                    }
                }
                "stage_size" => {
                    s.stage_size = v
                        .parse::<i32>()
                        .map(|n| n.clamp(70, 260) as u8)
                        .unwrap_or(s.stage_size)
                }
                "stage_gap" => {
                    s.stage_gap = v
                        .parse::<i32>()
                        .map(|n| n.clamp(0, 60) as u8)
                        .unwrap_or(s.stage_gap)
                }
                "stage_count" => {
                    s.stage_count = v
                        .parse::<i32>()
                        .map(|n| n.clamp(2, 10) as u8)
                        .unwrap_or(s.stage_count)
                }
                "stage_speed" => {
                    s.stage_speed = v
                        .parse::<i32>()
                        .map(|n| n.clamp(50, 200) as u8)
                        .unwrap_or(s.stage_speed)
                }
                "stage_icons" => {
                    s.stage_icons = v
                        .parse::<i32>()
                        .map(|n| n.clamp(0, 2) as u8)
                        .unwrap_or(s.stage_icons)
                }
                "menubar_style" => {
                    if matches!(v.to_ascii_lowercase().as_str(), "glass" | "kaca") {
                        legacy_glass = true;
                    } else {
                        s.menubar_style = BarStyle::parse(v).unwrap_or(s.menubar_style);
                    }
                }
                "menubar_material" => {
                    if let Some(b) = parse_bool(v) {
                        s.menubar_material = b;
                    }
                }
                "menubar_glass" => {
                    if let Some(b) = parse_bool(v) {
                        s.menubar_glass = b;
                    }
                }
                "clock_24h" => {
                    if let Some(b) = parse_bool(v) {
                        s.clock_24h = b;
                    }
                }
                "win_shadow" => {
                    if let Some(b) = parse_bool(v) {
                        s.win_shadow = b;
                    }
                }
                "notch_hover_open" => {
                    if let Some(b) = parse_bool(v) {
                        s.notch_hover_open = b;
                    }
                }
                "notch_enabled" => {
                    if let Some(b) = parse_bool(v) {
                        s.notch_enabled = b;
                    }
                }
                "refraction" => {
                    if let Some(b) = parse_bool(v) {
                        s.refraction = b;
                    }
                }
                "anim" => {
                    if let Some(b) = parse_bool(v) {
                        s.anim = b;
                    }
                }
                "ui_scale" => {
                    s.ui_scale = v
                        .trim_end_matches('%')
                        .parse::<i32>()
                        .map(|n| n.clamp(75, 200) as u8)
                        .unwrap_or(s.ui_scale)
                }
                "key_osd" => {
                    if let Some(b) = parse_bool(v) {
                        s.key_osd = b;
                    }
                }
                "monitor_scope" => {
                    s.monitor_scope = MonitorScope::parse(v).unwrap_or(s.monitor_scope)
                }
                "selected_monitor" => s.selected_monitor = ShortText::new(v),
                "dock_monitor_mode" => {
                    s.dock_monitor_mode = DockMonitorMode::parse(v).unwrap_or(s.dock_monitor_mode)
                }
                "update_check" => { if let Some(b) = parse_bool(v) { s.update_check = b; } }
                "game_hotkey" => {if let Some(k)=crate::gamemode::GameHotkey::parse(v){s.game_hotkey=k;}}
                "game_mode" => { if let Some(b) = parse_bool(v) { s.game_mode = b; } }
                "game_mode_trigger" => match v { "auto" => s.game_mode_auto=true, "manual" => s.game_mode_auto=false, _ => {} },
                "desktop_tiles" => { if let Some(b) = parse_bool(v) { s.desktop_tiles = b; } }
                "weather_enabled" => { if let Some(b) = parse_bool(v) { s.weather_enabled = b; } }
                "weather_latitude" => s.weather_latitude = ShortText::new(v),
                "weather_longitude" => s.weather_longitude = ShortText::new(v),
                "weather_fahrenheit" => { if let Some(b) = parse_bool(v) { s.weather_fahrenheit = b; } }
                "update_prompted" => { if let Some(b) = parse_bool(v) { s.update_prompted = b; } }
                "update_last_check" => { if let Ok(n) = v.parse::<u64>() { s.update_last_check = n; } }
                "update_skip_version" => s.update_skip_version = ShortText::new(v),
                "update_last_status" => s.update_last_status = ShortText::new(v),
                "notch_island" => {
                    if let Some(b) = parse_bool(v) {
                        s.notch_island = b;
                    }
                }
                "material_style" => {
                    if let Ok(material) = crate::material::MaterialParams::decode(&format!("version=1\nstyle={}", v.replace('|', "\n"))) {
                        s.material = material;
                    }
                }
                "widget_style" => {
                    s.widget_style = v.parse::<u8>().map(|n| n.min(1)).unwrap_or(s.widget_style)
                }
                "battery_pct" => {
                    s.battery_pct = v.parse::<u8>().map(|n| n.min(2)).unwrap_or(s.battery_pct)
                }
                "autostart" => {
                    if let Some(b) = parse_bool(v) {
                        s.autostart = b;
                    }
                }
                _ => {}
            }
        }
        if legacy_glass {
            s.menubar_glass = false;
        }
        s
    }

    pub fn serialize(&self) -> String {
        format!(
            "# ARCHYT settings\ntakeover={}\ndock={}\nnotch={}\nblur={}\nstyle={}\ntransparency={}\ntheme={}\nlang={}\ndock_material={}\ndock_round={}\nnotch_material={}\nnotch_round={}\nautostart={}\ndock_size={}\ndock_gap={}\ndock_zoom={}\ndock_margin={}\nanim={}\nrefraction={}\ndock_enabled={}\nnotch_enabled={}\nnotch_hover_open={}\nwin_shadow={}\nmenubar={}\nmenubar_behavior={}\nclock_24h={}\nmenubar_glass={}\nhot_tl={}\nhot_tr={}\nhot_bl={}\nhot_br={}\nstage={}\nswitcher={}\nstage_right={}\nstage_size={}\nstage_gap={}\nstage_count={}\nstage_speed={}\nstage_desktop_click={}\nstage_media={}\nstage_icons={}\nstage_titles={}\nhide_desktop_icons={}\nmenubar_style={}\ndock_plates={}\nabove_fullscreen={}\nclipboard_history={}\nclipboard_save_pins={}\nclipboard_images={}\nicon_style={}\nicon_tint={}\naccent={}\nmac_shortcuts={}\ndownloads_stack={}\nrecent_apps={}\nicon_pack={}\nmenubar_material={}\nicon_variant={}\nmin_effect={}\nnotch_idle={}\ngreet_name={}\ngreet_text={}\nlyrics_compact={}\nlyrics_online={}\nlyrics_highlight={}\nlyrics_local={}\nnotch_downloads={}\nnotch_send={}\nui_scale={}\nnotch_island={}\nwidget_style={}\nbattery_pct={}\nkey_osd={}\nmonitor_scope={}\nselected_monitor={}\ndock_monitor_mode={}\nupdate_check={}\nupdate_prompted={}\nupdate_last_check={}\nupdate_skip_version={}\nupdate_last_status={}\nweather_enabled={}\nweather_latitude={}\nweather_longitude={}\nweather_fahrenheit={}\ndesktop_tiles={}\ngame_mode={}\ngame_mode_trigger={}\ngame_hotkey={}\nmaterial_style={}\n",
            self.takeover,
            self.dock.key(),
            self.notch.key(),
            self.blur,
            self.style.key(),
            self.transparency,
            self.theme.key(),
            self.lang.key(),
            self.dock_material.key(),
            self.dock_round,
            self.notch_material.key(),
            self.notch_round,
            self.autostart,
            self.dock_size,
            self.dock_gap,
            self.dock_zoom,
            self.dock_margin,
            self.anim,
            self.refraction,
            self.dock_enabled,
            self.notch_enabled,
            self.notch_hover_open,
            self.win_shadow,
            self.menubar,
            self.menubar_behavior.key(),
            self.clock_24h,
            self.menubar_glass,
            self.hot[0].key(),
            self.hot[1].key(),
            self.hot[2].key(),
            self.hot[3].key(),
            self.stage,
            self.switcher,
            self.stage_right,
            self.stage_size,
            self.stage_gap,
            self.stage_count,
            self.stage_speed,
            self.stage_desktop_click,
            self.stage_media,
            self.stage_icons,
            self.stage_titles,
            self.hide_desktop_icons,
            self.menubar_style.key(),
            self.dock_plates,
            self.above_fullscreen,
            self.clipboard_history,
            self.clipboard_save_pins,
            self.clipboard_images,
            self.icon_style.key(),
            self.icon_tint,
            self.accent,
            self.mac_shortcuts,
            self.downloads_stack,
            self.recent_apps,
            self.icon_pack,
            self.menubar_material,
            self.icon_variant,
            self.min_effect,
            self.notch_idle,
            self.greet_name.as_str(),
            self.greet_text.as_str(),
            self.lyrics_compact,
            self.lyrics_online,
            self.lyrics_highlight,
            self.lyrics_local,
            self.notch_downloads,
            self.notch_send,
            self.ui_scale,
            self.notch_island,
            self.widget_style,
            self.battery_pct,
            self.key_osd,
            self.monitor_scope.key(),
            self.selected_monitor.as_str(),
            self.dock_monitor_mode.key(),
            self.update_check,
            self.update_prompted,
            self.update_last_check,
            self.update_skip_version.as_str(),
            self.update_last_status.as_str(),
            self.weather_enabled,
            self.weather_latitude.as_str(),
            self.weather_longitude.as_str(),
            self.weather_fahrenheit,
            self.desktop_tiles,
            self.game_mode,
            if self.game_mode_auto { "auto" } else { "manual" },
            self.game_hotkey.key(),
            self.material.setting_value()
        )
    }
}

fn parse_bool(v: &str) -> Option<bool> {
    match v.to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => Some(true),
        "false" | "0" | "no" | "off" => Some(false),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub dark: bool,
    pub blur_sigma: f32,
    pub saturation: f32,
    pub tint: [u8; 4],
    pub rim: [u8; 4],
    pub solid: [u8; 4],
    pub highlight: f32,
    pub fg: [u8; 3],
    pub liquify: bool,
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn look(s: &Settings, system_dark: bool, material: Material) -> Look {
    let dark = match (material, s.theme) {
        (Material::Black, _) => true,
        (_, Theme::Auto) => system_dark,
        (_, Theme::Dark) => true,
        (_, Theme::Light) => false,
    };
    let b = s.blur.min(100) as f32 / 100.0;
    let t = s.transparency.min(100) as f32 / 100.0;
    let (sigma_k, sat) = match s.style {
        BlurStyle::Frosted => (1.0, 1.25),
        BlurStyle::Clear => (0.45, 1.05),
        BlurStyle::Vivid => (0.85, 1.9),
    };
    let mut blur_sigma = lerp(1.0, 40.0, b) * sigma_k;
    let mut saturation: f32 = sat;
    let (tr, tg, tb) = if dark {
        (20u8, 20u8, 24u8)
    } else {
        (255, 255, 255)
    };
    let a: f32;
    let highlight: f32;
    let rim: [u8; 4];
    let (mut solid, fg) = if dark {
        ([235u8, 28, 28, 32], [255u8, 255, 255])
    } else {
        ([235, 238, 240, 246], [24, 24, 28])
    };
    let (mut tr, mut tg, mut tb) = (tr, tg, tb);
    match material {
        Material::Glass => {
            a = if dark {
                lerp(120.0, 22.0, t)
            } else {
                lerp(80.0, 18.0, t)
            };
            if !dark {
                (tr, tg, tb) = (226, 231, 240);
            }
            blur_sigma = lerp(1.5, 7.0, b) * sigma_k;
            saturation = saturation.max(1.4);
            rim = [140, 255, 255, 255];
            highlight = 0.35;
        }
        Material::Blur => {
            a = if dark {
                lerp(100.0, 30.0, t)
            } else {
                lerp(120.0, 40.0, t)
            };
            (tr, tg, tb) = if dark { (26, 28, 30) } else { (240, 242, 246) };
            blur_sigma = lerp(8.0, 36.0, b);
            saturation = 1.1;
            rim = if dark {
                [34, 255, 255, 255]
            } else {
                [60, 255, 255, 255]
            };
            highlight = 0.2;
        }
        Material::Black => {
            (tr, tg, tb) = (10, 10, 12);
            a = lerp(255.0, 225.0, t);
            saturation = 1.0;
            blur_sigma *= 0.8;
            rim = [0, 255, 255, 255];
            solid = [255, 10, 10, 12];
            highlight = 0.0;
        }
    }
    let liquify = material == Material::Glass && s.refraction;
    Look {
        dark,
        blur_sigma,
        saturation,
        tint: [a.round() as u8, tr, tg, tb],
        rim,
        solid,
        highlight,
        fg,
        liquify,
    }
}

pub fn bar_look(s: &Settings, system_dark: bool) -> Look {
    let mut t = s.clone();
    match s.menubar_style {
        BarStyle::Light => t.theme = Theme::Light,
        BarStyle::Dark => t.theme = Theme::Dark,
    }
    let mut l = look(&t, system_dark, Material::Glass);
    l.tint[0] = 238;
    l.blur_sigma = l.blur_sigma.min(14.0);
    l.saturation = 1.0;
    l.highlight = 0.25;
    l.rim[0] = l.rim[0].min(60);
    l.liquify = false;
    l
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]

    fn desktop_tiles_are_opt_in_and_round_trip_without_changing_desktop_icons() {
        let previous = Settings::parse("hide_desktop_icons=false\n");
        assert!(!previous.desktop_tiles);
        assert!(!previous.hide_desktop_icons);
        let enabled = Settings::parse("desktop_tiles=true\nhide_desktop_icons=false\n");
        let round_trip = Settings::parse(&enabled.serialize());
        assert!(round_trip.desktop_tiles);
        assert!(!round_trip.hide_desktop_icons);
    }

    #[test]
    fn update_settings_default_off_and_round_trip() {
        let mut s = Settings::parse("takeover=false\n");
        assert!(!s.update_check);
        assert!(!s.update_prompted);
        s.update_check = true;
        s.update_prompted = true;
        s.update_last_check = 1_700_000_000;
        s.update_skip_version = ShortText::new("0.5.0");
        s.update_last_status = ShortText::new("Pembaruan tersedia 0.5.0");
        let again = Settings::parse(&s.serialize());
        assert!(again.update_check && again.update_prompted);
        assert_eq!(again.update_last_check, s.update_last_check);
        assert_eq!(again.update_skip_version.as_str(), "0.5.0");
        assert_eq!(again.update_last_status.as_str(), "Pembaruan tersedia 0.5.0");
    }

    #[test]
    fn bar_styles_force_theme_and_are_denser_than_glass() {
        let mut s = Settings::default();
        s.menubar_style = BarStyle::Light;
        let light = bar_look(&s, true);
        s.menubar_style = BarStyle::Dark;
        let dark = bar_look(&s, false);
        assert!(!light.dark && dark.dark);
        assert!(light.tint[0] >= 230 && dark.tint[0] >= 230);
        assert_eq!(BarStyle::parse("terang"), Some(BarStyle::Light));
        let again = Settings::parse(&s.serialize());
        assert_eq!(again.menubar_style, BarStyle::Dark);
    }

    #[test]
    fn legacy_glass_bar_becomes_transparent_and_light_glass_is_brighter() {
        let s = Settings::parse(
            "menubar_glass=true
menubar_style=glass
",
        );
        assert!(!s.menubar_glass, "latar kaca lama menjadi transparan");
        let mut st = Settings::default();
        st.theme = Theme::Light;
        let light = look(&st, false, Material::Glass);
        st.theme = Theme::Dark;
        let dark = look(&st, false, Material::Glass);
        assert!(
            light.tint[0] >= 40 && light.tint[0] <= 60,
            "kaca terang cukup terang: {}",
            light.tint[0]
        );
        assert!(dark.tint[0] >= 60);
    }

    #[test]
    fn roundtrip() {
        let s = Settings {
            takeover: false,
            dock: Behavior::Smart,
            notch: Behavior::Overlay,
            blur: 12,
            style: BlurStyle::Clear,
            transparency: 90,
            theme: Theme::Light,
            lang: Lang::En,
            clipboard_save_pins: true,
            clipboard_images: true,
            dock_material: Material::Black,
            dock_round: 80,
            notch_material: Material::Glass,
            notch_round: 10,
            autostart: true,
            dock_size: 60,
            dock_gap: 10,
            dock_zoom: 200,
            dock_margin: 30,
            anim: false,
            refraction: false,
            dock_enabled: false,
            notch_enabled: false,
            notch_hover_open: false,
            win_shadow: false,
            menubar: true,
            clock_24h: false,
            menubar_glass: true,
            hot: [
                HotAction::Mission,
                HotAction::Launchpad,
                HotAction::Lock,
                HotAction::Stage,
            ],
            stage: true,
            switcher: false,
            ..Default::default()
        };
        assert_eq!(Settings::parse(&s.serialize()), s);
    }

    #[test]
    fn defaults_show_rail_visor_and_dock() {
        let d = Settings::default();
        assert!(d.takeover && d.menubar && d.notch_enabled && d.dock_enabled && d.notch.reserves());
        assert_eq!(
            (d.dock, d.menubar_style, d.autostart),
            (Behavior::Smart, BarStyle::Dark, false)
        );
    }

    #[test]
    fn dock_metrics_clamped() {
        let s = Settings::parse(
            "dock_size=500
dock_zoom=5
dock_margin=900",
        );
        assert_eq!((s.dock_size, s.dock_zoom, s.dock_margin), (72, 100, 60));
    }

    #[test]
    fn junk_is_ignored_and_clamped() {
        let s = Settings::parse(
            "\u{feff}blur=999\ntransparency=-5\ndock=banana\nwat\ntheme=gelap\n#x=1",
        );
        assert_eq!(s.blur, 100);
        assert_eq!(s.transparency, 0);
        assert_eq!(s.dock, Behavior::Smart);
        assert_eq!(s.theme, Theme::Dark);
    }

    #[test]
    fn behavior_maps_to_policy() {
        assert_eq!(Behavior::Fixed.mode(), Mode::Always);
        assert!(Behavior::Fixed.reserves());
        assert!(!Behavior::Overlay.reserves());
        assert_eq!(Behavior::Overlay.mode(), Mode::Always);
        assert_eq!(Behavior::Smart.mode(), Mode::AutoHide);
        assert!(!Behavior::Smart.reserves());
        for old in ["autohide", "peek", "smart"] {
            assert_eq!(Behavior::parse(old), Some(Behavior::Smart));
        }
    }

    #[test]
    fn materials_differ() {
        let s = Settings::default();
        let g = look(&s, false, Material::Glass);
        let k = look(&s, false, Material::Black);
        assert!(!g.dark && k.dark, "hitam selalu gelap");
        assert!(g.tint[0] < k.tint[0], "alfa: glass < black");
        assert_eq!(Material::parse("clear"), Some(Material::Glass));
    }

    #[test]
    fn round_factor_scales() {
        assert!((round_factor(50) - 1.0).abs() < 1e-6);
        assert!(round_factor(0) < 0.5 && round_factor(100) > 1.5);
    }

    #[test]
    fn blur_material_is_foggier_than_glass_and_follows_theme() {
        let s = Settings::default();
        let glass = look(&s, true, Material::Glass);
        let blur = look(&s, true, Material::Blur);
        assert!(
            blur.blur_sigma > glass.blur_sigma * 1.5,
            "blur {} vs glass {}",
            blur.blur_sigma,
            glass.blur_sigma
        );
        assert!(glass.liquify && !blur.liquify, "Crystal = gaya Liquify");
        assert!(
            glass.blur_sigma <= 7.0 && glass.rim[0] == 140,
            "Liquify: blur tipis, kilau atas 55%"
        );
        let no_refr = Settings {
            refraction: false,
            ..Settings::default()
        };
        assert!(
            !look(&no_refr, true, Material::Glass).liquify,
            "refraksi dimatikan: kaca biasa"
        );
        assert!(blur.dark && !look(&s, false, Material::Blur).dark);
        assert!(
            blur.tint[0] >= 60 && blur.rim[0] > 0 && blur.rim[0] < 60,
            "rim Blur sangat tipis"
        );
        assert_eq!(Material::parse("blur"), Some(Material::Blur));
        assert_eq!(Material::Blur.key(), "blur");
        assert_eq!(Material::ALL.len(), 3);
    }

    #[test]
    fn notch_greeting_settings_round_trip() {
        let s = Settings::parse(
            "notch_idle=1\ngreet_name=  Rani =)  \ngreet_text=Semangat, \u{1F680}!\n",
        );
        assert_eq!(s.notch_idle, 1);
        assert_eq!(s.greet_name.as_str(), "Rani =)");
        let again = Settings::parse(&s.serialize());
        assert_eq!(
            (again.notch_idle, again.greet_name, again.greet_text),
            (1, s.greet_name, s.greet_text)
        );
        assert_eq!(Settings::default().notch_idle, 0);
        assert_eq!(
            Settings::parse(&Settings::parse("notch_idle=2\n").serialize()).notch_idle,
            2,
            "musik & lirik"
        );
        assert_eq!(Settings::parse("notch_idle=9\n").notch_idle, 2);
        let d = Settings::default();
        assert!(
            d.lyrics_compact && d.lyrics_online,
            "lirik online aktif bawaan (keputusan pengguna)"
        );
        let off = Settings::parse(
            &Settings::parse("lyrics_online=false\nlyrics_compact=0\nnotch_downloads=0\n")
                .serialize(),
        );
        assert!(!off.lyrics_online && !off.lyrics_compact && !off.notch_downloads);
        assert!(d.notch_downloads, "unduhan di notch aktif bawaan");
        assert!(d.notch_send, "zona Kirim aktif bawaan");
        assert!(!Settings::parse(&Settings::parse("notch_send=0\n").serialize()).notch_send);
        assert!(Settings::default().greet_name.is_empty());
        assert_eq!(ShortText::new("a\nb").as_str(), "ab");
        let long = "é".repeat(80);
        let t = ShortText::new(&long);
        assert!(t.as_str().len() <= 96 && t.as_str().chars().all(|c| c == 'é'));
    }

    #[test]
    fn multicolor_accent_and_icon_variant_round_trip() {
        let s = Settings::parse("accent=255\nicon_variant=2\n");
        assert_eq!(s.accent, ACCENT_MULTI);
        assert_eq!(s.icon_variant, 2);
        let again = Settings::parse(&s.serialize());
        assert_eq!((again.accent, again.icon_variant), (ACCENT_MULTI, 2));
        assert_eq!(Settings::parse("accent=9\n").accent, 7);
    }

    #[test]
    fn blur_style_option_is_gone_and_always_clear() {
        let s = Settings::parse(
            "style=vivid
menubar_material=true
",
        );
        assert_eq!(s.style, BlurStyle::Clear);
        assert!(s.menubar_material);
        assert!(Settings::default().style == BlurStyle::Clear);
    }

    #[test]
    fn look_responds_to_controls() {
        let mut s = Settings::default();
        let base = look(&s, true, Material::Glass);
        s.blur = 20;
        assert!(look(&s, true, Material::Glass).blur_sigma < base.blur_sigma);
        s = Settings::default();
        s.transparency = 100;
        assert!(look(&s, true, Material::Glass).tint[0] < base.tint[0]);
        s = Settings::default();
        s.theme = Theme::Light;
        assert!(!look(&s, true, Material::Glass).dark);
        s.theme = Theme::Auto;
        assert!(look(&s, true, Material::Glass).dark && !look(&s, false, Material::Glass).dark);
    }

    #[test]
    fn scale_island_and_widget_style_round_trip() {
        let s = Settings::parse("ui_scale=125%\nnotch_island=1\nwidget_style=1\n");
        assert_eq!((s.ui_scale, s.notch_island, s.widget_style), (125, true, 1));
        let again = Settings::parse(&s.serialize());
        assert_eq!(
            (again.ui_scale, again.notch_island, again.widget_style),
            (125, true, 1)
        );
        assert_eq!(Settings::parse("ui_scale=999").ui_scale, 200);
        assert_eq!(Settings::default().ui_scale, 100);
        assert_eq!(
            Settings::parse(&Settings::parse("battery_pct=2").serialize()).battery_pct,
            2
        );
        assert_eq!(Settings::parse("battery_pct=9").battery_pct, 2);
        assert_eq!(Settings::default().battery_pct, 2);
    }

    #[test]
    fn weather_consent_and_coordinates_round_trip_default_off() {
        let default = Settings::default();
        assert!(!default.weather_enabled);
        let configured = Settings {
            weather_enabled: true,
            weather_latitude: ShortText::new("-6.2088"),
            weather_longitude: ShortText::new("106.8456"),
            weather_fahrenheit: true,
            ..default
        };
        assert_eq!(Settings::parse(&configured.serialize()), configured);
    }

    #[test]
    fn lyric_highlight_defaults_to_lines_and_local_folder_is_opt_in() {
        let defaults = Settings::default();
        assert_eq!(defaults.lyrics_highlight, 0);
        assert!(!defaults.lyrics_local);
        let configured = Settings { lyrics_highlight: 2, lyrics_local: true, ..defaults };
        assert_eq!(Settings::parse(&configured.serialize()), configured);
        assert_eq!(Settings::parse("lyrics_highlight=9\n").lyrics_highlight, 0);
    }

    #[test]
    fn menubar_behavior_round_trip() {
        assert_eq!(Settings::default().menubar_behavior, Behavior::Fixed);
        let s = Settings::parse("menubar_behavior=smart\n");
        assert_eq!(s.menubar_behavior, Behavior::Smart);
        assert_eq!(
            Settings::parse(&s.serialize()).menubar_behavior,
            Behavior::Smart
        );
        assert_eq!(
            Settings::parse("menubar_behavior=overlay").menubar_behavior,
            Behavior::Overlay
        );
    }

    #[test]
    fn monitor_selection_defaults_preserve_primary_display_and_round_trips() {
        let defaults = Settings::default();
        assert_eq!(defaults.monitor_scope, MonitorScope::Primary);
        assert!(defaults.selected_monitor.is_empty());

        let selected =
            Settings::parse("monitor_scope=selected\nselected_monitor=\\\\.\\DISPLAY2\n");
        assert_eq!(selected.monitor_scope, MonitorScope::Selected);
        assert_eq!(selected.selected_monitor.as_str(), "\\\\.\\DISPLAY2");
        assert_eq!(Settings::parse(&selected.serialize()), selected);
        assert_eq!(
            Settings::parse("monitor_scope=unknown\n").monitor_scope,
            MonitorScope::Primary
        );
    }
}
