#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Clock,
    WorldClock,
    Calendar,
    Month,
    Digital,
    Battery,
    System,
    MemReduct,
    Photos,
    Network,
    Notes,
    Events,
    Weather,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    Clock,
    Calendar,
    Battery,
    System,
    Photos,
    Notes,
    Weather,
}

impl Category {
    pub const ALL: [Category; 7] = [
        Category::Clock,
        Category::Calendar,
        Category::Battery,
        Category::System,
        Category::Photos,
        Category::Notes,
        Category::Weather,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Category::Clock => "Jam",
            Category::Calendar => "Kalender",
            Category::Battery => "Baterai",
            Category::System => "Sistem",
            Category::Photos => "Foto",
            Category::Notes => "Catatan",
            Category::Weather => "Cuaca",
        }
    }
}

impl Kind {
    pub const ALL: [Kind; 13] = [
        Kind::Clock,
        Kind::WorldClock,
        Kind::Digital,
        Kind::Calendar,
        Kind::Month,
        Kind::Battery,
        Kind::System,
        Kind::MemReduct,
        Kind::Photos,
        Kind::Network,
        Kind::Notes,
        Kind::Events,
        Kind::Weather,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Kind::Clock => "clock",
            Kind::WorldClock => "world",
            Kind::Calendar => "calendar",
            Kind::Month => "month",
            Kind::Digital => "digital",
            Kind::Battery => "battery",
            Kind::System => "system",
            Kind::MemReduct => "memreduct",
            Kind::Photos => "photos",
            Kind::Network => "network",
            Kind::Notes => "notes",
            Kind::Events => "events",
            Kind::Weather => "weather",
        }
    }

    pub fn parse(s: &str) -> Option<Kind> {
        Kind::ALL.iter().copied().find(|k| k.key() == s.trim())
    }

    pub fn cells(self) -> (u32, u32) {
        match self {
            Kind::WorldClock | Kind::Photos | Kind::Network | Kind::Events => (2, 1),
            Kind::Notes => (2, 2),
            _ => (1, 1),
        }
    }

    pub fn category(self) -> Category {
        match self {
            Kind::Clock | Kind::WorldClock | Kind::Digital => Category::Clock,
            Kind::Calendar | Kind::Month => Category::Calendar,
            Kind::Battery => Category::Battery,
            Kind::System | Kind::MemReduct | Kind::Network => Category::System,
            Kind::Photos => Category::Photos,
            Kind::Notes => Category::Notes,
            Kind::Events => Category::Calendar,
            Kind::Weather => Category::Weather,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Kind::Clock => "Jam",
            Kind::WorldClock => "Jam Dunia",
            Kind::Calendar => "Hari Ini",
            Kind::Month => "Bulan",
            Kind::Digital => "Jam Digital",
            Kind::Battery => "Status",
            Kind::System => "Monitor Sistem",
            Kind::MemReduct => "Mem Reduct",
            Kind::Photos => "Foto",
            Kind::Network => "Jaringan",
            Kind::Notes => "Catatan Tempel",
            Kind::Events => "Acara Lokal",
            Kind::Weather => "Cuaca",
        }
    }

    pub fn desc(self) -> &'static str {
        match self {
            Kind::Clock => "Lihat waktu saat ini.",
            Kind::WorldClock => "Lihat waktu di kota-kota lain.",
            Kind::Calendar => "Lihat hari dan tanggal hari ini.",
            Kind::Month => "Lihat kalender bulan ini.",
            Kind::Digital => "Lihat jam dan tanggal dalam angka.",
            Kind::Battery => "Lihat status baterai perangkat.",
            Kind::System => "Lihat pemakaian CPU dan memori.",
            Kind::MemReduct => "Pantau dan bersihkan RAM dengan sekali klik.",
            Kind::Photos => "Tampilkan foto dari folder secara bergantian.",
            Kind::Network => "Kecepatan unduh dan unggah antarmuka jaringan.",
            Kind::Notes => "Catatan teks lokal yang dapat diedit.",
            Kind::Events => "Tanggal acara lokal tanpa sinkronisasi.",
            Kind::Weather => "Cuaca lokal berdasarkan koordinat manual.",
        }
    }

    pub fn dark_card(self) -> bool {
        matches!(
            self,
            Kind::Clock | Kind::WorldClock | Kind::System | Kind::MemReduct | Kind::Network
        )
    }

    pub fn frosted_card(self) -> bool {
        matches!(self, Kind::Battery | Kind::Weather)
    }
}

pub const CELL: f32 = 164.0;
pub const GAP: f32 = 16.0;

