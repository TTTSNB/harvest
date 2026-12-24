//! His day. The ledger counts whole days, and the day is the one on his wall: in an evening west of
//! Greenwich the day in UTC is already tomorrow, and on 31 December that is another year.
use harvest_core::read::Date;
use std::time::{SystemTime, UNIX_EPOCH};

/// The day `seconds` after 1970 where clocks stand `ahead` seconds of UTC.
pub fn day_at(seconds: i64, ahead: i64) -> Date {
    Date::of_unix(seconds.saturating_add(ahead))
}

pub fn today() -> Date {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX));
    on(since)
}

/// His day at `seconds` after 1970, for a clock that is handed in.
pub fn on(seconds: i64) -> Date {
    day_at(seconds, ahead())
}

/// How far the computer's clocks stand ahead of UTC now, in seconds.
#[cfg(windows)]
fn ahead() -> i64 {
    use windows::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};
    let mut zone = TIME_ZONE_INFORMATION::default();
    // SAFETY: the call writes into the one struct it is given.
    let season = unsafe { GetTimeZoneInformation(&mut zone) };
    // 0: no seasons; 1: standard; 2: summer. Anything else is a failure, and UTC is used.
    let extra = [0, zone.StandardBias, zone.DaylightBias].get(season as usize).copied();
    extra.map_or(0, |extra| -60 * i64::from(zone.Bias + extra))
}

/// Only development builds run elsewhere; they count in UTC.
#[cfg(not(windows))]
fn ahead() -> i64 { 0 }

#[cfg(test)]
mod tests {
    use super::*;

    /// Would fail if the day were that of UTC, or the offset were taken the wrong way.
    #[test]
    fn the_day_is_the_one_on_his_wall() {
        // 1 January 2026, 03:00 UTC.
        let night = 1_767_236_400;
        assert_eq!(day_at(night, -5 * 3_600), Date { year: 2025, month: 12, day: 31 });
        assert_eq!(day_at(night, 0), Date { year: 2026, month: 1, day: 1 });
        assert_eq!(day_at(night + 18 * 3_600, 5 * 3_600), Date { year: 2026, month: 1, day: 2 });
        assert!(today().year >= 2025);
    }
}
