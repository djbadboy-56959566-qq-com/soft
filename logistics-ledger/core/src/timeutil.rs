//! Shanghai-time ISO timestamps, byte-compatible with the legacy
//! `nowShanghaiIso` / `toShanghaiIso` in packages/core/src/fileMeta.ts:
//! `YYYY-MM-DDTHH:mm:ss.sss+08:00`.

use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// days since epoch -> (year, month, day), Howard Hinnant's algorithm.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 } as i64;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

pub fn shanghai_iso(ms: i64) -> String {
    let shifted = ms + 8 * 3_600_000;
    let days = shifted.div_euclid(86_400_000);
    let tod = shifted.rem_euclid(86_400_000);
    let (y, mo, d) = civil_from_days(days);
    let (h, mi, s, milli) = (
        tod / 3_600_000,
        (tod % 3_600_000) / 60_000,
        (tod % 60_000) / 1000,
        tod % 1000,
    );
    format!("{y:04}-{mo:02}-{d:02}T{h:02}:{mi:02}:{s:02}.{milli:03}+08:00")
}

pub fn now_shanghai_iso() -> String {
    shanghai_iso(now_ms())
}

/// Parse an ISO-8601 timestamp to epoch ms. Accepts the legacy shapes:
/// with/without millis, `Z` or `±HH:MM` offset, or naive (treated as UTC,
/// matching JS Date.parse for date-time without offset is local time; our
/// stored values always carry an offset, so this only affects foreign data).
pub fn parse_iso_ms(iso: &str) -> Option<i64> {
    let s = iso.trim();
    if s.len() < 19 {
        return None;
    }
    let num = |a: usize, b: usize| s.get(a..b)?.parse::<i64>().ok();
    let (y, mo, d) = (num(0, 4)?, num(5, 7)? as u32, num(8, 10)? as u32);
    if s.as_bytes().get(10) != Some(&b'T') && s.as_bytes().get(10) != Some(&b' ') {
        return None;
    }
    let (h, mi, sec) = (num(11, 13)?, num(14, 16)?, num(17, 19)?);
    let mut idx = 19;
    let mut milli = 0i64;
    if s.as_bytes().get(idx) == Some(&b'.') {
        let start = idx + 1;
        let mut end = start;
        while end < s.len() && s.as_bytes()[end].is_ascii_digit() {
            end += 1;
        }
        let frac = &s[start..end];
        if frac.is_empty() {
            return None;
        }
        let mut v: i64 = frac.parse().ok()?;
        for _ in frac.len()..3 {
            v *= 10;
        }
        if frac.len() > 3 {
            v /= 10i64.pow((frac.len() - 3) as u32);
        }
        milli = v;
        idx = end;
    }
    let rest = &s[idx..];
    let offset_ms: i64 = if rest.is_empty() || rest == "Z" || rest == "z" {
        0
    } else if rest.len() == 6 && (rest.starts_with('+') || rest.starts_with('-')) {
        let sign = if rest.starts_with('-') { -1 } else { 1 };
        let oh: i64 = rest[1..3].parse().ok()?;
        let om: i64 = rest[4..6].parse().ok()?;
        sign * (oh * 3_600_000 + om * 60_000)
    } else if rest.len() == 5 && (rest.starts_with('+') || rest.starts_with('-')) {
        let sign = if rest.starts_with('-') { -1 } else { 1 };
        let oh: i64 = rest[1..3].parse().ok()?;
        let om: i64 = rest[3..5].parse().ok()?;
        sign * (oh * 3_600_000 + om * 60_000)
    } else {
        return None;
    };
    let days = days_from_civil(y, mo, d);
    Some(days * 86_400_000 + h * 3_600_000 + mi * 60_000 + sec * 1000 + milli - offset_ms)
}

