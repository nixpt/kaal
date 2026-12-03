//! RFC 2822 date-time output and input, matching chrono 0.4's `to_rfc2822` and
//! `parse_from_rfc2822` (obsolete zone names, comments and 2-digit years included).

use crate::date::{Date, Weekday};
use crate::error::ParseError;
use crate::rfc3339::number;
use crate::zoned::Zoned;
use crate::{Offset, Timestamp};
use core::fmt;

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

fn weekday_name(w: Weekday) -> &'static str {
    match w {
        Weekday::Mon => "Mon",
        Weekday::Tue => "Tue",
        Weekday::Wed => "Wed",
        Weekday::Thu => "Thu",
        Weekday::Fri => "Fri",
        Weekday::Sat => "Sat",
        Weekday::Sun => "Sun",
    }
}

/// `Tue, 14 Nov 2023 22:13:20 +0000`, the form chrono prints.
///
/// Panics outside years 0 to 9999, where chrono's formatter panics too.
pub(crate) fn write(w: &mut dyn fmt::Write, z: &Zoned) -> fmt::Result {
    let date = z.date();
    let time = z.time();
    let year = date.year();
    if !(0..=9999).contains(&year) {
        panic!("`to_rfc2822` does not support years outside 0..=9999");
    }
    write!(
        w,
        "{}, {} {} {:04} {:02}:{:02}:{:02} ",
        weekday_name(date.weekday()),
        date.day(),
        MONTHS[date.month() as usize - 1],
        year,
        time.hour(),
        time.minute(),
        time.second()
    )?;
    let secs = z.offset().as_secs();
    let sign = if secs < 0 { '-' } else { '+' };
    // Seconds round to the nearest minute (half away from zero), as in chrono.
    let minutes = (secs.abs() + 30) / 60;
    write!(w, "{sign}{:02}{:02}", minutes / 60, minutes % 60)
}

/// At least one whitespace character, then skip the rest.
fn space(s: &str) -> Result<&str, ParseError> {
    let rest = s.trim_start();
    if rest.len() < s.len() {
        Ok(rest)
    } else if s.is_empty() {
        Err(ParseError::TOO_SHORT)
    } else {
        Err(ParseError::INVALID)
    }
}

/// Exactly one given ASCII character.
fn literal(s: &str, c: u8) -> Result<&str, ParseError> {
    match s.as_bytes().first() {
        Some(&b) if b == c => Ok(&s[1..]),
        Some(_) => Err(ParseError::INVALID),
        None => Err(ParseError::TOO_SHORT),
    }
}

/// A three-letter weekday name, matched case-insensitively.
fn weekday3(s: &str) -> Result<(&str, Weekday), ParseError> {
    let b = s.as_bytes();
    if b.len() < 3 {
        return Err(ParseError::TOO_SHORT);
    }
    let w = match (b[0] | 32, b[1] | 32, b[2] | 32) {
        (b'm', b'o', b'n') => Weekday::Mon,
        (b't', b'u', b'e') => Weekday::Tue,
        (b'w', b'e', b'd') => Weekday::Wed,
        (b't', b'h', b'u') => Weekday::Thu,
        (b'f', b'r', b'i') => Weekday::Fri,
        (b's', b'a', b't') => Weekday::Sat,
        (b's', b'u', b'n') => Weekday::Sun,
        _ => return Err(ParseError::INVALID),
    };
    Ok((&s[3..], w))
}

/// A three-letter month name, matched case-insensitively.
fn month3(s: &str) -> Result<(&str, i64), ParseError> {
    let b = s.as_bytes();
    if b.len() < 3 {
        return Err(ParseError::TOO_SHORT);
    }
    let m = match (b[0] | 32, b[1] | 32, b[2] | 32) {
        (b'j', b'a', b'n') => 1,
        (b'f', b'e', b'b') => 2,
        (b'm', b'a', b'r') => 3,
        (b'a', b'p', b'r') => 4,
        (b'm', b'a', b'y') => 5,
        (b'j', b'u', b'n') => 6,
        (b'j', b'u', b'l') => 7,
        (b'a', b'u', b'g') => 8,
        (b's', b'e', b'p') => 9,
        (b'o', b'c', b't') => 10,
        (b'n', b'o', b'v') => 11,
        (b'd', b'e', b'c') => 12,
        _ => return Err(ParseError::INVALID),
    };
    Ok((&s[3..], m))
}

