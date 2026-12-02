use std::cell::RefCell;
use std::collections::HashMap;
use windows::Globalization::Calendar;
use windows::Foundation::DateTime;
use windows_core::HSTRING;

const TICKS_PER_SECOND: i64 = 10_000_000;
const UNIX_EPOCH_TICKS: i64 = 116_444_736_000_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ZonedTime {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
    pub utc_offset_minutes: i32,
    pub daylight_saving: bool,
}

thread_local! {
    static CALENDARS: RefCell<HashMap<String, Calendar>> = RefCell::new(HashMap::new());
}

/// Converts a Unix UTC timestamp using the Windows IANA timezone database.
/// Calendar instances are cached on the calling thread and are not shared across apartments.
pub fn at_utc(zone_id: &str, unix_seconds: i64) -> Option<ZonedTime> {
    let ticks = unix_seconds
        .checked_mul(TICKS_PER_SECOND)?
        .checked_add(UNIX_EPOCH_TICKS)?;
    CALENDARS.with(|cache| {
        let mut cache = cache.try_borrow_mut().ok()?;
        if !cache.contains_key(zone_id) {
            let calendar = Calendar::new().ok()?;
            calendar.ChangeTimeZone(&HSTRING::from(zone_id)).ok()?;
            cache.insert(zone_id.to_owned(), calendar);
        }
        let calendar = cache.get(zone_id)?;
        calendar.SetDateTime(DateTime { UniversalTime: ticks }).ok()?;
        let year = calendar.Year().ok()?;
        let month = calendar.Month().ok()?;
        let day = calendar.Day().ok()?;
        let hour = calendar.Hour().ok()?;
        let minute = calendar.Minute().ok()?;
        let second = calendar.Second().ok()?;
        let local_seconds = nacre_core::widgets::unix_seconds(
            year,
            month as u32,
            day as u32,
            hour as u32,
            minute as u32,
            second as u32,
        )?;
        Some(ZonedTime {
            year,
            month: month as u32,
            day: day as u32,
            hour: hour as u32,
            minute: minute as u32,
            second: second as u32,
            utc_offset_minutes: ((local_seconds - unix_seconds) / 60) as i32,
            daylight_saving: calendar.IsDaylightSavingTime().ok()?,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};

    struct Apartment(bool);

    impl Apartment {
        fn initialize() -> Self {
            // SAFETY: the test thread initializes an STA before using the WinRT Calendar projection.
            Self(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok())
        }
    }

    impl Drop for Apartment {
        fn drop(&mut self) {
            CALENDARS.with(|cache| cache.borrow_mut().clear());
            if self.0 {
                // SAFETY: this balances the successful CoInitializeEx call on the current test thread.
                unsafe { CoUninitialize() };
            }
        }
    }

    fn assert_time(
        id: &str,
        utc: (i32, u32, u32, u32, u32),
        local: (i32, u32, u32, u32, u32),
        offset: i32,
        dst: bool,
    ) {
        let timestamp = nacre_core::widgets::unix_seconds(
            utc.0, utc.1, utc.2, utc.3, utc.4, 0,
        )
        .unwrap();
        let converted = at_utc(id, timestamp).expect("Windows timezone conversion failed");
        assert_eq!(
            (converted.year, converted.month, converted.day, converted.hour, converted.minute),
            local
        );
        assert_eq!(converted.utc_offset_minutes, offset);
        assert_eq!(converted.daylight_saving, dst);
    }

    #[test]
    fn fixed_instants_cover_dst_edges_and_non_dst_fractional_offsets() {
        let _apartment = Apartment::initialize();
        assert_time(
            "Europe/London",
            (2026, 3, 29, 0, 59),
            (2026, 3, 29, 0, 59),
            0,
            false,
        );
        assert_time(
            "Europe/London",
            (2026, 3, 29, 1, 0),
            (2026, 3, 29, 2, 0),
            60,
            true,
        );
        assert_time(
            "America/New_York",
            (2026, 3, 8, 6, 59),
            (2026, 3, 8, 1, 59),
            -300,
            false,
        );
        assert_time(
            "America/New_York",
            (2026, 3, 8, 7, 0),
            (2026, 3, 8, 3, 0),
            -240,
            true,
        );
        assert_time(
            "Asia/Jakarta",
            (2026, 3, 29, 1, 0),
            (2026, 3, 29, 8, 0),
            420,
            false,
        );
        assert_time(
            "Asia/Kolkata",
            (2026, 3, 29, 1, 0),
            (2026, 3, 29, 6, 30),
            330,
            false,
        );
        assert_time(
            "Asia/Kathmandu",
            (2026, 3, 29, 1, 0),
            (2026, 3, 29, 6, 45),
            345,
            false,
        );
    }
}
