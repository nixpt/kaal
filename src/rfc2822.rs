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
    let secs = secs.abs();
    write!(w, "{sign}{:02}{:02}", secs / 3600, secs / 60 % 60)
}

/// At least one whitespace character, then skip the rest.
fn space(s: &str) -> Result<&str, ParseError> {
    match s.chars().next() {
        None => Err(ParseError::TOO_SHORT),
        Some(c) if c.is_whitespace() => Ok(s.trim_start()),
        Some(_) => Err(ParseError::INVALID),
    }
}

fn colon(s: &str) -> Result<&str, ParseError> {
    match s.as_bytes().first() {
        None => Err(ParseError::TOO_SHORT),
        Some(b':') => Ok(&s[1..]),
        Some(_) => Err(ParseError::INVALID),
    }
}

/// Exactly two digits.
fn two_digits(s: &str) -> Result<(&str, i64), ParseError> {
    number(s, 2, 2)
}

/// An optional three-letter weekday name, matched case-insensitively.
fn weekday3(s: &str) -> Option<(&str, Weekday)> {
    if s.len() < 3 || !s.is_char_boundary(3) {
        return None;
    }
    let w = match s[..3].to_ascii_uppercase().as_str() {
        "MON" => Weekday::Mon,
        "TUE" => Weekday::Tue,
        "WED" => Weekday::Wed,
        "THU" => Weekday::Thu,
        "FRI" => Weekday::Fri,
        "SAT" => Weekday::Sat,
        "SUN" => Weekday::Sun,
        _ => return None,
    };
    Some((&s[3..], w))
}

/// A three-letter month name, matched case-insensitively.
fn month3(s: &str) -> Result<(&str, u32), ParseError> {
    if s.len() < 3 || !s.is_char_boundary(3) {
        return Err(if s.len() < 3 {
            ParseError::TOO_SHORT
        } else {
            ParseError::INVALID
        });
    }
    let m = match s[..3].to_ascii_uppercase().as_str() {
        "JAN" => 1,
        "FEB" => 2,
        "MAR" => 3,
        "APR" => 4,
        "MAY" => 5,
        "JUN" => 6,
        "JUL" => 7,
        "AUG" => 8,
        "SEP" => 9,
        "OCT" => 10,
        "NOV" => 11,
        "DEC" => 12,
        _ => return Err(ParseError::INVALID),
    };
    Ok((&s[3..], m))
}

/// The year, with chrono's reading of short forms: two digits below 50 mean
/// 20xx and the rest 19xx, three digits always add 1900, four or more are used
/// as written.
fn year(s: &str) -> Result<(&str, i32), ParseError> {
    let (rest, n) = number(s, 2, usize::MAX)?;
    let digits = s.len() - rest.len();
    let year = match digits {
        2 if n < 50 => 2000 + n,
        2 => 1900 + n,
        3 => 1900 + n,
        _ => n,
    };
    Ok((
        rest,
        i32::try_from(year).map_err(|_| ParseError::OUT_OF_RANGE)?,
    ))
}

