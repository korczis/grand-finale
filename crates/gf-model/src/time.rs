//! Virtual time: UTC instants as whole seconds and spans written as `<n>d`, `<n>h` or `<n>m`.
//!
//! Plans are human-edited, so instants are RFC 3339 strings restricted to the one canonical form
//! `YYYY-MM-DDTHH:MM:SSZ` and spans are short strings. The runtime never reads a wall clock: every
//! instant comes from the plan, the evidence log or the caller's `now`.

use std::fmt;

/// Seconds since 1970-01-01T00:00:00Z.
pub type Instant = i64;

pub const MINUTE: i64 = 60;
pub const HOUR: i64 = 3600;
pub const DAY: i64 = 86_400;

/// How long after its end a window waits for the reports that cover its whole span. A true report
/// about the whole window cannot arrive before the window ends.
pub const HEALTH_SETTLE: Instant = HOUR;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeError(pub String);

impl fmt::Display for TimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn days_in_month(y: i64, m: i64) -> i64 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        _ => 28,
    }
}

/// Parse `YYYY-MM-DDTHH:MM:SSZ` (the only accepted form).
pub fn parse_instant(s: &str) -> Result<Instant, TimeError> {
    let err = || {
        TimeError(format!(
            "'{s}' is not an instant of the form YYYY-MM-DDTHH:MM:SSZ"
        ))
    };
    let b = s.as_bytes();
    if b.len() != 20
        || b[4] != b'-'
        || b[7] != b'-'
        || b[10] != b'T'
        || b[13] != b':'
        || b[16] != b':'
        || b[19] != b'Z'
    {
        return Err(err());
    }
    let num = |r: std::ops::Range<usize>| -> Result<i64, TimeError> {
        let part = &s[r];
        if !part.bytes().all(|c| c.is_ascii_digit()) {
            return Err(err());
        }
        part.parse::<i64>().map_err(|_| err())
    };
    let (y, mo, d, h, mi, se) = (
        num(0..4)?,
        num(5..7)?,
        num(8..10)?,
        num(11..13)?,
        num(14..16)?,
        num(17..19)?,
    );
    if !(1970..=9999).contains(&y)
        || !(1..=12).contains(&mo)
        || d < 1
        || d > days_in_month(y, mo)
        || h > 23
        || mi > 59
        || se > 59
    {
        return Err(err());
    }
    Ok(days_from_civil(y, mo, d) * DAY + h * HOUR + mi * MINUTE + se)
}

/// Format an instant in the canonical form.
pub fn format_instant(t: Instant) -> String {
    let days = t.div_euclid(DAY);
    let secs = t.rem_euclid(DAY);
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        secs / HOUR,
        (secs % HOUR) / MINUTE,
        secs % MINUTE
    )
}

/// Parse a span: one or more `<n><unit>` segments with units in the order d, h, m
/// (`14d`, `36h`, `90m`, `8d6h`, `0h`). Numbers have no leading zeros; each is at most 99999.
pub fn parse_span(s: &str) -> Result<i64, TimeError> {
    let err = || TimeError(format!("'{s}' is not a span such as 14d, 36h, 90m or 8d6h"));
    if s.is_empty() {
        return Err(err());
    }
    let mut total = 0i64;
    let mut rest = s;
    let mut last_rank = 0;
    while !rest.is_empty() {
        let digits = rest.bytes().take_while(|c| c.is_ascii_digit()).count();
        if digits == 0 || digits > 5 || digits == rest.len() {
            return Err(err());
        }
        let n = &rest[..digits];
        if n.len() > 1 && n.starts_with('0') {
            return Err(err());
        }
        let (mul, rank) = match &rest[digits..digits + 1] {
            "d" => (DAY, 1),
            "h" => (HOUR, 2),
            "m" => (MINUTE, 3),
            _ => return Err(err()),
        };
        if rank <= last_rank {
            return Err(err());
        }
        last_rank = rank;
        total += n.parse::<i64>().map_err(|_| err())? * mul;
        rest = &rest[digits + 1..];
    }
    Ok(total)
}

/// Format seconds as a canonical span (`0m` for zero).
pub fn format_span(secs: i64) -> String {
    let (d, h, m) = (secs / DAY, (secs % DAY) / HOUR, (secs % HOUR) / MINUTE);
    let mut out = String::new();
    if d > 0 {
        out.push_str(&format!("{d}d"));
    }
    if h > 0 {
        out.push_str(&format!("{h}h"));
    }
    if m > 0 || out.is_empty() {
        out.push_str(&format!("{m}m"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn known_instants() {
        assert_eq!(parse_instant("1970-01-01T00:00:00Z").unwrap(), 0);
        assert_eq!(
            parse_instant("2027-01-04T09:00:00Z").unwrap(),
            1_799_053_200
        );
        assert_eq!(format_instant(1_799_053_200), "2027-01-04T09:00:00Z");
        assert!(parse_instant("2027-02-29T00:00:00Z").is_err());
        assert!(parse_instant("2028-02-29T00:00:00Z").is_ok());
        assert!(parse_instant("2027-01-04 09:00:00Z").is_err());
        assert!(parse_instant("2027-01-04T09:00:00+01:00").is_err());
    }

    #[test]
    fn spans() {
        assert_eq!(parse_span("14d").unwrap(), 14 * DAY);
        assert_eq!(parse_span("36h").unwrap(), 36 * HOUR);
        assert_eq!(parse_span("90m").unwrap(), 90 * MINUTE);
        assert_eq!(parse_span("8d6h").unwrap(), 8 * DAY + 6 * HOUR);
        assert_eq!(parse_span("0h").unwrap(), 0);
        for bad in [
            "", "d", "07d", "1w", "-1d", "1.5d", "123456d", "6h8d", "1d1d", "5",
        ] {
            assert!(parse_span(bad).is_err(), "{bad}");
        }
        assert_eq!(format_span(7 * DAY), "7d");
        assert_eq!(format_span(30 * HOUR), "1d6h");
        assert_eq!(format_span(0), "0m");
    }

    proptest! {
        #[test]
        fn span_roundtrip(secs in 0i64..(99_999 * MINUTE)) {
            let secs = secs - secs % MINUTE;
            prop_assert_eq!(parse_span(&format_span(secs)).unwrap(), secs);
        }

        #[test]
        fn instant_roundtrip(t in 0i64..253_402_300_799) {
            prop_assert_eq!(parse_instant(&format_instant(t)).unwrap(), t);
        }
    }
}
