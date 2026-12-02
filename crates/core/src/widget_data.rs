use crate::island::calendar;

pub const MAX_NOTE_BYTES: usize = 64 * 1024;
pub const MAX_EVENTS: usize = 128;
pub const MAX_EVENT_TITLE_CHARS: usize = 100;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NetRate {
    pub download_bytes_s: u64,
    pub upload_bytes_s: u64,
}

/// Handles legacy 32-bit counter wrap; a decreasing 64-bit counter is treated as reset.
pub fn counter_delta(previous: u64, current: u64, width_bits: u8) -> u64 {
    if current >= previous {
        return current - previous;
    }
    if width_bits == 32
        && previous > (u32::MAX as u64 * 3 / 4)
        && current < (u32::MAX as u64 / 4)
    {
        (u32::MAX as u64 - previous) + 1 + current
    } else {
        current
    }
}

pub fn validate_note(text: &str) -> Result<(), &'static str> {
    if text.len() > MAX_NOTE_BYTES {
        return Err("note too large");
    }
    if text
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    {
        return Err("control character");
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalEvent {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub title: String,
}

impl LocalEvent {
    pub fn date_key(&self) -> (i32, u32, u32) {
        (self.year, self.month, self.day)
    }
}

pub fn parse_events(text: &str) -> Result<Vec<LocalEvent>, &'static str> {
    if text.len() > MAX_NOTE_BYTES {
        return Err("event file too large");
    }
    let mut events = Vec::new();
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        if events.len() == MAX_EVENTS {
            return Err("too many events");
        }
        let (date, title) = line.split_once('|').ok_or("invalid event row")?;
        let mut date = date.split('-');
        let year = date
            .next()
            .ok_or("invalid event date")?
            .parse::<i32>()
            .map_err(|_| "invalid event date")?;
        let month = date
            .next()
            .ok_or("invalid event date")?
            .parse::<u32>()
            .map_err(|_| "invalid event date")?;
        let day = date
            .next()
            .ok_or("invalid event date")?
            .parse::<u32>()
            .map_err(|_| "invalid event date")?;
        if date.next().is_some()
            || !(1900..=9999).contains(&year)
            || !(1..=12).contains(&month)
            || !(1..=calendar::days_in_month(year, month)).contains(&day)
        {
            return Err("invalid event date");
        }
        let title = title.trim();
        if title.is_empty()
            || title.chars().count() > MAX_EVENT_TITLE_CHARS
            || title.contains('|')
            || title.chars().any(char::is_control)
        {
            return Err("invalid event title");
        }
        events.push(LocalEvent {
            year,
            month,
            day,
            title: title.to_string(),
        });
    }
    Ok(events)
}

pub fn encode_events(events: &[LocalEvent]) -> Result<String, &'static str> {
    if events.len() > MAX_EVENTS {
        return Err("too many events");
    }
    let mut out = String::new();
    for event in events {
        if !(1900..=9999).contains(&event.year)
            || !(1..=12).contains(&event.month)
            || !(1..=calendar::days_in_month(event.year, event.month)).contains(&event.day)
            || event.title.trim().is_empty()
            || event.title.chars().count() > MAX_EVENT_TITLE_CHARS
            || event.title.chars().any(char::is_control)
            || event.title.contains('|')
        {
            return Err("invalid event");
        }
        out.push_str(&format!(
            "{:04}-{:02}-{:02}|{}\n",
            event.year,
            event.month,
            event.day,
            event.title.trim()
        ));
        if out.len() > MAX_NOTE_BYTES {
            return Err("event file too large");
        }
    }
    Ok(out)
}

pub fn valid_coordinates(latitude: f64, longitude: f64) -> bool {
    latitude.is_finite()
        && longitude.is_finite()
        && (-90.0..=90.0).contains(&latitude)
        && (-180.0..=180.0).contains(&longitude)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counter_deltas_cover_u32_wrap_u64_and_counter_reset() {
        assert_eq!(counter_delta(100, 180, 64), 80);
        assert_eq!(counter_delta(u32::MAX as u64 - 2, 3, 32), 6);
        assert_eq!(counter_delta(900, 12, 64), 12);
        assert_eq!(counter_delta(900, 12, 32), 12);
    }

    #[test]
    fn notes_accept_plain_text_and_reject_controls_or_oversize() {
        assert!(validate_note("baris 1\nbaris 2\ttab").is_ok());
        assert_eq!(validate_note("teks\0rusak"), Err("control character"));
        assert_eq!(
            validate_note(&"x".repeat(MAX_NOTE_BYTES + 1)),
            Err("note too large")
        );
    }

    #[test]
    fn local_events_round_trip_and_reject_malformed_dates_or_titles() {
        let input = "2024-02-29|Kabisat\n2026-12-31|Akhir tahun\n";
        let events = parse_events(input).unwrap();
        assert_eq!(
            parse_events(&encode_events(&events).unwrap()).unwrap(),
            events
        );
        assert_eq!(
            parse_events("2025-02-29|Salah tanggal"),
            Err("invalid event date")
        );
        assert_eq!(
            parse_events("2026-01-01|baris\u{1}baru"),
            Err("invalid event title")
        );
        assert_eq!(parse_events("2026-01-01|judul|tambahan"), Err("invalid event title"));
        assert_eq!(parse_events("junk"), Err("invalid event row"));
    }

    #[test]
    fn weather_coordinates_are_finite_and_in_range() {
        assert!(valid_coordinates(-6.2, 106.8));
        assert!(!valid_coordinates(90.01, 0.0));
        assert!(!valid_coordinates(f64::NAN, 0.0));
    }
}