pub fn size_of(k: Kind, dpi: f32) -> (f32, f32) {
    let (cw, ch) = k.cells();
    (
        (cw as f32 * CELL + (cw - 1) as f32 * GAP) * dpi,
        (ch as f32 * CELL + (ch - 1) as f32 * GAP) * dpi,
    )
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub kind: Kind,
    pub x: i32,
    pub y: i32,
    pub monitor_device: crate::settings::ShortText,
}

pub fn to_text(list: &[Placed]) -> String {
    list.iter()
        .map(|p| {
            if p.monitor_device.is_empty() {
                format!("{} {} {}\n", p.kind.key(), p.x, p.y)
            } else {
                format!(
                    "{} {} {} {}\n",
                    p.kind.key(),
                    p.x,
                    p.y,
                    p.monitor_device.as_str()
                )
            }
        })
        .collect()
}

pub fn from_text(t: &str) -> Vec<Placed> {
    t.trim_start_matches('\u{feff}')
        .lines()
        .filter_map(|l| {
            let mut it = l.split_whitespace();
            let kind = Kind::parse(it.next()?)?;
            let x = it.next()?.parse().ok()?;
            let y = it.next()?.parse().ok()?;
            let monitor_device = it
                .next()
                .map(crate::settings::ShortText::new)
                .unwrap_or_default();
            Some(Placed {
                kind,
                x,
                y,
                monitor_device,
            })
        })
        .collect()
}

pub type Rect = (i32, i32, i32, i32);

fn overlaps(a: Rect, b: Rect, gap: i32) -> bool {
    a.0 < b.0 + b.2 + gap && b.0 < a.0 + a.2 + gap && a.1 < b.1 + b.3 + gap && b.1 < a.1 + a.3 + gap
}

pub fn snap(v: i32, origin: i32, step: i32) -> i32 {
    if step <= 0 {
        return v;
    }
    origin + ((v - origin) as f32 / step as f32).round() as i32 * step
}

pub fn free_spot(taken: &[Rect], size: (i32, i32), area: Rect, step: i32, gap: i32) -> (i32, i32) {
    let step = step.max(1);
    let mut x = area.0;
    while x + size.0 <= area.0 + area.2 {
        let mut y = area.1;
        while y + size.1 <= area.1 + area.3 {
            let r = (x, y, size.0, size.1);
            if !taken.iter().any(|t| overlaps(r, *t, gap)) {
                return (x, y);
            }
            y += step;
        }
        x += step;
    }
    (area.0, area.1)
}

pub fn nearest_free(
    taken: &[Rect],
    size: (i32, i32),
    want: (i32, i32),
    area: Rect,
    step: i32,
    gap: i32,
) -> (i32, i32) {
    let step = step.max(1);
    let clamp = |p: (i32, i32)| {
        (
            p.0.clamp(area.0, (area.0 + area.2 - size.0).max(area.0)),
            p.1.clamp(area.1, (area.1 + area.3 - size.1).max(area.1)),
        )
    };
    let want = clamp(want);
    for r in 0..80i32 {
        let mut best: Option<((i32, i32), i64)> = None;
        for dy in -r..=r {
            for dx in -r..=r {
                if dx.abs() != r && dy.abs() != r {
                    continue;
                }
                let p = clamp((want.0 + dx * step, want.1 + dy * step));
                if taken
                    .iter()
                    .any(|t| overlaps((p.0, p.1, size.0, size.1), *t, gap))
                {
                    continue;
                }
                let d = ((p.0 - want.0) as i64).pow(2) + ((p.1 - want.1) as i64).pow(2);
                if best.map_or(true, |b| d < b.1) {
                    best = Some((p, d));
                }
            }
        }
        if let Some((p, _)) = best {
            return p;
        }
    }
    want
}

fn cell_hit(a: Rect, b: Rect) -> bool {
    a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
}

pub fn nearest_cell(
    taken: &[Rect],
    size: (i32, i32),
    want: (i32, i32),
    grid: (i32, i32),
) -> Option<(i32, i32)> {
    let (maxc, maxr) = ((grid.0 - size.0).max(0), (grid.1 - size.1).max(0));
    let want = (want.0.clamp(0, maxc), want.1.clamp(0, maxr));
    let mut best: Option<((i32, i32), i32)> = None;
    for r in 0..=maxr {
        for c in 0..=maxc {
            if taken.iter().any(|t| cell_hit((c, r, size.0, size.1), *t)) {
                continue;
            }
            let d = (c - want.0).pow(2) + (r - want.1).pow(2);
            if best.map_or(true, |b| d < b.1 || (d == b.1 && (r, c) < (b.0 .1, b.0 .0))) {
                best = Some(((c, r), d));
            }
        }
    }
    best.map(|b| b.0)
}

