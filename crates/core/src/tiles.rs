use crate::monitor::MonitorRect;
use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

pub const MAX_TILES: usize = 60;
pub const MAX_FOLDER_ITEMS: usize = 30;
pub const MAX_NAME_CHARS: usize = 64;
pub const MAX_PATH_CHARS: usize = 1_024;
pub const MAX_FILE_BYTES: usize = 8 * 1024 * 1024;
pub const MIN_SIDE_DIP: i32 = 56;
pub const MAX_WORK_AREA_PERCENT: i64 = 60;
pub const GRID_DIP: i32 = 8;
pub const ICON_SIZES_PX: [u32; 4] = [32, 64, 128, 256];

pub(crate) const MAX_LINE_BYTES: usize = 6 * 1024;
const MAX_MONITOR_CHARS: usize = 128;
const FORMAT: &str = "format=1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trust {
    Trusted,
    Unconfirmed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileOrigin {
    Local,
    Imported,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TargetKind {
    LocalFile,
    DialogUnc,
    InstalledApp,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppTarget {
    kind: TargetKind,
    value: String,
    trust: Trust,
}

impl AppTarget {
    pub fn from_dialog(path: &str) -> Option<Self> {
        let kind = if path.starts_with(r"\\") {
            TargetKind::DialogUnc
        } else {
            TargetKind::LocalFile
        };
        Self::checked(path, kind, Trust::Trusted)
    }

    pub fn from_installed_app(path: &str) -> Option<Self> {
        Self::checked(path, TargetKind::InstalledApp, Trust::Trusted)
            .or_else(|| Self::checked(path, TargetKind::LocalFile, Trust::Trusted))
    }

    pub fn from_local_file(path: &str) -> Option<Self> {
        Self::checked(path, TargetKind::LocalFile, Trust::Unconfirmed)
    }

    pub fn value(&self) -> &str {
        &self.value
    }

    pub fn trust(&self) -> Trust {
        self.trust
    }

    pub fn confirm(&mut self) {
        self.trust = Trust::Trusted;
    }

    pub fn is_unc(&self) -> bool {
        self.kind == TargetKind::DialogUnc
    }

    fn checked(value: &str, kind: TargetKind, trust: Trust) -> Option<Self> {
        if value.chars().count() > MAX_PATH_CHARS || value.chars().any(hidden_char) {
            return None;
        }
        let valid = match kind {
            TargetKind::LocalFile => valid_file_path(value, false),
            TargetKind::DialogUnc => valid_file_path(value, true),
            TargetKind::InstalledApp => valid_app_id(value),
        };
        valid.then(|| Self {
            value: value.into(),
            kind,
            trust,
        })
    }
}

fn hidden_char(ch: char) -> bool {
    ch.is_control()
        || matches!(ch, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{206f}')
}

pub fn sanitize_name(name: &str) -> String {
    let cleaned: String = name.chars().filter(|ch| !hidden_char(*ch)).collect();
    cleaned.trim().chars().take(MAX_NAME_CHARS).collect()
}

fn valid_component(value: &str) -> bool {
    !value.is_empty()
        && !value.starts_with(' ')
        && !value.ends_with([' ', '.'])
        && !value.contains([':', '?', '*', '"', '<', '>', '|', '/'])
        && !is_device_name(value)
}

fn is_device_name(value: &str) -> bool {
    let first = value.split('.').next().unwrap_or_default().trim_end();
    let name = first.to_ascii_uppercase();
    matches!(
        name.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || ["COM", "LPT"].iter().any(|prefix| {
        name.strip_prefix(prefix).is_some_and(|suffix| {
            matches!(
                suffix,
                "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
    })
}

fn valid_file_path(path: &str, unc: bool) -> bool {
    let mut components = if unc {
        let Some(rest) = path.strip_prefix(r"\\") else {
            return false;
        };
        let mut components = rest.split('\\');
        if !components.next().is_some_and(valid_component)
            || !components.next().is_some_and(valid_component)
        {
            return false;
        }
        components
    } else {
        let [drive, b':', b'\\', ..] = path.as_bytes() else {
            return false;
        };
        if !drive.is_ascii_alphabetic() {
            return false;
        }
        path[3..].split('\\')
    };
    let Some(file) = components.next_back() else {
        return false;
    };
    valid_component(file)
        && file.rsplit_once('.').is_some_and(|(stem, extension)| {
            !stem.is_empty()
                && (extension.eq_ignore_ascii_case("exe") || extension.eq_ignore_ascii_case("lnk"))
        })
        && components.all(valid_component)
}

fn valid_app_id(path: &str) -> bool {
    const PREFIX: &str = "shell:AppsFolder\\";
    let Some((prefix, id)) = path.get(..PREFIX.len()).zip(path.get(PREFIX.len()..)) else {
        return false;
    };
    prefix.eq_ignore_ascii_case(PREFIX)
        && id.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
        && id.split('!').count() <= 2
        && id.split('!').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"._-{}".contains(&c))
        })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderItem {
    name: String,
    pub app: AppTarget,
}

impl FolderItem {
    pub fn new(name: &str, app: AppTarget) -> Option<Self> {
        let name = sanitize_name(name);
        (!name.is_empty()).then_some(Self { name, app })
    }

    pub fn name(&self) -> &str {
        &self.name
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Folder {
    items: Vec<FolderItem>,
}

impl Folder {
    pub fn items(&self) -> &[FolderItem] {
        &self.items
    }

    pub fn items_mut(&mut self) -> &mut [FolderItem] {
        &mut self.items
    }

    pub fn push(&mut self, item: FolderItem) -> bool {
        if self.items.len() >= MAX_FOLDER_ITEMS {
            return false;
        }
        self.items.push(item);
        true
    }

    pub fn remove(&mut self, index: usize) -> Option<FolderItem> {
        (index < self.items.len()).then(|| self.items.remove(index))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TileKind {
    App(AppTarget),
    Folder(Folder),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tile {
    id: u64,
    name: String,
    monitor: String,
    pub kind: TileKind,
    pub bounds: Rect,
}

impl Tile {
    pub fn new(
        id: u64,
        name: &str,
        monitor: &str,
        mut bounds: Rect,
        kind: TileKind,
    ) -> Option<Self> {
        let name = sanitize_name(name);
        if id == 0
            || name.is_empty()
            || !valid_monitor(monitor)
            || bounds.width <= 0
            || bounds.height <= 0
        {
            return None;
        }
        bounds.width = bounds.width.max(MIN_SIDE_DIP);
        bounds.height = bounds.height.max(MIN_SIDE_DIP);
        Some(Self {
            id,
            name,
            monitor: monitor.into(),
            kind,
            bounds,
        })
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn monitor(&self) -> &str {
        &self.monitor
    }

    pub fn rename(&mut self, name: &str) -> bool {
        let name = sanitize_name(name);
        if name.is_empty() {
            return false;
        }
        self.name = name;
        true
    }

    pub fn set_monitor(&mut self, monitor: &str) -> bool {
        if !valid_monitor(monitor) {
            return false;
        }
        self.monitor = monitor.into();
        true
    }
}

fn valid_monitor(monitor: &str) -> bool {
    monitor.chars().count() <= MAX_MONITOR_CHARS && !monitor.chars().any(hidden_char)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileError {
    TooLarge,
    InvalidHeader,
    UnsupportedVersion,
    InvalidTileSet,
}

const FIELDS: &[&str] = &[
    "id", "name", "monitor", "x", "y", "w", "h", "kind", "owner", "target", "value", "trust",
];

fn fields<'a>(record: impl Iterator<Item = &'a str>) -> Option<HashMap<&'a str, &'a str>> {
    let mut values = HashMap::new();
    for field in record {
        let (key, value) = field.split_once('=')?;
        if FIELDS.contains(&key) && values.insert(key, value).is_some() {
            return None;
        }
    }
    Some(values)
}

fn unescape(value: &str) -> Option<String> {
    let mut data = value.bytes();
    let mut out = Vec::with_capacity(value.len());
    while let Some(byte) = data.next() {
        if byte == b'%' {
            let high = (data.next()? as char).to_digit(16)?;
            let low = (data.next()? as char).to_digit(16)?;
            out.push((high * 16 + low) as u8);
        } else {
            out.push(byte);
        }
    }
    String::from_utf8(out).ok()
}

fn escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        if ch == '%' || ch.is_ascii_control() {
            let _ = write!(out, "%{:02X}", u32::from(ch));
        } else {
            out.push(ch);
        }
    }
    out
}

fn read_app(values: &HashMap<&str, &str>, origin: FileOrigin) -> Option<AppTarget> {
    let kind = match *values.get("target")? {
        "file" => TargetKind::LocalFile,
        "apps" => TargetKind::InstalledApp,
        "dialog-unc" if origin == FileOrigin::Local => TargetKind::DialogUnc,
        _ => return None,
    };
    let trust = if origin == FileOrigin::Local && values.get("trust") == Some(&"trusted") {
        Trust::Trusted
    } else {
        Trust::Unconfirmed
    };
    // Only the local store can restore a prior UNC selection made by the dialog.
    if kind == TargetKind::DialogUnc && trust != Trust::Trusted {
        return None;
    }
    AppTarget::checked(&unescape(values.get("value")?)?, kind, trust)
}

fn read_tile(values: &HashMap<&str, &str>, origin: FileOrigin) -> Option<Tile> {
    let kind = match *values.get("kind")? {
        "app" => TileKind::App(read_app(values, origin)?),
        "folder" => TileKind::Folder(Folder::default()),
        _ => return None,
    };
    Tile::new(
        values.get("id")?.parse().ok()?,
        &unescape(values.get("name")?)?,
        &unescape(values.get("monitor").copied().unwrap_or_default())?,
        Rect {
            x: values.get("x")?.parse().ok()?,
            y: values.get("y")?.parse().ok()?,
            width: values.get("w")?.parse().ok()?,
            height: values.get("h")?.parse().ok()?,
        },
        kind,
    )
}

fn records(bytes: &[u8]) -> impl Iterator<Item = (&str, HashMap<&str, &str>)> {
    bytes.split(|&byte| byte == b'\n').filter_map(|line| {
        if line.len() > MAX_LINE_BYTES {
            return None;
        }
        let line = std::str::from_utf8(line).ok()?.trim_end_matches('\r');
        let mut parts = line.split('\t');
        let tag = parts.next()?;
        matches!(tag, "tile" | "item").then_some(())?;
        Some((tag, fields(parts)?))
    })
}

/// Parses one record at a time. An invalid UTF-8 record does not discard valid neighbors.
pub fn parse(bytes: &[u8], origin: FileOrigin) -> Result<Vec<Tile>, FileError> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err(FileError::TooLarge);
    }
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    if bytes.iter().all(u8::is_ascii_whitespace) {
        return Ok(Vec::new());
    }
    let head = bytes
        .splitn(2, |&byte| byte == b'\n')
        .next()
        .unwrap_or_default();
    let head = head.strip_suffix(b"\r").unwrap_or(head);
    if head != FORMAT.as_bytes() {
        return Err(if head.starts_with(b"format=") {
            FileError::UnsupportedVersion
        } else {
            FileError::InvalidHeader
        });
    }

    let mut tiles = Vec::new();
    let mut ids = HashMap::new();
    for (_, values) in records(bytes).filter(|(tag, _)| *tag == "tile") {
        if tiles.len() == MAX_TILES {
            break;
        }
        if let Some(tile) = read_tile(&values, origin) {
            if let std::collections::hash_map::Entry::Vacant(entry) = ids.entry(tile.id) {
                entry.insert(tiles.len());
                tiles.push(tile);
            }
        }
    }

    for (_, values) in records(bytes).filter(|(tag, _)| *tag == "item") {
        let Some(owner) = values.get("owner").and_then(|id| id.parse::<u64>().ok()) else {
            continue;
        };
        let Some(&index) = ids.get(&owner) else {
            continue;
        };
        let TileKind::Folder(folder) = &mut tiles[index].kind else {
            continue;
        };
        if folder.items.len() == MAX_FOLDER_ITEMS {
            continue;
        }
        if let Some(item) = read_app(&values, origin)
            .and_then(|app| FolderItem::new(&unescape(values.get("name")?)?, app))
        {
            folder.push(item);
        }
    }
    Ok(tiles)
}

fn write_app(out: &mut String, app: &AppTarget) {
    let kind = match app.kind {
        TargetKind::LocalFile => "file",
        TargetKind::DialogUnc => "dialog-unc",
        TargetKind::InstalledApp => "apps",
    };
    let trust = match app.trust {
        Trust::Trusted => "trusted",
        Trust::Unconfirmed => "unconfirmed",
    };
    let _ = write!(
        out,
        "\ttarget={kind}\tvalue={}\ttrust={trust}",
        escape(&app.value)
    );
}

pub fn serialize(tiles: &[Tile]) -> Result<String, FileError> {
    let mut ids = HashSet::new();
    if tiles.len() > MAX_TILES
        || tiles.iter().any(|t| {
            !ids.insert(t.id) || t.bounds.width < MIN_SIDE_DIP || t.bounds.height < MIN_SIDE_DIP
        })
    {
        return Err(FileError::InvalidTileSet);
    }
    let mut out = format!("{FORMAT}\n");
    for tile in tiles {
        let r = tile.bounds;
        let kind = match tile.kind {
            TileKind::App(_) => "app",
            TileKind::Folder(_) => "folder",
        };
        let _ = write!(
            out,
            "tile\tid={}\tkind={kind}\tname={}\tmonitor={}\tx={}\ty={}\tw={}\th={}",
            tile.id,
            escape(&tile.name),
            escape(&tile.monitor),
            r.x,
            r.y,
            r.width,
            r.height
        );
        if let TileKind::App(app) = &tile.kind {
            write_app(&mut out, app);
        }
        out.push('\n');
        if let TileKind::Folder(folder) = &tile.kind {
            for item in folder.items() {
                let _ = write!(out, "item\towner={}\tname={}", tile.id, escape(&item.name));
                write_app(&mut out, &item.app);
                out.push('\n');
            }
        }
    }
    if out.len() > MAX_FILE_BYTES {
        return Err(FileError::TooLarge);
    }
    Ok(out)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub width: i32,
    pub height: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle {
    TopLeft,
    Top,
    TopRight,
    Right,
    BottomRight,
    Bottom,
    BottomLeft,
    Left,
}

fn maximum_side(start: i32, end: i32) -> Option<i32> {
    let max = (i64::from(end) - i64::from(start)) * MAX_WORK_AREA_PERCENT / 100;
    (max >= i64::from(MIN_SIDE_DIP)).then(|| max.min(i64::from(i32::MAX)) as i32)
}

pub fn clamp_size(size: Size, work: MonitorRect) -> Option<Size> {
    let max_width = maximum_side(work.left, work.right)?;
    let max_height = maximum_side(work.top, work.bottom)?;
    Some(Size {
        width: size.width.clamp(MIN_SIDE_DIP, max_width),
        height: size.height.clamp(MIN_SIDE_DIP, max_height),
    })
}

pub fn fit_in_work_area(rect: Rect, work: MonitorRect) -> Option<Rect> {
    let size = clamp_size(
        Size {
            width: rect.width,
            height: rect.height,
        },
        work,
    )?;
    Some(Rect {
        x: rect.x.clamp(work.left, work.right - size.width),
        y: rect.y.clamp(work.top, work.bottom - size.height),
        width: size.width,
        height: size.height,
    })
}

#[derive(Clone, Copy)]
enum AxisDrag {
    Start,
    End,
    Neither,
}

fn resize_axis(
    start: i32,
    length: i32,
    low: i32,
    high: i32,
    delta: i32,
    edge: AxisDrag,
) -> (i32, i32) {
    let start = i64::from(start);
    let end = start + i64::from(length);
    let delta = i64::from(delta);
    let min = i64::from(MIN_SIDE_DIP);
    let low = i64::from(low);
    let high = i64::from(high);
    let max = ((high - low) * MAX_WORK_AREA_PERCENT / 100).min(i64::from(i32::MAX));

    // Normalize first in resize_from_handle so both clamp intervals are valid.
    let (start, end) = match edge {
        AxisDrag::Start => ((start + delta).clamp(low.max(end - max), end - min), end),
        AxisDrag::End => (
            start,
            (end + delta).clamp(start + min, high.min(start + max)),
        ),
        AxisDrag::Neither => (start, end),
    };
    (start as i32, (end - start) as i32)
}

pub fn resize_from_handle(
    rect: Rect,
    handle: Handle,
    delta: Point,
    work: MonitorRect,
) -> Option<Rect> {
    let base = fit_in_work_area(rect, work)?;
    let (horizontal, vertical) = match handle {
        Handle::TopLeft => (AxisDrag::Start, AxisDrag::Start),
        Handle::Top => (AxisDrag::Neither, AxisDrag::Start),
        Handle::TopRight => (AxisDrag::End, AxisDrag::Start),
        Handle::Right => (AxisDrag::End, AxisDrag::Neither),
        Handle::BottomRight => (AxisDrag::End, AxisDrag::End),
        Handle::Bottom => (AxisDrag::Neither, AxisDrag::End),
        Handle::BottomLeft => (AxisDrag::Start, AxisDrag::End),
        Handle::Left => (AxisDrag::Start, AxisDrag::Neither),
    };
    let (x, width) = resize_axis(
        base.x, base.width, work.left, work.right, delta.x, horizontal,
    );
    let (y, height) = resize_axis(
        base.y,
        base.height,
        work.top,
        work.bottom,
        delta.y,
        vertical,
    );
    Some(Rect {
        x,
        y,
        width,
        height,
    })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Snap {
    #[default]
    Off,
    Grid,
}

pub fn snap(point: Point, origin: Point, mode: Snap) -> Point {
    if mode == Snap::Off {
        return point;
    }
    let grid = i64::from(GRID_DIP);
    let axis = |position: i32, origin: i32| {
        let origin = i64::from(origin);
        let relative = i64::from(position) - origin;
        let lower = relative.div_euclid(grid) * grid + origin;
        let upper = lower + grid;
        let nearest = if relative.rem_euclid(grid) < grid / 2 {
            lower
        } else {
            upper
        };
        // Keep the result on the grid even at the edge of the signed coordinate range.
        let representable = if nearest > i64::from(i32::MAX) {
            lower
        } else if nearest < i64::from(i32::MIN) {
            upper
        } else {
            nearest
        };
        representable as i32
    };
    Point {
        x: axis(point.x, origin.x),
        y: axis(point.y, origin.y),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Monitor<'a> {
    pub device: &'a str,
    pub primary: bool,
    pub work_px: MonitorRect,
    pub dpi: (u32, u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement<'a> {
    pub monitor: &'a str,
    pub bounds_dip: Rect,
    pub bounds_px: MonitorRect,
}

fn usable_dpi(dpi: u32) -> i64 {
    if dpi == 0 {
        96
    } else {
        i64::from(dpi)
    }
}

pub fn dip_to_px(dip: i32, dpi: u32) -> i32 {
    let scaled = i64::from(dip) * usable_dpi(dpi);
    let rounded = if scaled >= 0 {
        (scaled + 48) / 96
    } else {
        (scaled - 48) / 96
    };
    rounded.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

pub fn px_to_dip(px: i32, dpi: u32) -> i32 {
    let dpi = usable_dpi(dpi);
    let scaled = i64::from(px) * 96;
    let rounded = if scaled >= 0 {
        (scaled + dpi / 2) / dpi
    } else {
        (scaled - dpi / 2) / dpi
    };
    rounded.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

/// Returns the monitor's usable rectangle in work-area-relative DIP.
pub fn work_area_dip(work: MonitorRect, dpi: (u32, u32)) -> MonitorRect {
    let extent = |start: i32, end: i32, dpi: u32| {
        let dip = (i64::from(end) - i64::from(start)) * 96 / usable_dpi(dpi);
        dip.clamp(0, i64::from(i32::MAX)) as i32
    };
    MonitorRect {
        left: 0,
        top: 0,
        right: extent(work.left, work.right, dpi.0),
        bottom: extent(work.top, work.bottom, dpi.1),
    }
}

/// Find a free starting rectangle by trying the work-area margin and the edges
/// of existing tiles. The number of candidates is bounded by MAX_TILES.
pub fn initial_position(size: Size, work: MonitorRect, occupied: &[Rect]) -> Option<Rect> {
    const MARGIN: i32 = 12;
    let bounds = fit_in_work_area(
        Rect {
            x: work.left.saturating_add(MARGIN),
            y: work.top.saturating_add(MARGIN),
            width: size.width,
            height: size.height,
        },
        work,
    )?;
    let occupied = &occupied[..occupied.len().min(MAX_TILES)];
    let mut columns = vec![bounds.x];
    let mut rows = vec![bounds.y];
    for rect in occupied {
        let edge_x = rect.x.saturating_add(rect.width).saturating_add(MARGIN);
        let edge_y = rect.y.saturating_add(rect.height).saturating_add(MARGIN);
        if edge_x >= work.left && edge_x <= work.right - bounds.width {
            columns.push(edge_x);
        }
        if edge_y >= work.top && edge_y <= work.bottom - bounds.height {
            rows.push(edge_y);
        }
    }
    columns.sort_unstable();
    columns.dedup();
    rows.sort_unstable();
    rows.dedup();
    for y in rows {
        for &x in &columns {
            let candidate = Rect { x, y, ..bounds };
            if occupied.iter().all(|r| !rects_overlap(candidate, *r)) {
                return Some(candidate);
            }
        }
    }
    // A packed desktop still accepts the tile at a visible location.
    Some(bounds)
}

fn rects_overlap(a: Rect, b: Rect) -> bool {
    let within = |a: i32, aw: i32, b: i32, bw: i32| {
        i64::from(a) < i64::from(b) + i64::from(bw) && i64::from(b) < i64::from(a) + i64::from(aw)
    };
    within(a.x, a.width, b.x, b.width) && within(a.y, a.height, b.y, b.height)
}

/// Place a work-area-relative DIP rect on its saved monitor or on a usable fallback.
pub fn place_tile<'a>(tile: &Tile, monitors: &[Monitor<'a>]) -> Option<Placement<'a>> {
    let place = |monitor: &Monitor<'a>| {
        if !monitor.work_px.is_valid() {
            return None;
        }
        let r = monitor.work_px;
        let (dpi_x, dpi_y) = monitor.dpi;
        let bounds_dip = fit_in_work_area(tile.bounds, work_area_dip(r, (dpi_x, dpi_y)))?;
        // Convert edges once to keep the rounded pixel rect inside the monitor's work area.
        let edge = |origin: i32, limit: i32, dip: i32, dpi: u32| {
            (i64::from(origin) + (i64::from(dip) * usable_dpi(dpi) + 48) / 96).min(i64::from(limit))
                as i32
        };
        let bounds_px = MonitorRect {
            left: edge(r.left, r.right, bounds_dip.x, dpi_x),
            top: edge(r.top, r.bottom, bounds_dip.y, dpi_y),
            right: edge(r.left, r.right, bounds_dip.x + bounds_dip.width, dpi_x),
            bottom: edge(r.top, r.bottom, bounds_dip.y + bounds_dip.height, dpi_y),
        };
        bounds_px.is_valid().then_some(Placement {
            monitor: monitor.device,
            bounds_dip,
            bounds_px,
        })
    };
    if let Some(saved) = monitors
        .iter()
        .find(|m| !tile.monitor.is_empty() && m.device.eq_ignore_ascii_case(tile.monitor()))
    {
        return place(saved);
    }
    monitors
        .iter()
        .filter(|m| m.primary)
        .find_map(place)
        .or_else(|| monitors.iter().find_map(place))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IconLayout {
    pub icon: Rect,
    pub label: Option<Rect>,
}

fn scale_percent(value: i32, percent: i64) -> i32 {
    (i64::from(value) * percent / 100) as i32
}

pub fn icon_layout(size: Size) -> Option<IconLayout> {
    if size.width <= 0 || size.height <= 0 {
        return None;
    }
    let label = (size.width >= 96 && size.height >= 84).then(|| Rect {
        x: 6,
        y: size.height - 24,
        width: size.width - 12,
        height: 20,
    });
    let available_height = label.map_or(size.height, |label| label.y);
    let side = scale_percent(size.width.min(size.height), 60)
        .max(1)
        .min(available_height);
    Some(IconLayout {
        icon: Rect {
            x: (size.width - side) / 2,
            y: (available_height - side) / 2,
            width: side,
            height: side,
        },
        label,
    })
}

pub fn preferred_icon_size(requested_px: u32) -> u32 {
    choose_icon_size(requested_px, &ICON_SIZES_PX).unwrap_or(256)
}

/// Use actual raster dimensions when choosing among assets returned by the Shell.
pub fn choose_icon_size(requested_px: u32, available_px: &[u32]) -> Option<u32> {
    available_px
        .iter()
        .copied()
        .filter(|&px| px > 0 && px >= requested_px)
        .min()
        .or_else(|| available_px.iter().copied().filter(|&px| px > 0).max())
}

pub fn icon_draw_size(requested_px: u32, actual_px: u32) -> u32 {
    requested_px.min(actual_px)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderPreview {
    pub side: u8,
    pub icons: Vec<Rect>,
}

pub fn folder_preview(size: Size, items: usize) -> Option<FolderPreview> {
    let layout = icon_layout(size)?;
    let side = if items <= 1 { 1 } else { 2 };
    let size = layout.icon.width / side;
    let inset = (size / 10).min(4);
    let icons = (0..items.min((side * side) as usize))
        .map(|index| {
            let col = index as i32 % side;
            let row = index as i32 / side;
            Rect {
                x: layout.icon.x + col * size + inset,
                y: layout.icon.y + row * size + inset,
                width: size - inset * 2,
                height: size - inset * 2,
            }
        })
        .collect();
    Some(FolderPreview {
        side: side as u8,
        icons,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PanelGrid {
    pub columns: usize,
    pub rows: usize,
    pub visible_rows: usize,
    pub icon_dip: i32,
    pub cell: Size,
    pub panel: Size,
}

pub fn folder_panel_grid(tile: Size, items: usize, work: Size) -> Option<PanelGrid> {
    const PAD: i32 = 12;
    const MIN_CELL: i32 = 52;
    if tile.width <= 0
        || tile.height <= 0
        || items == 0
        || work.width < MIN_CELL + PAD * 2
        || work.height < MIN_CELL + PAD * 2
    {
        return None;
    }
    let items = items.min(MAX_FOLDER_ITEMS);
    let icon_dip = scale_percent(tile.width.min(tile.height), 40)
        .clamp(28, 72)
        .min(work.width - PAD * 2 - 16)
        .min(work.height - PAD * 2 - 24);
    let cell = Size {
        width: icon_dip + 16,
        height: icon_dip + 24,
    };
    let max_columns = ((work.width - PAD * 2) / cell.width).clamp(1, 6) as usize;
    let ideal = (1..=6).find(|side| side * side >= items).unwrap_or(6);
    let columns = max_columns.min(ideal).min(items);
    let rows = items.div_ceil(columns);
    let visible_rows = rows.min(((work.height - PAD * 2) / cell.height) as usize);
    Some(PanelGrid {
        columns,
        rows,
        visible_rows,
        icon_dip,
        cell,
        panel: Size {
            width: PAD * 2 + cell.width * columns as i32,
            height: PAD * 2 + cell.height * visible_rows as i32,
        },
    })
}

/// Pointer distance in physical pixels, irrespective of the monitor's scale.
pub fn drag_threshold(start: Point, now: Point) -> bool {
    let dx = (i64::from(now.x) - i64::from(start.x)).abs().min(6);
    let dy = (i64::from(now.y) - i64::from(start.y)).abs().min(6);
    dx * dx + dy * dy >= 36
}

pub fn keyboard_edit(
    bounds: Rect,
    direction: Point,
    resize: bool,
    work: MonitorRect,
) -> Option<Rect> {
    let dx = direction.x.clamp(-1, 1) * 4;
    let dy = direction.y.clamp(-1, 1) * 4;
    if resize {
        resize_from_handle(bounds, Handle::BottomRight, Point { x: dx, y: dy }, work)
    } else {
        fit_in_work_area(
            Rect {
                x: bounds.x.saturating_add(dx),
                y: bounds.y.saturating_add(dy),
                ..bounds
            },
            work,
        )
    }
}

/// Move one desktop application into a folder, preserving order and launch trust.
pub fn group_tiles(
    tiles: &mut Vec<Tile>,
    destination: u64,
    source: u64,
    folder_name: &str,
) -> bool {
    if destination == source {
        return false;
    }
    let Some(index) = tiles.iter().position(|t| t.id == source) else {
        return false;
    };
    let TileKind::App(app) = &tiles[index].kind else {
        return false;
    };
    let item = FolderItem {
        name: tiles[index].name.clone(),
        app: app.clone(),
    };
    let Some(tile) = tiles.iter_mut().find(|t| t.id == destination) else {
        return false;
    };
    if !add_folder_item(tile, item, folder_name) {
        return false;
    }
    tiles.remove(index);
    true
}

pub fn add_folder_item(tile: &mut Tile, item: FolderItem, folder_name: &str) -> bool {
    match &mut tile.kind {
        TileKind::Folder(folder) => {
            if !folder.push(item) {
                return false;
            }
        }
        TileKind::App(app) => {
            let name = sanitize_name(folder_name);
            if name.is_empty() {
                return false;
            }
            let first = FolderItem {
                name: tile.name.clone(),
                app: app.clone(),
            };
            tile.kind = TileKind::Folder(Folder {
                items: vec![first, item],
            });
            tile.name = name;
        }
    }
    true
}

/// Anchor below the tile when possible, otherwise above it, inside the same work area.
pub fn folder_panel_bounds(
    anchor: MonitorRect,
    work: MonitorRect,
    size: Size,
) -> Option<MonitorRect> {
    if !work.is_valid() || !anchor.is_valid() || size.width <= 0 || size.height <= 0 {
        return None;
    }
    let width = size.width.min(work.right.saturating_sub(work.left));
    let height = size.height.min(work.bottom.saturating_sub(work.top));
    let left = anchor.left.clamp(work.left, work.right - width);
    let preferred = if anchor.bottom <= work.bottom - height {
        anchor.bottom
    } else {
        anchor.top.saturating_sub(height)
    };
    let top = preferred.clamp(work.top, work.bottom - height);
    Some(MonitorRect {
        left,
        top,
        right: left + width,
        bottom: top + height,
    })
}

impl PanelGrid {
    pub fn visible_cells(
        self,
        first_row: usize,
        count: usize,
    ) -> impl Iterator<Item = (usize, Rect)> {
        let start = first_row.min(self.rows.saturating_sub(self.visible_rows)) * self.columns;
        (start..count.min(start + self.visible_rows * self.columns)).map(move |index| {
            let local = index - start;
            (
                index,
                Rect {
                    x: 12 + (local % self.columns) as i32 * self.cell.width,
                    y: 12 + (local / self.columns) as i32 * self.cell.height,
                    width: self.cell.width,
                    height: self.cell.height,
                },
            )
        })
    }

    pub fn navigate(
        self,
        selected: usize,
        count: usize,
        delta: isize,
        first: usize,
    ) -> (usize, usize) {
        let index = selected
            .saturating_add_signed(delta)
            .min(count.saturating_sub(1));
        let row = index / self.columns;
        (
            index,
            first
                .min(row)
                .max((row + 1).saturating_sub(self.visible_rows)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORK: MonitorRect = MonitorRect {
        left: -1_000,
        top: -800,
        right: 0,
        bottom: 0,
    };
    const BASE: Rect = Rect {
        x: -500,
        y: -400,
        width: 120,
        height: 100,
    };

    fn file() -> AppTarget {
        AppTarget::from_dialog(r"C:\Apps\sample.exe").unwrap()
    }

    fn tile(id: u64) -> Tile {
        Tile::new(id, "App", "", BASE, TileKind::App(file())).unwrap()
    }

    fn app(tile: &Tile) -> &AppTarget {
        match &tile.kind {
            TileKind::App(app) => app,
            TileKind::Folder(_) => panic!("expected app"),
        }
    }

    #[test]
    fn local_round_trip_preserves_unicode_geometry_and_folder_order() {
        let mut folder = Folder::default();
        let lookup =
            AppTarget::from_installed_app(r"shell:AppsFolder\Vendor.App_ab12!Main").unwrap();
        let shortcut = AppTarget::from_dialog(r"C:\Apps\100% complete.lnk").unwrap();
        folder.push(FolderItem::new("日本語 = 🎧", shortcut).unwrap());
        folder.push(FolderItem::new("أدوات", lookup).unwrap());
        let folder = Tile::new(
            7,
            "Folder 90%",
            r"\\.\DISPLAY2",
            BASE,
            TileKind::Folder(folder),
        )
        .unwrap();
        let expected = vec![tile(2), folder, tile(3)];
        let encoded = serialize(&expected).unwrap();
        assert!(encoded.starts_with("format=1\n"));
        assert!(encoded.contains("90%25"));
        assert_eq!(
            parse(encoded.as_bytes(), FileOrigin::Local).unwrap(),
            expected
        );
    }

    #[test]
    fn parse_handles_empty_unsupported_and_corrupt_records_without_losing_neighbors() {
        assert!(parse(b"\xef\xbb\xbf \r\n", FileOrigin::Local)
            .unwrap()
            .is_empty());
        assert_eq!(
            parse(b"format=2\n", FileOrigin::Local),
            Err(FileError::UnsupportedVersion)
        );
        assert_eq!(
            parse(b"clock 30 40\n", FileOrigin::Local),
            Err(FileError::InvalidHeader)
        );
        let first = serialize(&[tile(1)]).unwrap();
        let second = serialize(&[tile(2)]).unwrap();
        let mut input = first
            .replacen("kind=app", "kind=app\tnew=one\tnew=two", 1)
            .into_bytes();
        input.extend_from_slice(b"tile\tname=\xff\tid=3\nitem\towner=999\tname=x\n");
        input.extend_from_slice(
            second
                .lines()
                .nth(1)
                .unwrap()
                .replace("name=App", "name=%ZZ")
                .as_bytes(),
        );
        input.push(b'\n');
        input.extend(std::iter::repeat_n(b'a', MAX_LINE_BYTES + 1));
        input.push(b'\n');
        input.extend_from_slice(first.lines().nth(1).unwrap().as_bytes());
        input.push(b'\n');
        input.extend_from_slice(second.lines().nth(1).unwrap().as_bytes());
        assert_eq!(
            parse(&input, FileOrigin::Local).unwrap(),
            vec![tile(1), tile(2)]
        );
        assert!(parse(b"\xef\xbb\xbfformat=1\r\n", FileOrigin::Local)
            .unwrap()
            .is_empty());
    }

    #[test]
    fn import_resets_app_and_item_trust_and_rejects_unc() {
        let remote = AppTarget::from_dialog(r"\\server\shared\tool.lnk").unwrap();
        assert!(remote.is_unc());
        let unc_tile = Tile::new(3, "Remote", "", BASE, TileKind::App(remote.clone())).unwrap();
        let mut folder = Folder::default();
        folder.push(FolderItem::new("Local", file()).unwrap());
        folder.push(FolderItem::new("Remote", remote).unwrap());
        let folder = Tile::new(2, "Group", "", BASE, TileKind::Folder(folder)).unwrap();
        let original = vec![tile(1), folder, unc_tile];
        let input = serialize(&original).unwrap();
        assert_eq!(
            parse(input.as_bytes(), FileOrigin::Local).unwrap(),
            original
        );
        let mut imported = parse(input.as_bytes(), FileOrigin::Imported).unwrap();
        assert_eq!(imported.len(), 2);
        assert_eq!(app(&imported[0]).trust(), Trust::Unconfirmed);
        let TileKind::Folder(folder) = &mut imported[1].kind else {
            panic!("expected folder")
        };
        assert_eq!(folder.items().len(), 1);
        assert_eq!(folder.items()[0].app.trust(), Trust::Unconfirmed);
        folder.items_mut()[0].app.confirm();
        assert_eq!(folder.items()[0].app.trust(), Trust::Trusted);
    }

    #[test]
    fn target_validation_rejects_ambiguous_shell_inputs_and_enforces_path_limit() {
        for path in [
            r".\tool.exe",
            r"C:tool.exe",
            r"C:\..\tool.exe",
            r"C:\folder.\tool.exe",
            r"C:\Apps\tool.exe:stream",
            r"\\?\C:\tool.exe",
            r"\\.\pipe\tool.exe",
            r"C:\CON.exe",
            r"C:\LPT²\tool.exe",
            r"C:\tool.exe?other",
            r"C:\tool.exe ",
            r"C:\tool.cmd",
            r"C:\tool.exe\extra",
            r"C:\tool.exe.lnk\",
            r"\\server\share.exe",
            "C:\\Apps\\a\u{202e}.exe",
            "C:\\Apps\\a\u{0}.lnk",
        ] {
            assert_eq!(AppTarget::from_dialog(path), None, "{path:?}");
        }
        assert_eq!(AppTarget::from_local_file(r"\\server\share\tool.exe"), None);
        assert_eq!(
            AppTarget::from_installed_app(r"\\server\share\tool.exe"),
            None
        );
        assert_eq!(
            AppTarget::from_installed_app(r"shell:AppsFolder\..\tool.exe"),
            None
        );
        assert_eq!(
            AppTarget::from_installed_app(r"shell:AppsFolder\item#other"),
            None
        );
        let path = format!("C:\\{}.EXE", "界".repeat(MAX_PATH_CHARS - 7));
        assert_eq!(path.chars().count(), MAX_PATH_CHARS);
        assert!(AppTarget::from_installed_app(&path).is_some());
        assert!(AppTarget::from_dialog(&format!("C:\\X{}", &path[3..])).is_none());
        assert_eq!(
            AppTarget::from_local_file(r"C:\tool.exe").unwrap().trust(),
            Trust::Unconfirmed
        );
    }

    #[test]
    fn names_remove_control_and_bidi_marks_but_keep_rtl_letters() {
        assert_eq!(
            sanitize_name(" \tأداة\u{202e}\u{200f}\u{2067}\u{0} "),
            "أداة"
        );
        assert_eq!(
            sanitize_name(&"🎧".repeat(MAX_NAME_CHARS + 1))
                .chars()
                .count(),
            MAX_NAME_CHARS
        );
        assert!(FolderItem::new("\u{202e}\t", file()).is_none());
    }

    #[test]
    fn file_tile_folder_and_duplicate_limits_are_enforced() {
        let positioned =
            Tile::new(1, "Group", "", BASE, TileKind::Folder(Folder::default())).unwrap();
        let mut input = serialize(&[positioned]).unwrap();
        for id in 2..=MAX_TILES as u64 + 2 {
            let single = serialize(&[tile(id)]).unwrap();
            input.push_str(single.strip_prefix("format=1\n").unwrap());
        }
        for i in 0..=MAX_FOLDER_ITEMS {
            let _ = writeln!(
                input,
                "item\towner=1\tname=Item {i}\ttarget=file\tvalue=C:\\Apps\\test.exe"
            );
        }
        input.push_str("item\towner=2\tname=Nested\ttarget=folder\tvalue=3\n");
        let tiles = parse(input.as_bytes(), FileOrigin::Local).unwrap();
        assert_eq!(tiles.len(), MAX_TILES);
        let TileKind::Folder(folder) = &tiles[0].kind else {
            panic!("expected folder")
        };
        assert_eq!(folder.items().len(), MAX_FOLDER_ITEMS);
        assert_eq!(folder.items()[29].name(), "Item 29");
        let mut full = folder.clone();
        assert!(!full.push(FolderItem::new("Overflow", file()).unwrap()));
        assert_eq!(
            serialize(&[tile(1), tile(1)]),
            Err(FileError::InvalidTileSet)
        );
        assert_eq!(
            serialize(&(1..=MAX_TILES as u64 + 1).map(tile).collect::<Vec<_>>()),
            Err(FileError::InvalidTileSet)
        );
        assert_eq!(
            parse(&vec![0; MAX_FILE_BYTES + 1], FileOrigin::Local),
            Err(FileError::TooLarge)
        );
    }

    #[test]
    fn clamps_negative_coordinates_and_size_extremes() {
        let result = fit_in_work_area(
            Rect {
                x: i32::MIN,
                y: i32::MAX,
                width: i32::MAX,
                height: 0,
            },
            WORK,
        );
        assert_eq!(
            result,
            Some(Rect {
                x: -1_000,
                y: -56,
                width: 600,
                height: 56
            })
        );
        assert!(fit_in_work_area(
            BASE,
            MonitorRect {
                right: 50,
                bottom: 60,
                left: 0,
                top: 0
            }
        )
        .is_none());
        let huge = MonitorRect {
            left: i32::MIN,
            top: i32::MIN,
            right: i32::MAX,
            bottom: i32::MAX,
        };
        let result = fit_in_work_area(
            Rect {
                x: i32::MAX,
                y: i32::MAX,
                width: i32::MAX,
                height: i32::MAX,
            },
            huge,
        )
        .unwrap();
        assert_eq!(
            result,
            Rect {
                x: 0,
                y: 0,
                width: i32::MAX,
                height: i32::MAX
            }
        );
    }

    #[test]
    fn resize_handles_keep_opposite_edges_and_stay_inside_work_area() {
        for (handle, x, y, width, height) in [
            (Handle::TopLeft, -490, -380, 110, 80),
            (Handle::Top, -500, -380, 120, 80),
            (Handle::TopRight, -500, -380, 130, 80),
            (Handle::Right, -500, -400, 130, 100),
            (Handle::BottomRight, -500, -400, 130, 120),
            (Handle::Bottom, -500, -400, 120, 120),
            (Handle::BottomLeft, -490, -400, 110, 120),
            (Handle::Left, -490, -400, 110, 100),
        ] {
            let expected = Rect {
                x,
                y,
                width,
                height,
            };
            assert_eq!(
                resize_from_handle(BASE, handle, Point { x: 10, y: 20 }, WORK),
                Some(expected)
            );
            for delta in [i32::MIN, i32::MAX] {
                let r =
                    resize_from_handle(BASE, handle, Point { x: delta, y: delta }, WORK).unwrap();
                assert_eq!(fit_in_work_area(r, WORK), Some(r));
            }
        }
        let min =
            resize_from_handle(BASE, Handle::Left, Point { x: i32::MAX, y: 0 }, WORK).unwrap();
        assert_eq!(min.width, MIN_SIDE_DIP);
        assert_eq!(min.x + min.width, BASE.x + BASE.width);
        let max =
            resize_from_handle(BASE, Handle::Left, Point { x: i32::MIN, y: 0 }, WORK).unwrap();
        assert_eq!(max.width, 600);
    }

    #[test]

    fn initial_positions_avoid_overlap_on_the_same_monitor() {
        let work = MonitorRect {
            left: 0,
            top: 0,
            right: 408,
            bottom: 360,
        };
        let size = Size {
            width: 110,
            height: 86,
        };
        let mut previous = Vec::new();
        for _ in 0..9 {
            let next = initial_position(size, work, &previous).unwrap();
            assert!(previous.iter().all(|r| !rects_overlap(*r, next)));
            assert_eq!(fit_in_work_area(next, work), Some(next));
            previous.push(next);
        }
        assert!(initial_position(size, MonitorRect { right: 60, ..work }, &previous).is_none());
    }

    #[test]
    fn snapping_is_opt_in_and_handles_signed_limits() {
        let point = Point { x: -5, y: 11 };
        assert_eq!(snap(point, Point::default(), Snap::default()), point);
        assert_eq!(
            snap(point, Point { x: -1, y: -2 }, Snap::Grid),
            Point { x: -1, y: 14 }
        );
        assert_eq!(
            snap(
                Point {
                    x: i32::MAX,
                    y: i32::MIN
                },
                Point { x: 0, y: 3 },
                Snap::Grid
            ),
            Point {
                x: i32::MAX - 7,
                y: i32::MIN + 3
            }
        );
    }

    #[test]
    fn placement_uses_saved_monitor_dpi_and_falls_back_when_disconnected() {
        let monitor = Monitor {
            device: "LEFT",
            primary: false,
            work_px: WORK,
            dpi: (144, 144),
        };
        let primary = Monitor {
            device: "PRIMARY",
            primary: true,
            dpi: (0, 0),
            work_px: MonitorRect {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1040,
            },
        };
        let t = Tile::new(
            1,
            "App",
            "left",
            Rect {
                x: 20,
                y: 40,
                width: 100,
                height: 80,
            },
            TileKind::App(file()),
        )
        .unwrap();
        let pos = place_tile(&t, &[primary, monitor]).unwrap();
        assert_eq!(pos.monitor, "LEFT");
        assert_eq!(
            pos.bounds_px,
            MonitorRect {
                left: -970,
                top: -740,
                right: -820,
                bottom: -620
            }
        );
        let pos = place_tile(&t, &[primary]).unwrap();
        assert_eq!(pos.monitor, "PRIMARY");
        assert_eq!(
            pos.bounds_px,
            MonitorRect {
                left: 20,
                top: 40,
                right: 120,
                bottom: 120
            }
        );
        assert_eq!(place_tile(&t, &[]), None);
        assert_eq!(
            place_tile(
                &t,
                &[
                    Monitor {
                        dpi: (u32::MAX, u32::MAX),
                        ..monitor
                    },
                    primary
                ]
            ),
            None
        );
        assert_eq!(dip_to_px(i32::MIN, u32::MAX), i32::MIN);
        assert_eq!(dip_to_px(i32::MAX, u32::MAX), i32::MAX);
        assert_eq!(dip_to_px(64, 144), 96);
        assert_eq!(px_to_dip(-96, 144), -64);
        assert_eq!(px_to_dip(56, 0), 56);
    }

    #[test]
    fn icon_layout_picks_sufficient_raster_and_never_upscales() {
        let small = icon_layout(Size {
            width: 56,
            height: 56,
        })
        .unwrap();
        assert_eq!(small.icon.width, 33);
        assert_eq!(small.icon.width, small.icon.height);
        assert_eq!(small.label, None);
        assert!(icon_layout(Size {
            width: 160,
            height: 100
        })
        .unwrap()
        .label
        .is_some());
        assert_eq!(
            icon_layout(Size {
                width: 0,
                height: i32::MAX
            }),
            None
        );
        assert_eq!(preferred_icon_size(96), 128);
        assert_eq!(preferred_icon_size(u32::MAX), 256);
        assert_eq!(choose_icon_size(80, &[0, 256, 64, 96]), Some(96));
        assert_eq!(choose_icon_size(80, &[64, 32]), Some(64));
        assert_eq!(choose_icon_size(80, &[0]), None);
        assert_eq!(icon_draw_size(128, 48), 48);
    }

    #[test]
    fn folder_previews_show_up_to_four_icons_and_panel_fits_work_area() {
        for (side, items, expected_side, count) in [
            (56, 4, 2, 4),
            (150, 1, 1, 1),
            (120, 4, 2, 4),
            (150, 30, 2, 4),
        ] {
            let preview = folder_preview(
                Size {
                    width: side,
                    height: side,
                },
                items,
            )
            .unwrap();
            assert_eq!(preview.side, expected_side);
            assert_eq!(preview.icons.len(), count);
            assert!(preview
                .icons
                .iter()
                .all(|r| r.width > 0 && r.x + r.width <= side && r.y + r.height <= side));
        }
        let work = Size {
            width: 205,
            height: 160,
        };
        let grid = folder_panel_grid(
            Size {
                width: i32::MAX,
                height: i32::MAX,
            },
            usize::MAX,
            work,
        )
        .unwrap();
        assert_eq!(grid.columns, 2);
        assert_eq!(grid.rows, 15);
        assert_eq!(grid.visible_rows, 1);
        assert!(grid.panel.width <= work.width && grid.panel.height <= work.height);
        assert!(folder_panel_grid(
            Size {
                width: 56,
                height: 56
            },
            0,
            work
        )
        .is_none());
    }
    #[test]
    fn grouping_is_ordered_and_failure_preserves_sources() {
        let mut data = vec![tile(1), tile(2), tile(3)];
        data[0].rename("First source");
        data[1].rename("Destination");
        let first = data[0].clone();
        assert!(!group_tiles(&mut data, 1, 1, "Group"));
        assert!(!group_tiles(&mut data, 1, 2, ""));
        assert!(group_tiles(&mut data, 2, 1, "Group"));
        let TileKind::Folder(folder) = &data[0].kind else {
            panic!()
        };
        assert_eq!(folder.items()[0].name(), "Destination");
        assert_eq!(folder.items()[1].name(), first.name());
        assert_eq!(TileKind::App(folder.items()[1].app.clone()), first.kind);
        assert!(!group_tiles(&mut data, 3, 2, "Nested"));
        assert!(group_tiles(&mut data, 2, 3, ""));
        assert_eq!(data.len(), 1);
    }

    #[test]
    fn panel_navigation_reaches_last_partial_row_on_short_monitor() {
        let grid = folder_panel_grid(
            Size {
                width: 96,
                height: 96,
            },
            30,
            Size {
                width: 250,
                height: 100,
            },
        )
        .unwrap();
        let (last, first) = grid.navigate(28, 30, grid.columns as isize, 0);
        assert_eq!(last, 29);
        assert!(grid.visible_cells(first, 30).any(|(i, _)| i == last));
        assert_eq!(grid.navigate(last, 30, -100, first), (0, 0));
    }
    #[test]
    fn panel_flips_and_clamps_on_negative_monitor() {
        let anchor = MonitorRect {
            left: -65,
            top: -65,
            right: -5,
            bottom: -5,
        };
        let size = Size {
            width: 180,
            height: 120,
        };
        assert_eq!(
            folder_panel_bounds(anchor, WORK, size),
            Some(MonitorRect {
                left: -180,
                right: 0,
                top: -185,
                bottom: -65
            })
        );
        assert_eq!(
            folder_panel_bounds(
                anchor,
                WORK,
                Size {
                    width: i32::MAX,
                    height: i32::MAX
                }
            ),
            Some(WORK)
        );
    }
    #[test]
    fn drag_requires_six_physical_pixels_even_at_extreme_coordinates() {
        let start = Point { x: i32::MIN, y: 0 };
        assert!(!drag_threshold(
            start,
            Point {
                x: i32::MIN + 3,
                y: 4
            }
        ));
        assert!(drag_threshold(
            start,
            Point {
                x: i32::MIN + 6,
                y: 0
            }
        ));
        assert!(drag_threshold(
            start,
            Point {
                x: i32::MAX,
                y: i32::MIN
            }
        ));
    }

    #[test]
    fn keyboard_moves_or_resizes_within_the_same_work_area() {
        let right = Point { x: 1, y: 0 };
        let moved = keyboard_edit(BASE, right, false, WORK).unwrap();
        assert_eq!(
            moved,
            Rect {
                x: BASE.x + 4,
                ..BASE
            }
        );
        assert_eq!(
            keyboard_edit(moved, right, true, WORK),
            Some(Rect {
                width: moved.width + 4,
                ..moved
            })
        );
        let corner = Rect {
            x: WORK.right - 56,
            y: WORK.bottom - 56,
            width: 56,
            height: 56,
        };
        assert_eq!(keyboard_edit(corner, right, false, WORK), Some(corner));
        assert_eq!(keyboard_edit(corner, right, true, WORK), Some(corner));
    }

    #[test]
    fn explorer_paths_require_local_file_validation_and_confirmation() {
        assert!(AppTarget::from_local_file(r"\\server\share\app.exe").is_none());
        assert!(AppTarget::from_local_file(r"C:\Apps\script.cmd").is_none());
        assert_eq!(
            AppTarget::from_local_file(r"C:\Apps\app.lnk")
                .unwrap()
                .trust(),
            Trust::Unconfirmed
        );
    }
}
