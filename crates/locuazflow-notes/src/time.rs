//! Minimal UTC timestamp helpers without pulling in a date/time crate.

use std::time::{SystemTime, UNIX_EPOCH};

/// Current UTC timestamp as whole seconds since the Unix epoch.
pub fn now_unix_seconds() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// Formats a Unix timestamp (seconds since 1970-01-01T00:00:00Z) as ISO-8601
/// UTC (`YYYY-MM-DDTHH:MM:SSZ`).
///
/// Uses Howard Hinnant's civil-from-days algorithm so it handles leap years
/// and pre-1970 timestamps without extra dependencies.
pub fn format_iso8601_utc(unix_seconds: i64) -> String {
    let days = unix_seconds.div_euclid(86_400);
    let secs_of_day = unix_seconds.rem_euclid(86_400);

    let hour = secs_of_day / 3_600;
    let minute = (secs_of_day % 3_600) / 60;
    let second = secs_of_day % 60;

    let (year, month, day) = civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

/// Formats milliseconds for SRT (`HH:MM:SS,mmm`) or WebVTT (`HH:MM:SS.mmm`).
pub fn format_subtitle_time(ms: u64, decimal_separator: char) -> String {
    let millis = ms % 1_000;
    let total_secs = ms / 1_000;
    let secs = total_secs % 60;
    let total_mins = total_secs / 60;
    let mins = total_mins % 60;
    let hours = total_mins / 60;
    format!("{hours:02}:{mins:02}:{secs:02}{decimal_separator}{millis:03}")
}

/// Converts days since 1970-01-01 to proleptic Gregorian `(year, month, day)`.
fn civil_from_days(days_since_epoch: i64) -> (i64, u32, u32) {
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64; // [0, 146096]
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = doy - (153 * mp + 2) / 5 + 1; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 }; // [1, 12]
    let year = y + i64::from(m <= 2);
    (year, m as u32, d as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_known_utc_timestamps() {
        assert_eq!(format_iso8601_utc(0), "1970-01-01T00:00:00Z");
        // 2026-12-18T17:10:12Z
        assert_eq!(format_iso8601_utc(1_797_613_812), "2026-12-18T17:10:12Z");
        // Leap day 2024-02-29T23:59:59Z
        assert_eq!(format_iso8601_utc(1_709_251_199), "2024-02-29T23:59:59Z");
        // One second before Unix epoch
        assert_eq!(format_iso8601_utc(-1), "1969-12-31T23:59:59Z");
    }

    #[test]
    fn formats_subtitle_timestamps() {
        assert_eq!(format_subtitle_time(0, ','), "00:00:00,000");
        assert_eq!(format_subtitle_time(3_723_456, ','), "01:02:03,456");
        assert_eq!(format_subtitle_time(3_723_456, '.'), "01:02:03.456");
    }
}