/// A zone: `+HHMM`/`-HHMM`, an obsolete name, or a military letter.
fn zone(s: &str) -> Result<(&str, i32), ParseError> {
    let b = s.as_bytes();
    match b.first() {
        None => Err(ParseError::TOO_SHORT),
        Some(b'+' | b'-') => {
            let negative = b[0] == b'-';
            let (rest, v) = number(&s[1..], 4, 4)?;
            let (h, m) = (v / 100, v % 100);
            if h > 23 || m > 59 {
                return Err(ParseError::OUT_OF_RANGE);
            }
            let secs = (h * 3600 + m * 60) as i32;
            Ok((rest, if negative { -secs } else { secs }))
        }
        Some(c) if c.is_ascii_alphabetic() => {
            if s.len() >= 2 && b[0].eq_ignore_ascii_case(&b'u') && b[1].eq_ignore_ascii_case(&b't')
            {
                let rest = &s[2..];
                // `UT` alone, or the start of `UTC`.
                if !rest.is_empty() && rest.as_bytes()[0].eq_ignore_ascii_case(&b'c') {
                    return Ok((&rest[1..], 0));
                }
                return Ok((rest, 0));
            }
            if s.len() >= 3 && b[1].is_ascii_alphabetic() && b[2].is_ascii_alphabetic() {
                let secs = match s[..3].to_ascii_uppercase().as_str() {
                    "GMT" => Some(0),
                    "EST" => Some(-5 * 3600),
                    "EDT" => Some(-4 * 3600),
                    "CST" => Some(-6 * 3600),
                    "CDT" => Some(-5 * 3600),
                    "MST" => Some(-7 * 3600),
                    "MDT" => Some(-6 * 3600),
                    "PST" => Some(-8 * 3600),
                    "PDT" => Some(-7 * 3600),
                    _ => None,
                };
                if let Some(secs) = secs {
                    return Ok((&s[3..], secs));
                }
            }
            // Obsolete military zones: any single letter but J.
            if b[0].eq_ignore_ascii_case(&b'j') {
                return Err(ParseError::INVALID);
            }
            Ok((&s[1..], 0))
        }
        Some(_) => Err(ParseError::INVALID),
    }
}

/// Skips parenthesised comments; anything else left over is trailing input.
fn comments(mut s: &str) -> Result<&str, ParseError> {
    while !s.is_empty() {
        let rest = s.trim_start();
        match rest.strip_prefix('(') {
            Some(inner) => match inner.find(')') {
                Some(end) => s = &inner[end + 1..],
                None => return Err(ParseError::TOO_LONG),
            },
            None => return Err(ParseError::TOO_LONG),
        }
    }
    Ok(s)
}

/// Parses RFC 2822 with chrono's grammar: optional weekday, obsolete zone names
/// and comments, 2- to 6-digit years, optional seconds.
pub(crate) fn parse(s: &str) -> Result<Zoned, ParseError> {
    let mut r = s.trim_start();
    let mut weekday = None;
    if let Some((rest, w)) = weekday3(r) {
        weekday = Some(w);
        r = rest;
        if let Some(rest) = r.strip_prefix(',') {
            r = rest;
        }
        r = r.trim_start();
    }

    let (rest, day) = number(r, 1, 2)?;
    let day = u32::try_from(day).map_err(|_| ParseError::OUT_OF_RANGE)?;
    r = space(rest)?;
    let (rest, month) = month3(r)?;
    r = space(rest)?;
    let (rest, year) = year(r)?;
    r = space(rest)?;

    let (rest, hour) = two_digits(r)?;
    let rest = colon(rest)?;
    let (rest, minute) = two_digits(rest)?;
    let (rest, second) = match rest.strip_prefix(':') {
        Some(rest) => two_digits(rest)?,
        None => (rest, 0),
    };
    r = space(rest)?;
    let (rest, offset_secs) = zone(r)?;
    let rest = comments(rest)?;
    if !rest.is_empty() {
        return Err(ParseError::TOO_LONG);
    }
    if hour > 23 || minute > 59 || second > 60 {
        return Err(ParseError::OUT_OF_RANGE);
    }

    let date = Date::from_ymd(year, month, day).ok_or(ParseError::OUT_OF_RANGE)?;
    if weekday.is_some_and(|w| w != date.weekday()) {
        return Err(ParseError::IMPOSSIBLE);
    }
    let offset = Offset::east(offset_secs).ok_or(ParseError::OUT_OF_RANGE)?;
    // A leap second (`:60`) is read as the first instant of the next second.
    let (second, carry) = if second == 60 { (59, 1) } else { (second, 0) };
    let local = date.days_since_epoch() * 86_400 + hour * 3600 + minute * 60 + second;
    let ts =
        Timestamp::from_secs(local - offset_secs as i64 + carry).ok_or(ParseError::OUT_OF_RANGE)?;
    Ok(Zoned::new(ts, offset))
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
