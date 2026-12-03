//! `strptime`-style parsing with chrono's rules for the supported specifiers.
//!
//! The format is split into items the way chrono's `StrftimeItems` does, the
//! input is consumed item by item, and the collected fields are resolved into
//! a date and a time with the same consistency checks and error kinds.
//!
//! Supported: `%Y %y %G %g %V %u %w %m %d %e %H %k %I %l %M %S %f %.f %.3f %.6f
//! %.9f %3f %6f %9f %b %h %B %a %A %j %p %P %s %z %:z %::z %:::z %Z %n %t %%`
//! and the composites `%D %F %R %T %X %c %x %r %v`, with chrono's padding flags
//! (accepted and ignored when parsing). The other specifiers chrono knows (`%C
//! %U %W %q %+ %#z`) fail with [`ParseError::is_unsupported_specifier`].

use crate::date::Weekday;
use crate::error::ParseError;
use crate::heap::*;
use crate::rfc3339::{number, scan_nanosecond, scan_offset};
use crate::{Date, Time};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Num {
    Year,
    YearMod100,
    IsoYear,
    IsoYearMod100,
    IsoWeek,
    WeekdayFromMonday,
    WeekdayFromSunday,
    Month,
    Day,
    Ordinal,
    Hour,
    Hour12,
    Minute,
    Second,
    Nanosecond,
    Timestamp,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Fixed {
    ShortMonth,
    LongMonth,
    ShortWeekday,
    LongWeekday,
    AmPm,
    Frac,
    FracDigits(usize),
    FracDigitsNoDot(usize),
    ZoneName,
    Offset,
}

#[derive(Clone, Copy)]
enum Item<'a> {
    Literal(&'a str),
    Space,
    Num(Num),
    Fixed(Fixed),
    Unsupported,
    Error,
}

/// The items of one specifier; more than one for the composite specifiers.
fn spec_items(spec: char) -> Option<(Vec<Item<'static>>, bool)> {
    use Fixed as F;
    use Item::{Fixed as Fx, Literal as L, Num as N, Space as S};
    use Num::*;
    let one = |i: Item<'static>| Some((vec![i], matches!(i, Item::Num(_) | Item::Unsupported)));
    let multi = |v: Vec<Item<'static>>| Some((v, false));
    match spec {
        'A' => one(Fx(F::LongWeekday)),
        'B' => one(Fx(F::LongMonth)),
        'D' | 'x' => multi(vec![N(Month), L("/"), N(Day), L("/"), N(YearMod100)]),
        'F' => multi(vec![N(Year), L("-"), N(Month), L("-"), N(Day)]),
        'H' | 'k' => one(N(Hour)),
        'I' | 'l' => one(N(Hour12)),
        'M' => one(N(Minute)),
        'P' | 'p' => one(Fx(F::AmPm)),
        'R' => multi(vec![N(Hour), L(":"), N(Minute)]),
        'S' => one(N(Second)),
        'T' | 'X' => multi(vec![N(Hour), L(":"), N(Minute), L(":"), N(Second)]),
        'Y' => one(N(Year)),
        'G' => one(N(IsoYear)),
        'g' => one(N(IsoYearMod100)),
        'V' => one(N(IsoWeek)),
        'u' => one(N(WeekdayFromMonday)),
        'w' => one(N(WeekdayFromSunday)),
        'Z' => one(Fx(F::ZoneName)),
        'a' => one(Fx(F::ShortWeekday)),
        'b' | 'h' => one(Fx(F::ShortMonth)),
        'c' => multi(vec![
            Fx(F::ShortWeekday),
            S,
            Fx(F::ShortMonth),
            S,
            N(Day),
            S,
            N(Hour),
            L(":"),
            N(Minute),
            L(":"),
            N(Second),
            S,
            N(Year),
        ]),
        'd' | 'e' => one(N(Day)),
        'f' => one(N(Nanosecond)),
        'j' => one(N(Ordinal)),
        'm' => one(N(Month)),
        'n' | 't' => multi(vec![S]),
        'r' => multi(vec![
            N(Hour12),
            L(":"),
            N(Minute),
            L(":"),
            N(Second),
            S,
            Fx(F::AmPm),
        ]),
        'v' => multi(vec![N(Day), L("-"), Fx(F::ShortMonth), L("-"), N(Year)]),
        'y' => one(N(YearMod100)),
        'z' => one(Fx(F::Offset)),
        '%' => multi(vec![L("%")]),
        // numeric in chrono but not supported here
        'C' | 'U' | 'W' | 'q' => one(Item::Unsupported),
        's' => one(N(Timestamp)),
        // not numeric in chrono
        '+' => multi(vec![Item::Unsupported]),
        _ => None,
    }
}

/// Splits `fmt` into items like chrono's `StrftimeItems`; stops after the first
/// bad or unsupported item, which is the point where chrono's parser stops too.
fn tokenize(fmt: &str) -> Vec<Item<'_>> {
    let mut out = Vec::new();
    let mut rest = fmt;
    while let Some(c) = rest.chars().next() {
        if c.is_whitespace() {
            let n = rest
                .find(|c: char| !c.is_whitespace())
                .unwrap_or(rest.len());
            out.push(Item::Space);
            rest = &rest[n..];
            continue;
        }
        if c != '%' {
            let n = rest
                .find(|c: char| c.is_whitespace() || c == '%')
                .unwrap_or(rest.len());
            out.push(Item::Literal(&rest[..n]));
            rest = &rest[n..];
            continue;
        }
        rest = &rest[1..];
        macro_rules! next {
            () => {
                match rest.chars().next() {
                    Some(x) => {
                        rest = &rest[x.len_utf8()..];
                        x
                    }
                    None => {
                        out.push(Item::Error);
                        return out;
                    }
                }
            };
        }
        let mut spec = next!();
        let padded = matches!(spec, '-' | '0' | '_');
        let alternate = spec == '#';
        if padded || alternate {
            spec = next!();
        }
        if alternate {
            out.push(if spec == 'z' {
                Item::Unsupported
            } else {
                Item::Error
            });
            return out;
        }
        let items: (Vec<Item<'_>>, bool) = match spec {
            ':' => {
                let skip = if rest.starts_with("::z") {
                    3
                } else if rest.starts_with(":z") {
                    2
                } else if rest.starts_with('z') {
                    1
                } else {
                    out.push(Item::Error);
                    return out;
                };
                rest = &rest[skip..];
                (vec![Item::Fixed(Fixed::Offset)], false)
            }
            '.' => match next!() {
                d @ ('3' | '6' | '9') => {
                    if next!() != 'f' {
                        out.push(Item::Error);
                        return out;
                    }
                    (
                        vec![Item::Fixed(Fixed::FracDigits(d as usize - '0' as usize))],
                        false,
                    )
                }
                'f' => (vec![Item::Fixed(Fixed::Frac)], false),
                _ => {
                    out.push(Item::Error);
                    return out;
                }
            },
            d @ ('3' | '6' | '9') => {
                if next!() != 'f' {
                    out.push(Item::Error);
                    return out;
                }
                (
                    vec![Item::Fixed(Fixed::FracDigitsNoDot(
                        d as usize - '0' as usize,
                    ))],
                    false,
                )
            }
            other => match spec_items(other) {
                Some(v) => v,
                None => {
                    out.push(Item::Error);
                    return out;
                }
            },
        };
        let (items, pad_ok) = items;
        if padded && !(pad_ok && items.len() == 1) {
            out.push(Item::Error);
            return out;
        }
        for it in items {
            let stop = matches!(it, Item::Unsupported);
            out.push(it);
            if stop {
                return out;
            }
        }
    }
    out
}