fn is_shanghai_iso(s: &str) -> bool {
    // ^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d{3})?\+08:00$
    let b = s.as_bytes();
    let digit = |i: usize| b.get(i).map(|c| c.is_ascii_digit()).unwrap_or(false);
    let base = s.len() == 25 || s.len() == 29;
    base && [0, 1, 2, 3, 5, 6, 8, 9, 11, 12, 14, 15, 17, 18]
        .iter()
        .all(|&i| digit(i))
        && s.ends_with("+08:00")
}

/// Legacy `toShanghaiIso`: already-Shanghai values pass through unchanged,
/// other parseable values are converted, unparseable values pass through.
pub fn to_shanghai_iso(iso: &str) -> String {
    if is_shanghai_iso(iso) {
        return iso.to_string();
    }
    match parse_iso_ms(iso) {
        Some(ms) => shanghai_iso(ms),
        None => iso.to_string(),
    }
}

/// Legacy merge timestamp comparison: second-precision timestamps count as
/// end-of-second (+999ms) so desktop-written records are not unfairly old.
pub fn merge_ts_ms(iso: Option<&str>) -> i64 {
    let Some(iso) = iso else { return 0 };
    let Some(ms) = parse_iso_ms(iso) else { return 0 };
    let no_ms = {
        let s = iso.trim();
        // ^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(Z|[+-]\d{2}:\d{2})$
        (s.len() == 20 && s.ends_with('Z')) || (s.len() == 25 && !s[19..].starts_with('.'))
    };
    if no_ms {
        ms + 999
    } else {
        ms
    }
}

pub fn short_device_id(device_id: &str) -> String {
    let v = device_id.trim();
    if v.is_empty() {
        return "unknown".to_string();
    }
    if v.chars().count() <= 8 {
        v.to_string()
    } else {
        v.chars().skip(v.chars().count() - 8).collect()
    }
}

/// Today in Shanghai as (year, month, day).
pub fn today_shanghai() -> (i64, u32, u32) {
    let shifted = now_ms() + 8 * 3_600_000;
    civil_from_days(shifted.div_euclid(86_400_000))
}

pub fn format_utc_backup_stamp(ms: i64) -> String {
    // backup-YYYY-MM-DD-HH-mm-ss (UTC), desktop-compatible name body.
    let days = ms.div_euclid(86_400_000);
    let tod = ms.rem_euclid(86_400_000);
    let (y, mo, d) = civil_from_days(days);
    format!(
        "{y:04}-{mo:02}-{d:02}-{:02}-{:02}-{:02}",
        tod / 3_600_000,
        (tod % 3_600_000) / 60_000,
        (tod % 60_000) / 1000
    )
}

pub fn utc_ms(y: i64, mo: u32, d: u32, h: i64, mi: i64, s: i64, milli: i64) -> i64 {
    days_from_civil(y, mo, d) * 86_400_000 + h * 3_600_000 + mi * 60_000 + s * 1000 + milli
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shanghai_roundtrip() {
        assert_eq!(shanghai_iso(0), "1970-01-01T08:00:00.000+08:00");
        assert_eq!(
            parse_iso_ms("2026-12-16T12:00:00.123+08:00"),
            parse_iso_ms("2026-12-16T04:00:00.123Z")
        );
        assert_eq!(
            to_shanghai_iso("2026-12-16T04:00:00Z"),
            "2026-12-16T12:00:00.000+08:00"
        );
        assert_eq!(
            to_shanghai_iso("2026-12-16T12:00:00+08:00"),
            "2026-12-16T12:00:00+08:00"
        );
        assert_eq!(to_shanghai_iso("garbage"), "garbage");
    }

    #[test]
    fn merge_ts_second_precision() {
        let a = merge_ts_ms(Some("2026-12-16T12:00:00+08:00"));
        let b = merge_ts_ms(Some("2026-12-16T12:00:00.500+08:00"));
        assert!(a > b);
        assert_eq!(merge_ts_ms(None), 0);
        assert_eq!(merge_ts_ms(Some("nope")), 0);
    }
}