pub fn first_cell(taken: &[Rect], size: (i32, i32), grid: (i32, i32)) -> Option<(i32, i32)> {
    for c in 0..=(grid.0 - size.0).max(0) {
        for r in 0..=(grid.1 - size.1).max(0) {
            if !taken.iter().any(|t| cell_hit((c, r, size.0, size.1), *t)) {
                return Some((c, r));
            }
        }
    }
    None
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorldZone {
    pub id: &'static str,
    pub label_id: &'static str,
    pub label_en: &'static str,
}

pub const WORLD_ZONES: [WorldZone; 8] = [
    WorldZone { id: "Asia/Jakarta", label_id: "Jakarta", label_en: "Jakarta" },
    WorldZone { id: "Asia/Dubai", label_id: "Dubai", label_en: "Dubai" },
    WorldZone { id: "Asia/Kolkata", label_id: "Kolkata", label_en: "Kolkata" },
    WorldZone { id: "Asia/Kathmandu", label_id: "Kathmandu", label_en: "Kathmandu" },
    WorldZone { id: "Europe/London", label_id: "London", label_en: "London" },
    WorldZone { id: "America/New_York", label_id: "New York", label_en: "New York" },
    WorldZone { id: "Asia/Singapore", label_id: "Singapura", label_en: "Singapore" },
    WorldZone { id: "Asia/Tokyo", label_id: "Tokyo", label_en: "Tokyo" },
];

// Keep the four cities displayed by the old widget, now resolved through IANA IDs.
pub const DEFAULT_WORLD_ZONE_IDS: [&str; 4] = [
    "Asia/Jakarta",
    "Asia/Singapore",
    "Asia/Tokyo",
    "Asia/Dubai",
];

pub fn world_zone(id: &str) -> Option<&'static WorldZone> {
    WORLD_ZONES.iter().find(|zone| zone.id.eq_ignore_ascii_case(id))
}

pub fn legacy_world_zone_id(name: &str) -> Option<&'static str> {
    match name.trim().to_ascii_lowercase().as_str() {
        "jakarta" => Some("Asia/Jakarta"),
        "singapura" | "singapore" => Some("Asia/Singapore"),
        "tokyo" => Some("Asia/Tokyo"),
        "dubai" => Some("Asia/Dubai"),
        _ => None,
    }
}

pub fn world_zones_sorted(lang: crate::i18n::Lang) -> Vec<&'static WorldZone> {
    let mut zones: Vec<_> = WORLD_ZONES.iter().collect();
    zones.sort_by_key(|zone| match lang {
        crate::i18n::Lang::Id => zone.label_id,
        crate::i18n::Lang::En => zone.label_en,
    });
    zones
}

pub fn world_zone_label(zone: &WorldZone, lang: crate::i18n::Lang) -> &'static str {
    match lang {
        crate::i18n::Lang::Id => zone.label_id,
        crate::i18n::Lang::En => zone.label_en,
    }
}

pub fn format_utc_offset(minutes: i32) -> String {
    let sign = if minutes < 0 { '-' } else { '+' };
    let abs = minutes.unsigned_abs();
    format!("{sign}{:02}:{:02}", abs / 60, abs % 60)
}

pub fn days_from_civil(year: i32, month: u32, day: u32) -> Option<i64> {
    if !(1..=12).contains(&month) || day == 0 || day > crate::island::calendar::days_in_month(year, month) {
        return None;
    }
    let y = year - i32::from(month <= 2);
    let era = y.div_euclid(400);
    let year_of_era = y - era * 400;
    let shifted_month = month as i32 + if month > 2 { -3 } else { 9 };
    let day_of_year = (153 * shifted_month + 2) / 5 + day as i32 - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    Some((era * 146097 + day_of_era - 719468) as i64)
}

pub fn unix_seconds(year: i32, month: u32, day: u32, hour: u32, minute: u32, second: u32) -> Option<i64> {
    if hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    Some(days_from_civil(year, month, day)? * 86_400 + hour as i64 * 3_600 + minute as i64 * 60 + second as i64)
}

pub fn day_delta(from: (i32, u32, u32), to: (i32, u32, u32)) -> Option<i64> {
    Some(days_from_civil(to.0, to.1, to.2)? - days_from_civil(from.0, from.1, from.2)?)
}