/// `(hour, minute, second, nanos)`; `nanos` is 10⁹ or more for a leap second.
type Hms = (u32, u32, u32, u32);

#[derive(Default)]
struct Parsed {
    year: Option<i32>,
    year_mod_100: Option<i32>,
    iso_year: Option<i32>,
    iso_year_mod_100: Option<i32>,
    iso_week: Option<u32>,
    month: Option<u32>,
    day: Option<u32>,
    ordinal: Option<u32>,
    weekday: Option<Weekday>,
    hour_div_12: Option<u32>,
    hour_mod_12: Option<u32>,
    minute: Option<u32>,
    second: Option<u32>,
    nanosecond: Option<u32>,
    offset: Option<i32>,
    timestamp: Option<i64>,
}

fn consistent<T: PartialEq>(old: &mut Option<T>, new: T) -> Result<(), ParseError> {
    match old {
        Some(o) if *o != new => Err(ParseError::IMPOSSIBLE),
        _ => {
            *old = Some(new);
            Ok(())
        }
    }
}

fn range(v: i64, lo: i64, hi: i64) -> Result<i64, ParseError> {
    if (lo..=hi).contains(&v) {
        Ok(v)
    } else {
        Err(ParseError::OUT_OF_RANGE)
    }
}

impl Parsed {
    fn set_num(&mut self, n: Num, v: i64) -> Result<(), ParseError> {
        match n {
            Num::Year => consistent(
                &mut self.year,
                i32::try_from(v).map_err(|_| ParseError::OUT_OF_RANGE)?,
            ),
            Num::YearMod100 => consistent(&mut self.year_mod_100, range(v, 0, 99)? as i32),
            Num::IsoYear => consistent(
                &mut self.iso_year,
                i32::try_from(v).map_err(|_| ParseError::OUT_OF_RANGE)?,
            ),
            Num::IsoYearMod100 => consistent(&mut self.iso_year_mod_100, range(v, 0, 99)? as i32),
            Num::IsoWeek => consistent(&mut self.iso_week, range(v, 1, 53)? as u32),
            Num::WeekdayFromMonday => consistent(
                &mut self.weekday,
                Weekday::from_monday0(range(v, 1, 7)? - 1),
            ),
            Num::WeekdayFromSunday => consistent(
                &mut self.weekday,
                Weekday::from_monday0((range(v, 0, 6)? + 6) % 7),
            ),
            Num::Month => consistent(&mut self.month, range(v, 1, 12)? as u32),
            Num::Day => consistent(&mut self.day, range(v, 1, 31)? as u32),
            Num::Ordinal => consistent(&mut self.ordinal, range(v, 1, 366)? as u32),
            Num::Hour => {
                let h = range(v, 0, 23)? as u32;
                consistent(&mut self.hour_div_12, h / 12)?;
                consistent(&mut self.hour_mod_12, h % 12)
            }
            Num::Hour12 => {
                let h = range(v, 1, 12)? as u32;
                consistent(&mut self.hour_mod_12, h % 12)
            }
            Num::Minute => consistent(&mut self.minute, range(v, 0, 59)? as u32),
            Num::Second => consistent(&mut self.second, range(v, 0, 60)? as u32),
            Num::Nanosecond => consistent(&mut self.nanosecond, range(v, 0, 999_999_999)? as u32),
            Num::Timestamp => consistent(&mut self.timestamp, v),
        }
    }

