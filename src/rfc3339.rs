//! RFC 3339 output and input, byte-for-byte what chrono 0.4 produces and accepts.

use crate::date::Date;
use crate::error::ParseError;
use crate::zoned::Zoned;
use crate::{Offset, Timestamp};
use core::fmt;

/// How many fractional-second digits to print.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SecondsFormat {
    /// No fraction: `10:00:00`.
    Secs,
    /// Always 3 digits.
    Millis,
    /// Always 6 digits.
    Micros,
    /// Always 9 digits.
    Nanos,
    /// 0, 3, 6 or 9 digits: the fewest that print the value exactly.
    AutoSi,
}

/// `0000`-style for 0..=9999, an explicit sign and at least four digits otherwise.
pub(crate) fn write_year(w: &mut dyn fmt::Write, year: i64) -> fmt::Result {
    if (0..=9999).contains(&year) {
        write!(w, "{year:04}")
    } else {
        write!(w, "{year:+05}")
    }
}

/// Writes `.nnn`, `.nnnnnn` or `.nnnnnnnnn`, or nothing for zero.
pub(crate) fn write_auto_fraction(w: &mut dyn fmt::Write, nanos: u32) -> fmt::Result {
    if nanos == 0 {
        Ok(())
    } else if nanos % 1_000_000 == 0 {
        write!(w, ".{:03}", nanos / 1_000_000)
    } else if nanos % 1000 == 0 {
        write!(w, ".{:06}", nanos / 1000)
    } else {
        write!(w, ".{nanos:09}")
    }
}

pub(crate) fn write(
    w: &mut dyn fmt::Write,
    z: &Zoned,
    secform: SecondsFormat,
    use_z: bool,
) -> fmt::Result {
    write_parts(w, z.date(), z.time(), z.offset(), secform, use_z)
}

pub(crate) fn write_parts(
    w: &mut dyn fmt::Write,
    date: Date,
    time: crate::date::Time,
    offset: Offset,
    secform: SecondsFormat,
    use_z: bool,
) -> fmt::Result {
    write_year(w, date.year() as i64)?;
    write!(
        w,
        "-{:02}-{:02}T{:02}:{:02}:{:02}",
        date.month(),
        date.day(),
        time.hour(),
        time.minute(),
        time.second()
    )?;
    let nano = time.nanosecond();
    match secform {
        SecondsFormat::Secs => {}
        SecondsFormat::Millis => write!(w, ".{:03}", nano / 1_000_000)?,
        SecondsFormat::Micros => write!(w, ".{:06}", nano / 1000)?,
        SecondsFormat::Nanos => write!(w, ".{nano:09}")?,
        SecondsFormat::AutoSi => write_auto_fraction(w, nano)?,
    }
    offset.write_hhmm(w, true, use_z)
}

fn digit(b: &[u8], i: usize) -> Result<i64, ParseError> {
    if b[i].is_ascii_digit() {
        Ok((b[i] - b'0') as i64)
    } else {
        Err(ParseError::INVALID)
    }
}

/// 1 to 9 digits of fraction, scaled to nanoseconds; digits past the ninth are skipped.
pub(crate) fn scan_nanosecond(s: &str) -> Result<(&str, u32), ParseError> {
    let bytes = s.as_bytes();
    if bytes.is_empty() {
        return Err(ParseError::TOO_SHORT);
    }
    let mut n: u32 = 0;
    let mut consumed = 0usize;
    for &c in bytes.iter().take(9) {
        if !c.is_ascii_digit() {
            if consumed < 1 {
                return Err(ParseError::INVALID);
            }
            break;
        }
        n = n * 10 + (c - b'0') as u32;
        consumed += 1;
    }
    let mut v = n;
    for _ in consumed..9 {
        v *= 10;
    }
    let rest = s[consumed..].trim_start_matches(|c: char| c.is_ascii_digit());
    Ok((rest, v))
}