pub fn hands(h: u32, m: u32, s: u32) -> (f32, f32, f32) {
    let s = s as f32;
    let m = m as f32 + s / 60.0;
    let h = (h % 12) as f32 + m / 60.0;
    (h * 30.0, m * 6.0, s * 6.0)
}

pub fn cpu_percent(prev: (u64, u64), now: (u64, u64)) -> u8 {
    let idle = now.0.saturating_sub(prev.0);
    let total = now.1.saturating_sub(prev.1);
    if total == 0 {
        return 0;
    }
    (100 - (idle * 100 / total).min(100)) as u8
}

pub fn ring(n: u32, thickness: f32, frac: f32, fg: [u8; 3], track: [u8; 4]) -> Vec<u8> {
    let mut out = vec![0u8; (n * n * 4) as usize];
    let c = n as f32 / 2.0;
    let (ro, ri) = (c, c - thickness);
    let sweep = frac.clamp(0.0, 1.0) * std::f32::consts::TAU;
    const SS: u32 = 3;
    for y in 0..n {
        for x in 0..n {
            let (mut on, mut tr) = (0u32, 0u32);
            for sy in 0..SS {
                for sx in 0..SS {
                    let px = x as f32 + (sx as f32 + 0.5) / SS as f32 - c;
                    let py = y as f32 + (sy as f32 + 0.5) / SS as f32 - c;
                    let d = (px * px + py * py).sqrt();
                    if d > ro || d < ri {
                        continue;
                    }
                    let a = px.atan2(-py).rem_euclid(std::f32::consts::TAU);
                    if a <= sweep {
                        on += 1;
                    } else {
                        tr += 1;
                    }
                }
            }
            let n2 = (SS * SS) as f32;
            let (fa, ta) = (on as f32 / n2, tr as f32 / n2 * track[3] as f32 / 255.0);
            let a = (fa + ta).min(1.0);
            let i = ((y * n + x) * 4) as usize;
            for k in 0..3 {
                out[i + 2 - k] = (fg[k] as f32 * fa + track[k] as f32 * ta)
                    .round()
                    .min(255.0) as u8;
            }
            out[i + 3] = (a * 255.0).round() as u8;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placed_round_trips_and_skips_junk() {
        let list = vec![
            Placed {
                kind: Kind::Clock,
                x: 10,
                y: -20,
                monitor_device: crate::settings::ShortText::EMPTY,
            },
            Placed {
                kind: Kind::WorldClock,
                x: 300,
                y: 40,
                monitor_device: crate::settings::ShortText::new("\\\\.\\DISPLAY2"),
            },
        ];
        assert_eq!(from_text(&to_text(&list)), list);
        assert_eq!(
            from_text("nope 1 2\nclock x 3\nbattery 5 6\n"),
            vec![Placed {
                kind: Kind::Battery,
                x: 5,
                y: 6,
                monitor_device: crate::settings::ShortText::EMPTY
            }]
        );
        assert_eq!(from_text(&to_text(&list)), list);
    }

    #[test]
    fn free_spot_fills_column_then_moves_right() {
        let area = (0, 0, 1000, 400);
        let a = free_spot(&[], (164, 164), area, 20, 16);
        assert_eq!(a, (0, 0));
        let b = free_spot(&[(0, 0, 164, 164)], (164, 164), area, 20, 16);
        assert_eq!(b.0, 0);
        assert!(b.1 >= 180);
        let c = free_spot(
            &[(0, 0, 164, 164), (0, b.1, 164, 164)],
            (164, 164),
            area,
            20,
            16,
        );
        assert!(c.0 >= 180);
    }

    #[test]
    fn nearest_free_slides_off_an_occupied_spot() {
        let area = (0, 0, 1000, 1000);
        assert_eq!(
            nearest_free(&[], (100, 100), (300, 300), area, 10, 10),
            (300, 300)
        );
        let p = nearest_free(
            &[(300, 300, 100, 100)],
            (100, 100),
            (310, 300),
            area,
            10,
            10,
        );
        assert!(!overlaps((p.0, p.1, 100, 100), (300, 300, 100, 100), 10));
        assert!((p.0 - 310).abs() <= 130 && (p.1 - 300).abs() <= 130);
        assert_eq!(
            nearest_free(&[], (100, 100), (2000, -50), area, 10, 10),
            (900, 0)
        );
    }

    #[test]
    fn cells_never_overlap_and_stay_on_grid() {
        let grid = (8, 4);
        assert_eq!(first_cell(&[], (1, 1), grid), Some((0, 0)));
        assert_eq!(first_cell(&[(0, 0, 1, 1)], (1, 1), grid), Some((0, 1)));
        assert_eq!(first_cell(&[(0, 0, 1, 4)], (2, 1), grid), Some((1, 0)));
        assert_eq!(
            nearest_cell(&[(2, 1, 1, 1)], (1, 1), (2, 1), grid)
                .map(|p| (p.0 - 2).abs() + (p.1 - 1).abs()),
            Some(1)
        );
        assert_eq!(nearest_cell(&[], (2, 1), (20, -3), grid), Some((6, 0)));
        let full: Vec<Rect> = (0..8)
            .flat_map(|c| (0..4).map(move |r| (c, r, 1, 1)))
            .collect();
        assert_eq!(nearest_cell(&full, (1, 1), (0, 0), grid), None);
    }

    #[test]
    fn snap_rounds_to_grid() {
        assert_eq!(snap(27, 10, 20), 30);
        assert_eq!(snap(9, 10, 20), 10);
        assert_eq!(snap(-15, 0, 20), -20);
    }

    #[test]
    fn world_zone_catalog_has_dst_and_fractional_offset_cases() {
        for id in [
            "Asia/Jakarta",
            "Europe/London",
            "America/New_York",
            "Asia/Kolkata",
            "Asia/Kathmandu",
        ] {
            assert!(world_zone(id).is_some(), "missing zone {id}");
        }
        assert_eq!(legacy_world_zone_id("Singapura"), Some("Asia/Singapore"));
        assert_eq!(legacy_world_zone_id("Tokyo"), Some("Asia/Tokyo"));
        assert_eq!(legacy_world_zone_id("Dubai"), Some("Asia/Dubai"));
        assert_eq!(DEFAULT_WORLD_ZONE_IDS.len(), 4);
    }

    #[test]
    fn world_zone_order_and_labels_follow_language() {
        let english = world_zones_sorted(crate::i18n::Lang::En);
        assert!(english.windows(2).all(|pair| pair[0].label_en <= pair[1].label_en));
        assert_eq!(world_zone_label(world_zone("Asia/Singapore").unwrap(), crate::i18n::Lang::Id), "Singapura");
        assert_eq!(world_zone_label(world_zone("Asia/Singapore").unwrap(), crate::i18n::Lang::En), "Singapore");
    }

    #[test]
    fn world_clock_offsets_keep_half_and_quarter_hours() {
        assert_eq!(format_utc_offset(330), "+05:30");
        assert_eq!(format_utc_offset(345), "+05:45");
        assert_eq!(format_utc_offset(-210), "-03:30");
    }

    #[test]
    fn utc_calendar_arithmetic_handles_dst_transition_dates() {
        let before_london = unix_seconds(2026, 3, 29, 0, 59, 0).unwrap();
        let after_london = unix_seconds(2026, 3, 29, 1, 0, 0).unwrap();
        assert_eq!(after_london - before_london, 60);
        let before_new_york = unix_seconds(2026, 3, 8, 6, 59, 0).unwrap();
        let after_new_york = unix_seconds(2026, 3, 8, 7, 0, 0).unwrap();
        assert_eq!(after_new_york - before_new_york, 60);
        assert_eq!(format_utc_offset(330), "+05:30");
        assert_eq!(format_utc_offset(345), "+05:45");
        assert_eq!(day_delta((2026, 3, 28), (2026, 3, 29)), Some(1));
        assert_eq!(unix_seconds(2026, 2, 30, 0, 0, 0), None);
    }

    #[test]
    fn hand_angles() {
        assert_eq!(hands(3, 0, 0), (90.0, 0.0, 0.0));
        let (h, m, s) = hands(15, 30, 30);
        assert!((h - 105.25).abs() < 0.01 && (m - 183.0).abs() < 0.01 && (s - 180.0).abs() < 0.01);
    }

    #[test]
    fn cpu_percent_from_deltas() {
        assert_eq!(cpu_percent((100, 1000), (150, 1100)), 50);
        assert_eq!(cpu_percent((0, 0), (0, 0)), 0);
    }

    #[test]
    fn ring_draws_progress_from_the_top() {
        let n = 40;
        let px = ring(n, 6.0, 0.3, [0, 255, 0], [255, 255, 255, 60]);
        let at = |x: u32, y: u32| &px[((y * n + x) * 4) as usize..((y * n + x) * 4 + 4) as usize];
        assert!(at(36, 20)[1] > 200, "kanan (jam 3) masuk progres");
        assert!(at(4, 20)[1] < 120, "kiri (jam 9) belum");
        assert_eq!(at(20, 20)[3], 0, "tengah kosong");
    }
}