    fn date(&self) -> Result<Date, ParseError> {
        if self.iso_year.is_some() || self.iso_year_mod_100.is_some() || self.iso_week.is_some() {
            return self.iso_date();
        }
        let year = match (self.year, self.year_mod_100) {
            (y, None) => y,
            (Some(y), Some(r)) => {
                if y < 0 || y % 100 != r {
                    return Err(ParseError::IMPOSSIBLE);
                }
                Some(y)
            }
            (None, Some(r)) => Some(r + if r < 70 { 2000 } else { 1900 }),
        };
        let Some(year) = year else {
            return Err(ParseError::NOT_ENOUGH);
        };
        let date = if let (Some(m), Some(d)) = (self.month, self.day) {
            let date = Date::from_ymd(year, m, d).ok_or(ParseError::OUT_OF_RANGE)?;
            if self.weekday.unwrap_or(date.weekday()) != date.weekday()
                || self.ordinal.unwrap_or(date.ordinal()) != date.ordinal()
            {
                return Err(ParseError::IMPOSSIBLE);
            }
            date
        } else if let Some(o) = self.ordinal {
            let jan1 = Date::from_ymd(year, 1, 1).ok_or(ParseError::OUT_OF_RANGE)?;
            let in_year = if jan1.is_leap_year() { 366 } else { 365 };
            if o > in_year {
                return Err(ParseError::OUT_OF_RANGE);
            }
            let date = jan1
                .checked_add_days(o as i64 - 1)
                .ok_or(ParseError::OUT_OF_RANGE)?;
            if self.month.unwrap_or(date.month()) != date.month()
                || self.day.unwrap_or(date.day()) != date.day()
                || self.weekday.unwrap_or(date.weekday()) != date.weekday()
            {
                return Err(ParseError::IMPOSSIBLE);
            }
            date
        } else {
            return Err(ParseError::NOT_ENOUGH);
        };
        Ok(date)
    }