/// `Z`, `z`, or a signed `HH:MM` (also with U+2212 as the minus). Seconds east.
pub(crate) fn scan_offset(
    mut s: &str,
    relaxed_colon: bool,
    allow_zulu: bool,
) -> Result<(&str, i32), ParseError> {
    if allow_zulu {
        if let Some(&(b'Z' | b'z')) = s.as_bytes().first() {
            return Ok((&s[1..], 0));
        }
    }
    let negative = match s.chars().next() {
        Some('+') => {
            s = &s[1..];
            false
        }
        Some('-') => {
            s = &s[1..];
            true
        }
        Some('\u{2212}') => {
            s = &s['\u{2212}'.len_utf8()..];
            true
        }
        Some(_) => return Err(ParseError::INVALID),
        None => return Err(ParseError::TOO_SHORT),
    };
    let two = |s: &str| -> Result<(u8, u8), ParseError> {
        let b = s.as_bytes();
        if b.len() < 2 {
            Err(ParseError::TOO_SHORT)
        } else {
            Ok((b[0], b[1]))
        }
    };
    let hours = match two(s)? {
        (h1 @ b'0'..=b'9', h2 @ b'0'..=b'9') => ((h1 - b'0') * 10 + (h2 - b'0')) as i32,
        _ => return Err(ParseError::INVALID),
    };
    s = &s[2..];
    s = if relaxed_colon {
        s.trim_start_matches(|c: char| c == ':' || c.is_whitespace())
    } else {
        match s.as_bytes().first() {
            Some(b':') => &s[1..],
            Some(_) => return Err(ParseError::INVALID),
            None => return Err(ParseError::TOO_SHORT),
        }
    };
    let minutes = match two(s) {
        Ok((m1 @ b'0'..=b'5', m2 @ b'0'..=b'9')) => ((m1 - b'0') * 10 + (m2 - b'0')) as i32,
        Ok((b'6'..=b'9', b'0'..=b'9')) => return Err(ParseError::OUT_OF_RANGE),
        Ok(_) => return Err(ParseError::INVALID),
        Err(_) => return Err(ParseError::TOO_SHORT),
    };
    s = &s[2..];
    let secs = hours * 3600 + minutes * 60;
    Ok((s, if negative { -secs } else { secs }))
}

pub(crate) fn parse(s: &str) -> Result<Zoned, ParseError> {
    let b = s.as_bytes();
    if b.len() < 19 {
        return Err(ParseError::TOO_SHORT);
    }
    let year = digit(b, 0)? * 1000 + digit(b, 1)? * 100 + digit(b, 2)? * 10 + digit(b, 3)?;
    if b[4] != b'-' {
        return Err(ParseError::INVALID);
    }
    let month = digit(b, 5)? * 10 + digit(b, 6)?;
    if b[7] != b'-' {
        return Err(ParseError::INVALID);
    }
    let day = digit(b, 8)? * 10 + digit(b, 9)?;
    let date =
        Date::from_ymd(year as i32, month as u32, day as u32).ok_or(ParseError::OUT_OF_RANGE)?;
    if !matches!(b[10], b't' | b'T' | b' ') {
        return Err(ParseError::INVALID);
    }
    let hour = digit(b, 11)? * 10 + digit(b, 12)?;
    if b[13] != b':' {
        return Err(ParseError::INVALID);
    }
    let min = digit(b, 14)? * 10 + digit(b, 15)?;
    if b[16] != b':' {
        return Err(ParseError::INVALID);
    }
    let sec = digit(b, 17)? * 10 + digit(b, 18)?;
    // A leap second (":60") is accepted and read as the first instant of the next second.
    let (sec, extra) = if sec == 60 {
        (59, 1_000_000_000i64)
    } else {
        (sec, 0)
    };
    let (rest, nano) = if b.get(19) == Some(&b'.') {
        let (rest, v) = scan_nanosecond(&s[20..])?;
        (rest, extra + v as i64)
    } else {
        (&s[19..], extra)
    };
    if hour >= 24 || min >= 60 || sec >= 60 {
        return Err(ParseError::OUT_OF_RANGE);
    }
    let (rest, off) = scan_offset(rest, false, true)?;
    if !rest.is_empty() {
        return Err(ParseError::TOO_LONG);
    }
    let offset = Offset::east(off).ok_or(ParseError::OUT_OF_RANGE)?;
    let local_secs = date.days_since_epoch() * 86_400 + hour * 3600 + min * 60 + sec;
    let total = (local_secs as i128 - off as i128) * 1_000_000_000 + nano as i128;
    let ts = Timestamp::from_total_nanos(total).ok_or(ParseError::OUT_OF_RANGE)?;
    Zoned::checked_new(ts, offset).ok_or(ParseError::OUT_OF_RANGE)
}