/// A zone: `+HHMM`/`-HHMM` (hours up to 99, minutes up to 59, range-checked by
/// the caller), or the whole alphabetic run as an obsolete name.
fn zone(s: &str) -> Result<(&str, i64), ParseError> {
    let b = s.as_bytes();
    let upto = b
        .iter()
        .position(|c| !c.is_ascii_alphabetic())
        .unwrap_or(b.len());
    if upto > 0 {
        let name = &b[..upto];
        let rest = &s[upto..];
        let is = |n: &[u8]| name.eq_ignore_ascii_case(n);
        let hours = if is(b"gmt") || is(b"ut") || is(b"z") {
            0
        } else if is(b"edt") {
            -4
        } else if is(b"est") || is(b"cdt") {
            -5
        } else if is(b"cst") || is(b"mdt") {
            -6
        } else if is(b"mst") || is(b"pdt") {
            -7
        } else if is(b"pst") {
            -8
        } else if name.len() == 1 && !name[0].eq_ignore_ascii_case(&b'j') {
            // Military letters read as -0000.
            0
        } else {
            return Err(ParseError::INVALID);
        };
        return Ok((rest, hours * 3600));
    }

    let (negative, rest) = match s.chars().next() {
        Some('+') => (false, &s[1..]),
        Some('-') => (true, &s[1..]),
        Some(_) => return Err(ParseError::INVALID),
        None => return Err(ParseError::TOO_SHORT),
    };
    let b = rest.as_bytes();
    if b.len() < 2 {
        return Err(ParseError::TOO_SHORT);
    }
    if !(b[0].is_ascii_digit() && b[1].is_ascii_digit()) {
        return Err(ParseError::INVALID);
    }
    let hours = i64::from((b[0] - b'0') * 10 + (b[1] - b'0'));
    let rest = &rest[2..];
    let b = rest.as_bytes();
    if b.len() < 2 {
        return Err(ParseError::TOO_SHORT);
    }
    let minutes = match (b[0], b[1]) {
        (m1 @ b'0'..=b'5', m2 @ b'0'..=b'9') => i64::from((m1 - b'0') * 10 + (m2 - b'0')),
        (b'6'..=b'9', b'0'..=b'9') => return Err(ParseError::OUT_OF_RANGE),
        _ => return Err(ParseError::INVALID),
    };
    let secs = hours * 3600 + minutes * 60;
    Ok((&rest[2..], if negative { -secs } else { secs }))
}

/// One comment, with leading whitespace: parentheses nest and a backslash
/// escapes the next byte. Returns what follows the closing parenthesis.
fn comment(s: &str) -> Result<&str, ParseError> {
    let s = s.trim_start();
    let mut depth = 0usize;
    let mut escaped = false;
    for (i, c) in s.bytes().enumerate() {
        if depth == 0 {
            if c != b'(' {
                return Err(ParseError::INVALID);
            }
            depth = 1;
        } else if escaped {
            escaped = false;
        } else if c == b'\\' {
            escaped = true;
        } else if c == b'(' {
            depth += 1;
        } else if c == b')' {
            depth -= 1;
            if depth == 0 {
                return Ok(&s[i + 1..]);
            }
        }
    }
    Err(ParseError::TOO_SHORT)
}