    fn iso_date(&self) -> Result<Date, ParseError> {
        let iso_year = match (self.iso_year, self.iso_year_mod_100) {
            (year, None) => year,
            (Some(year), Some(mod_100)) => {
                if year < 0 || year % 100 != mod_100 {
                    return Err(ParseError::IMPOSSIBLE);
                }
                Some(year)
            }
            (None, Some(mod_100)) => Some(mod_100 + if mod_100 < 70 { 2000 } else { 1900 }),
        }
        .ok_or(ParseError::NOT_ENOUGH)?;
        let week = self.iso_week.ok_or(ParseError::NOT_ENOUGH)?;
        let weekday = self.weekday.ok_or(ParseError::NOT_ENOUGH)?;
        let date =
            Date::from_iso_week_date(iso_year, week, weekday).ok_or(ParseError::OUT_OF_RANGE)?;

        // Calendar fields may appear alongside the ISO fields; if they do, they
        // must describe the same date.
        if self.year.is_some_and(|year| year != date.year())
            || self
                .year_mod_100
                .is_some_and(|mod_100| date.year() < 0 || date.year() % 100 != mod_100)
            || self.month.is_some_and(|month| month != date.month())
            || self.day.is_some_and(|day| day != date.day())
            || self
                .ordinal
                .is_some_and(|ordinal| ordinal != date.ordinal())
        {
            return Err(ParseError::IMPOSSIBLE);
        }
        Ok(date)
    }

