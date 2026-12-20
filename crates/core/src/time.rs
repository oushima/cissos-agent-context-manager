//! Pure-std UTC timestamp formatting (zero dependency on `chrono`).

use std::time::{SystemTime, UNIX_EPOCH};

/// Current Unix epoch seconds.
pub fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// Convert days since 1970-01-01 to `(year, month, day)` (Howard Hinnant's
/// civil-from-days algorithm).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = u64::try_from(z - era * 146_097).unwrap_or(0);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = i64::try_from(yoe).unwrap_or(0) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (
        y,
        u32::try_from(m).unwrap_or(1),
        u32::try_from(d).unwrap_or(1),
    )
}

fn parts(epoch_secs: i64) -> (i64, u32, u32, u32, u32, u32) {
    let days = epoch_secs.div_euclid(86_400);
    let sod = u32::try_from(epoch_secs.rem_euclid(86_400)).unwrap_or(0);
    let (year, month, day) = civil_from_days(days);
    let hour = sod / 3600;
    let minute = (sod % 3600) / 60;
    let sec = sod % 60;
    (year, month, day, hour, minute, sec)
}

/// Format epoch seconds as RFC 3339 UTC (`YYYY-MM-DDTHH:MM:SSZ`).
pub fn rfc3339(epoch_secs: i64) -> String {
    let (year, month, day, hour, minute, sec) = parts(epoch_secs);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{sec:02}Z")
}

/// Format epoch seconds as compact UTC (`YYYYMMDDTHHMMSSZ`), safe for Git
/// branch names and backup directories.
pub fn compact_utc(epoch_secs: i64) -> String {
    let (year, month, day, hour, minute, sec) = parts(epoch_secs);
    format!("{year:04}{month:02}{day:02}T{hour:02}{minute:02}{sec:02}Z")
}

/// Current time as RFC 3339 UTC.
pub fn now_rfc3339() -> String {
    rfc3339(now_secs())
}

/// Current time as compact UTC.
pub fn now_compact_utc() -> String {
    compact_utc(now_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_known_timestamps() {
        assert_eq!(rfc3339(0), "1970-01-01T00:00:00Z");
        assert_eq!(compact_utc(0), "19700101T000000Z");
        assert_eq!(rfc3339(1_767_225_600), "2026-01-01T00:00:00Z");
        assert_eq!(compact_utc(1_767_225_600), "20260101T000000Z");
    }
}