/// Parses RFC 2822 in the order chrono does, so errors come out the same:
/// a weekday name must be followed by a comma, whitespace is allowed around the
/// colons, a zone is a numeric offset or a whole alphabetic run (`GMT`, `UT`,
/// `EST`..`PDT`, or one letter but `J`), and comments nest and take escapes.
/// Years of 2 or 3 digits are widened, seconds are optional, and a leap second
/// reads as the first instant of the next second (the one documented difference).
pub(crate) fn parse(s: &str) -> Result<Zoned, ParseError> {
    let mut r = s.trim_start();
    let mut weekday = None;
    if let Ok((rest, w)) = weekday3(r) {
        let Some(rest) = rest.strip_prefix(',') else {
            return Err(ParseError::INVALID);
        };
        weekday = Some(w);
        r = rest;
    }

    r = r.trim_start();
    let (rest, day) = number(r, 1, 2)?;
    r = rest;
    if !(1..=31).contains(&day) {
        return Err(ParseError::OUT_OF_RANGE);
    }
    r = space(r)?;
    let (rest, month) = month3(r)?;
    r = space(rest)?;

    let (rest, mut year) = number(r, 2, usize::MAX)?;
    match (r.len() - rest.len(), year) {
        (2, 0..=49) => year += 2000,
        (2, 50..=99) | (3, _) => year += 1900,
        _ => {}
    }
    r = rest;
    let year = i32::try_from(year).map_err(|_| ParseError::OUT_OF_RANGE)?;

    r = space(r)?;
    let (rest, hour) = number(r, 2, 2)?;
    if hour > 23 {
        return Err(ParseError::OUT_OF_RANGE);
    }
    r = literal(rest.trim_start(), b':')?.trim_start();
    let (rest, minute) = number(r, 2, 2)?;
    r = rest;
    if minute > 59 {
        return Err(ParseError::OUT_OF_RANGE);
    }
    let mut second = 0;
    if let Ok(after) = literal(r.trim_start(), b':') {
        let (rest, v) = number(after, 2, 2)?;
        r = rest;
        if v > 60 {
            return Err(ParseError::OUT_OF_RANGE);
        }
        second = v;
    }

    r = space(r)?;
    let (rest, offset_secs) = zone(r)?;
    r = rest;
    let offset_secs = i32::try_from(offset_secs).map_err(|_| ParseError::OUT_OF_RANGE)?;
    while let Ok(rest) = comment(r) {
        r = rest;
    }
    if !r.is_empty() {
        return Err(ParseError::TOO_LONG);
    }

    let date = Date::from_ymd(year, month as u32, day as u32).ok_or(ParseError::OUT_OF_RANGE)?;
    if weekday.is_some_and(|w| w != date.weekday()) {
        return Err(ParseError::IMPOSSIBLE);
    }
    let offset = Offset::east(offset_secs).ok_or(ParseError::OUT_OF_RANGE)?;
    // A leap second (`:60`) is read as the first instant of the next second.
    let (second, carry) = if second == 60 { (59, 1) } else { (second, 0) };
    let local = date.days_since_epoch() * 86_400 + hour * 3600 + minute * 60 + second;
    let ts =
        Timestamp::from_secs(local - offset_secs as i64 + carry).ok_or(ParseError::OUT_OF_RANGE)?;
    Zoned::checked_new(ts, offset).ok_or(ParseError::OUT_OF_RANGE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_known_values() {
        let z: Zoned = "2023-11-14T22:13:20+00:00".parse().unwrap();
        assert_eq!(z.to_rfc2822(), "Tue, 14 Nov 2023 22:13:20 +0000");
        let z: Zoned = "2023-03-09T01:02:03+05:30".parse().unwrap();
        assert_eq!(z.to_rfc2822(), "Thu, 9 Mar 2023 01:02:03 +0530");
        let z: Zoned = "1969-07-20T15:17:40-05:00".parse().unwrap();
        assert_eq!(z.to_rfc2822(), "Sun, 20 Jul 1969 15:17:40 -0500");
    }

    #[test]
    #[should_panic(expected = "`to_rfc2822` does not support years outside 0..=9999")]
    fn format_out_of_range_year_panics() {
        let z: Zoned = "+12345-01-01T00:00:00+00:00".parse().unwrap();
        let _ = z.to_rfc2822();
    }

    #[test]
    fn parse_variants() {
        let want = "2023-11-14T22:13:20+00:00";
        for s in [
            "Tue, 14 Nov 2023 22:13:20 +0000",
            "14 Nov 2023 22:13:20 +0000",
            "TUE, 14 NOV 2023 22:13:20 GMT",
            "tue,14 nov 2023 22:13:20 ut",
            "Tue, 14 Nov 23 22:13:20 Z",
            "  Tue,  14 Nov 2023 22:13:20 -0000",
            "Tue, 14 Nov 2023 22:13:20 +0000 (UTC)",
        ] {
            let z = Zoned::parse_rfc2822(s).unwrap();
            assert_eq!(z.to_rfc3339(), want, "{s:?}");
        }
        // Seconds are optional.
        assert_eq!(
            Zoned::parse_rfc2822("Tue, 14 Nov 2023 22:13 +0000")
                .unwrap()
                .to_rfc3339(),
            "2023-11-14T22:13:00+00:00"
        );
        let est = Zoned::parse_rfc2822("Tue, 14 Nov 2023 22:13:20 EST").unwrap();
        assert_eq!(est.to_rfc3339(), "2023-11-14T22:13:20-05:00");
        assert_eq!(
            Zoned::parse_rfc2822("14 Nov 999 22:13:20 +0000")
                .unwrap()
                .to_rfc3339(),
            "2899-11-14T22:13:20+00:00"
        );
        assert_eq!(
            Zoned::parse_rfc2822("14 Nov 099 22:13:20 +0000")
                .unwrap()
                .to_rfc3339(),
            "1999-11-14T22:13:20+00:00"
        );
        assert_eq!(
            Zoned::parse_rfc2822("14 Nov 49 22:13:20 +0000")
                .unwrap()
                .to_rfc3339(),
            "2049-11-14T22:13:20+00:00"
        );
    }

    #[test]
    fn leap_second_carries() {
        let z = Zoned::parse_rfc2822("Tue, 14 Nov 2023 22:13:60 +0000").unwrap();
        assert_eq!(z.to_rfc3339(), "2023-11-14T22:14:00+00:00");
    }

    #[test]
    fn rejects_like_chrono() {
        for (s, err) in [
            ("Wed, 14 Nov 2023 22:13:20 +0000", ParseError::IMPOSSIBLE),
            ("Tue, 32 Nov 2023 22:13:20 +0000", ParseError::OUT_OF_RANGE),
            ("Tue, 14 Foo 2023 22:13:20 +0000", ParseError::INVALID),
            ("Tue, 14 Nov 2023 22:13:20", ParseError::TOO_SHORT),
            ("Tue, 14 Nov 2023 22:13:20 +0000x", ParseError::TOO_LONG),
            ("Tue, 14 Nov 2023 22:13:20 +0000 ", ParseError::TOO_LONG),
            ("Tue, 14 Nov 2023 22:13:20 +00:00", ParseError::INVALID),
            ("Tue, 14 Nov 2023 24:13:20 +0000", ParseError::OUT_OF_RANGE),
            ("Tue, 14 Nov 2023 22:60:20 +0000", ParseError::OUT_OF_RANGE),
            ("Tue, 14 Nov 2023 22:13:20 +2400", ParseError::OUT_OF_RANGE),
            ("Tue, 14 Nov 2023 22:13:20 J", ParseError::INVALID),
        ] {
            assert_eq!(Zoned::parse_rfc2822(s).unwrap_err(), err, "{s:?}");
        }
    }
}