    /// Fills the missing fields from a timestamp (offset 0) and resolves them again, as chrono does.
    fn resolve_with_timestamp(
        &self,
        ts: i64,
        date: Result<Date, ParseError>,
        time: Result<Hms, ParseError>,
    ) -> Result<(Date, Hms), ParseError> {
        for e in [date.err(), time.err()].into_iter().flatten() {
            if e == ParseError::OUT_OF_RANGE || e == ParseError::IMPOSSIBLE {
                return Err(e);
            }
        }
        let mut days = ts.div_euclid(86_400);
        let mut sod = ts.rem_euclid(86_400);
        let mut p = Parsed {
            year: self.year,
            year_mod_100: self.year_mod_100,
            iso_year: self.iso_year,
            iso_year_mod_100: self.iso_year_mod_100,
            iso_week: self.iso_week,
            month: self.month,
            day: self.day,
            ordinal: self.ordinal,
            weekday: self.weekday,
            hour_div_12: self.hour_div_12,
            hour_mod_12: self.hour_mod_12,
            minute: self.minute,
            second: self.second,
            nanosecond: self.nanosecond,
            offset: self.offset,
            timestamp: self.timestamp,
        };
        Date::from_days_since_epoch(days).ok_or(ParseError::OUT_OF_RANGE)?;
        if p.second == Some(60) {
            match sod % 60 {
                59 => {}
                0 => {
                    // The timestamp is one second past the leap second.
                    sod -= 1;
                    if sod < 0 {
                        sod += 86_400;
                        days -= 1;
                    }
                }
                _ => return Err(ParseError::IMPOSSIBLE),
            }
        } else {
            consistent(&mut p.second, (sod % 60) as u32)?;
        }
        let date = Date::from_days_since_epoch(days).ok_or(ParseError::OUT_OF_RANGE)?;
        consistent(&mut p.year, date.year())?;
        consistent(&mut p.ordinal, date.ordinal())?;
        let hour = (sod / 3600) as u32;
        consistent(&mut p.hour_div_12, hour / 12)?;
        consistent(&mut p.hour_mod_12, hour % 12)?;
        consistent(&mut p.minute, (sod / 60 % 60) as u32)?;
        Ok((p.date()?, p.time()?))
    }

    /// `(hour, minute, second, nanos)` with `nanos` possibly 10⁹ or more for `:60`.
    fn time(&self) -> Result<(u32, u32, u32, u32), ParseError> {
        let div = match self.hour_div_12 {
            Some(v) => v,
            None => return Err(ParseError::NOT_ENOUGH),
        };
        let md = match self.hour_mod_12 {
            Some(v) => v,
            None => return Err(ParseError::NOT_ENOUGH),
        };
        let minute = self.minute.ok_or(ParseError::NOT_ENOUGH)?;
        let (second, mut nano) = match self.second.unwrap_or(0) {
            60 => (59, 1_000_000_000),
            v => (v, 0),
        };
        nano += match self.nanosecond {
            Some(v) if self.second.is_some() => v,
            Some(_) => return Err(ParseError::NOT_ENOUGH),
            None => 0,
        };
        Ok((div * 12 + md, minute, second, nano))
    }
}

fn parse_items(s: &str, fmt: &str) -> Result<Parsed, ParseError> {
    let mut p = Parsed::default();
    let mut s = s;
    for item in tokenize(fmt) {
        match item {
            Item::Literal(lit) => {
                if s.len() < lit.len() {
                    return Err(ParseError::TOO_SHORT);
                }
                if !s.starts_with(lit) {
                    return Err(ParseError::INVALID);
                }
                s = &s[lit.len()..];
            }
            Item::Space => s = s.trim_start(),
            Item::Num(n) => {
                s = s.trim_start();
                let v = if matches!(n, Num::Year | Num::IsoYear) && s.starts_with('-') {
                    let (r, v) = number(&s[1..], 1, usize::MAX)?;
                    s = r;
                    0i64.checked_sub(v).ok_or(ParseError::OUT_OF_RANGE)?
                } else if matches!(n, Num::Year | Num::IsoYear) && s.starts_with('+') {
                    let (r, v) = number(&s[1..], 1, usize::MAX)?;
                    s = r;
                    v
                } else {
                    let width = match n {
                        Num::Year | Num::IsoYear => 4,
                        Num::WeekdayFromMonday | Num::WeekdayFromSunday => 1,
                        Num::Ordinal => 3,
                        Num::Nanosecond => 9,
                        Num::Timestamp => usize::MAX,
                        _ => 2,
                    };
                    let (r, v) = number(s, 1, width)?;
                    s = r;
                    v
                };
                p.set_num(n, v)?;
            }
            Item::Fixed(f) => s = parse_fixed(&mut p, f, s)?,
            Item::Unsupported => return Err(ParseError::UNSUPPORTED),
            Item::Error => return Err(ParseError::BAD_FORMAT),
        }
    }
    if s.is_empty() {
        Ok(p)
    } else {
        Err(ParseError::TOO_LONG)
    }
}