/// `min..=max` ASCII digits (a longer run stops at `max`); overflow of `i64` is out of range.
pub(crate) fn number(s: &str, min: usize, max: usize) -> Result<(&str, i64), ParseError> {
    let b = s.as_bytes();
    if b.len() < min {
        return Err(ParseError::TOO_SHORT);
    }
    let mut n: i64 = 0;
    for (i, &c) in b.iter().take(max).enumerate() {
        if !c.is_ascii_digit() {
            if i < min {
                return Err(ParseError::INVALID);
            }
            return Ok((&s[i..], n));
        }
        n = n
            .checked_mul(10)
            .and_then(|n| n.checked_add((c - b'0') as i64))
            .ok_or(ParseError::OUT_OF_RANGE)?;
    }
    Ok((&s[b.len().min(max)..], n))
}

fn literal(s: &str, c: u8) -> Result<&str, ParseError> {
    match s.as_bytes().first() {
        None => Err(ParseError::TOO_SHORT),
        Some(&b) if b == c => Ok(&s[1..]),
        Some(_) => Err(ParseError::INVALID),
    }
}

/// A numeric field: leading whitespace skipped, 1 to `max` digits, range-checked at once.
fn field(s: &str, max: usize, lo: i64, hi: i64) -> Result<(&str, i64), ParseError> {
    let (rest, v) = number(s.trim_start(), 1, max)?;
    if !(lo..=hi).contains(&v) {
        return Err(ParseError::OUT_OF_RANGE);
    }
    Ok((rest, v))
}

/// The grammar of chrono's `FromStr for DateTime`, used by [`Zoned`]'s `FromStr`
/// and by serde: RFC 3339 with unpadded fields, whitespace between components,
/// a sign-prefixed year outside 0..=9999, `UTC` or an offset without a colon.
pub(crate) fn parse_relaxed(input: &str) -> Result<Zoned, ParseError> {
    let mut s = input.trim_start();
    let year = if let Some(rest) = s.strip_prefix('-') {
        let (r, v) = number(rest, 1, usize::MAX)?;
        s = r;
        0i64.checked_sub(v).ok_or(ParseError::OUT_OF_RANGE)?
    } else if let Some(rest) = s.strip_prefix('+') {
        let (r, v) = number(rest, 1, usize::MAX)?;
        s = r;
        v
    } else {
        let (r, v) = number(s, 1, 4)?;
        s = r;
        v
    };
    let year = i32::try_from(year).map_err(|_| ParseError::OUT_OF_RANGE)?;
    s = literal(s.trim_start(), b'-')?;
    let (r, month) = field(s, 2, 1, 12)?;
    s = literal(r.trim_start(), b'-')?;
    let (r, day) = field(s, 2, 1, 31)?;
    s = match r.as_bytes().first() {
        Some(b't' | b'T' | b' ') => &r[1..],
        Some(_) => return Err(ParseError::INVALID),
        None => return Err(ParseError::TOO_SHORT),
    };
    let (r, hour) = field(s, 2, 0, 23)?;
    s = literal(r.trim_start(), b':')?;
    let (r, min) = field(s, 2, 0, 59)?;
    s = literal(r.trim_start(), b':')?;
    let (r, sec) = field(s, 2, 0, 60)?;
    let mut nano = 0u32;
    s = r;
    if let Some(frac) = s.strip_prefix('.') {
        let (r, v) = scan_nanosecond(frac)?;
        s = r;
        nano = v;
    }
    s = s.trim_start();
    let off = if s.len() >= 3 && s.as_bytes()[..3].eq_ignore_ascii_case(b"UTC") {
        s = &s[3..];
        0
    } else {
        let (r, v) = scan_offset(s, true, true)?;
        s = r;
        v
    };
    if !s.trim_start().is_empty() {
        return Err(ParseError::TOO_LONG);
    }
    let date = Date::from_ymd(year, month as u32, day as u32).ok_or(ParseError::OUT_OF_RANGE)?;
    let offset = Offset::east(off).ok_or(ParseError::OUT_OF_RANGE)?;
    let (sec, extra) = if sec == 60 {
        (59, 1_000_000_000i64)
    } else {
        (sec, 0)
    };
    let local_secs = date.days_since_epoch() * 86_400 + hour * 3600 + min * 60 + sec;
    let total = (local_secs as i128 - off as i128) * 1_000_000_000 + (nano as i64 + extra) as i128;
    let ts = Timestamp::from_total_nanos(total).ok_or(ParseError::OUT_OF_RANGE)?;
    Zoned::checked_new(ts, offset).ok_or(ParseError::OUT_OF_RANGE)
}