fn parse_fixed<'a>(p: &mut Parsed, f: Fixed, s: &'a str) -> Result<&'a str, ParseError> {
    match f {
        Fixed::ShortMonth => {
            let (r, m) = short_month0(s)?;
            consistent(&mut p.month, m as u32 + 1)?;
            Ok(r)
        }
        Fixed::LongMonth => {
            const SUFFIX: [&[u8]; 12] = [
                b"uary", b"ruary", b"ch", b"il", b"", b"e", b"y", b"ust", b"tember", b"ober",
                b"ember", b"ember",
            ];
            let (mut r, m) = short_month0(s)?;
            r = skip_suffix(r, SUFFIX[m as usize]);
            consistent(&mut p.month, m as u32 + 1)?;
            Ok(r)
        }
        Fixed::ShortWeekday => {
            let (r, w) = short_weekday(s)?;
            consistent(&mut p.weekday, w)?;
            Ok(r)
        }
        Fixed::LongWeekday => {
            const SUFFIX: [&[u8]; 7] = [
                b"day", b"sday", b"nesday", b"rsday", b"day", b"urday", b"day",
            ];
            let (mut r, w) = short_weekday(s)?;
            r = skip_suffix(r, SUFFIX[w.num_days_from_monday() as usize]);
            consistent(&mut p.weekday, w)?;
            Ok(r)
        }
        Fixed::AmPm => {
            if s.len() < 2 {
                return Err(ParseError::TOO_SHORT);
            }
            let b = s.as_bytes();
            let pm = match (b[0] | 32, b[1] | 32) {
                (b'a', b'm') => 0,
                (b'p', b'm') => 1,
                _ => return Err(ParseError::INVALID),
            };
            consistent(&mut p.hour_div_12, pm)?;
            Ok(&s[2..])
        }
        Fixed::Frac => match s.strip_prefix('.') {
            Some(frac) => {
                let (r, v) = scan_nanosecond(frac)?;
                consistent(&mut p.nanosecond, v)?;
                Ok(r)
            }
            None => Ok(s),
        },
        Fixed::FracDigits(d) => match s.strip_prefix('.') {
            Some(frac) => {
                let (r, v) = nanosecond_fixed(frac, d)?;
                consistent(&mut p.nanosecond, v)?;
                Ok(r)
            }
            None => Ok(s),
        },
        Fixed::FracDigitsNoDot(d) => {
            if s.len() < d {
                return Err(ParseError::TOO_SHORT);
            }
            let (r, v) = nanosecond_fixed(s, d)?;
            consistent(&mut p.nanosecond, v)?;
            Ok(r)
        }
        Fixed::ZoneName => Ok(s.trim_start_matches(|c: char| !c.is_whitespace())),
        Fixed::Offset => {
            // A naive result drops the offset, but two different offsets still conflict.
            let (r, off) = scan_offset(s.trim_start(), true, false)?;
            consistent(&mut p.offset, off)?;
            Ok(r)
        }
    }
}

fn nanosecond_fixed(s: &str, digits: usize) -> Result<(&str, u32), ParseError> {
    const SCALE: [i64; 10] = [
        0,
        100_000_000,
        10_000_000,
        1_000_000,
        100_000,
        10_000,
        1_000,
        100,
        10,
        1,
    ];
    let (r, v) = number(s, digits, digits)?;
    let v = v
        .checked_mul(SCALE[digits])
        .ok_or(ParseError::OUT_OF_RANGE)?;
    range(v, 0, 999_999_999)?;
    Ok((r, v as u32))
}

fn skip_suffix<'a>(s: &'a str, suffix: &[u8]) -> &'a str {
    if s.len() >= suffix.len() && s.as_bytes()[..suffix.len()].eq_ignore_ascii_case(suffix) {
        &s[suffix.len()..]
    } else {
        s
    }
}

fn short_month0(s: &str) -> Result<(&str, u8), ParseError> {
    if s.len() < 3 {
        return Err(ParseError::TOO_SHORT);
    }
    let b = s.as_bytes();
    let m = match (b[0] | 32, b[1] | 32, b[2] | 32) {
        (b'j', b'a', b'n') => 0,
        (b'f', b'e', b'b') => 1,
        (b'm', b'a', b'r') => 2,
        (b'a', b'p', b'r') => 3,
        (b'm', b'a', b'y') => 4,
        (b'j', b'u', b'n') => 5,
        (b'j', b'u', b'l') => 6,
        (b'a', b'u', b'g') => 7,
        (b's', b'e', b'p') => 8,
        (b'o', b'c', b't') => 9,
        (b'n', b'o', b'v') => 10,
        (b'd', b'e', b'c') => 11,
        _ => return Err(ParseError::INVALID),
    };
    Ok((&s[3..], m))
}

fn short_weekday(s: &str) -> Result<(&str, Weekday), ParseError> {
    if s.len() < 3 {
        return Err(ParseError::TOO_SHORT);
    }
    let b = s.as_bytes();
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

/// Parses the date fields of `s` by `fmt`; other fields are checked but ignored.
pub(crate) fn parse_date(s: &str, fmt: &str) -> Result<Date, ParseError> {
    parse_items(s, fmt)?.date()
}

/// Parses the time fields of `s` by `fmt`; date fields are parsed but neither
/// validated nor used, as for chrono's `NaiveTime`.
///
/// A leap second (`:60`) carries into the following second, as it does for a
/// date and time. A time of day has no date to carry into, so a carry past
/// midnight (`23:59:60`) is out of range rather than wrapped to `00:00:00`.
pub(crate) fn parse_time(s: &str, fmt: &str) -> Result<Time, ParseError> {
    let p = parse_items(s, fmt)?;
    let (hour, minute, second, nano) = p.time()?;
    let carry = nano / 1_000_000_000;
    let nano = nano % 1_000_000_000;
    let sod = hour * 3600 + minute * 60 + second + carry;
    if sod >= 86_400 {
        return Err(ParseError::OUT_OF_RANGE);
    }
    Ok(Time::from_secs_of_day(sod, nano))
}

/// Parses a date and a time of day by `fmt`. A leap second (`:60`) carries into
/// the following second, so the result never holds one.
pub(crate) fn parse_date_time(s: &str, fmt: &str) -> Result<(Date, Time), ParseError> {
    let p = parse_items(s, fmt)?;
    let (date, (h, m, sec, nano)) = match (p.date(), p.time()) {
        (Ok(d), Ok(t)) => {
            // A given timestamp (`%s`) must agree with the fields; a leap second may be one off.
            if let Some(given) = p.timestamp {
                let ts = d.days_since_epoch() * 86_400 + (t.0 * 3600 + t.1 * 60 + t.2) as i64;
                if given != ts && !(t.3 >= 1_000_000_000 && given == ts + 1) {
                    return Err(ParseError::IMPOSSIBLE);
                }
            }
            (d, t)
        }
        (d, t) => match p.timestamp {
            // The fields alone are not enough: rebuild them from the timestamp.
            Some(ts) => p.resolve_with_timestamp(ts, d, t)?,
            None => return Err(d.err().or(t.err()).unwrap()),
        },
    };
    let carry = (nano / 1_000_000_000) as i64;
    let nano = nano % 1_000_000_000;
    let sod = (h * 3600 + m * 60 + sec) as i64 + carry;
    let date = date
        .checked_add_days(sod / 86_400)
        .ok_or(ParseError::OUT_OF_RANGE)?;
    let time = Time::from_secs_of_day((sod % 86_400) as u32, nano);
    Ok((date, time))
}
