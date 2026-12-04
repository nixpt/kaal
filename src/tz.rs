//! Local time zone from `TZ` or `/etc/localtime`: a TZif (RFC 8536) reader and
//! POSIX `TZ` rule evaluator. No time-zone database is bundled; named zones
//! are read from the system's zoneinfo directory.

use crate::civil;
use crate::{Offset, Timestamp};
use core::fmt;
use std::ffi::{OsStr, OsString};
use std::sync::{Arc, Mutex};

/// A TZif or POSIX `TZ` string could not be understood.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TzError(String);

impl TzError {
    fn new(msg: &str) -> TzError {
        TzError(msg.to_string())
    }
}

impl fmt::Display for TzError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid time zone data: {}", self.0)
    }
}

impl std::error::Error for TzError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RuleKind {
    /// `Jn`: day 1..=365, February 29 never counted.
    Julian1(i64),
    /// `n`: day 0..=365, February 29 counted.
    Julian0(i64),
    /// `Mm.w.d`: month, week (5 = last), weekday (0 = Sunday).
    Mwd(i64, i64, i64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Rule {
    kind: RuleKind,
    time: i64,
}

impl Rule {
    /// Seconds from the epoch, in the local time the rule is expressed in.
    fn local_secs(&self, year: i64) -> i64 {
        let jan1 = civil::days_from_civil(year, 1, 1);
        let day = match self.kind {
            RuleKind::Julian1(n) => jan1 + n - 1 + i64::from(civil::is_leap(year) && n >= 60),
            RuleKind::Julian0(n) => jan1 + n,
            RuleKind::Mwd(m, w, d) => {
                let first = civil::days_from_civil(year, m, 1);
                let first_wd = (first + 4).rem_euclid(7);
                let mut day = first + (d - first_wd).rem_euclid(7) + (w - 1) * 7;
                while day >= first + civil::days_in_month(year, m) {
                    day -= 7;
                }
                day
            }
        };
        day * 86_400 + self.time
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Dst {
    offset: i32,
    start: Rule,
    end: Rule,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PosixRule {
    std_offset: i32,
    dst: Option<Dst>,
}

impl PosixRule {
    fn offset_at(&self, secs: i64) -> i32 {
        let Some(dst) = &self.dst else {
            return self.std_offset;
        };
        let (year, _, _) =
            civil::civil_from_days((secs + self.std_offset as i64).div_euclid(86_400));
        let start = dst.start.local_secs(year) - self.std_offset as i64;
        let end = dst.end.local_secs(year) - dst.offset as i64;
        let in_dst = if start < end {
            secs >= start && secs < end
        } else {
            !(secs >= end && secs < start)
        };
        if in_dst { dst.offset } else { self.std_offset }
    }

    fn parse(s: &str) -> Result<PosixRule, TzError> {
        let mut p = Cursor {
            b: s.as_bytes(),
            i: 0,
        };
        p.name()?;
        let std_offset = -p.offset(24)?;
        if p.eof() {
            return Ok(PosixRule {
                std_offset,
                dst: None,
            });
        }
        p.name()?;
        let dst_offset = if p.eof() || p.peek() == Some(b',') {
            std_offset + 3600
        } else {
            -p.offset(24)?
        };
        let (start, end) = if p.peek() == Some(b',') {
            p.i += 1;
            let start = p.rule()?;
            if p.peek() != Some(b',') {
                return Err(TzError::new("missing DST end rule"));
            }
            p.i += 1;
            (start, p.rule()?)
        } else {
            (
                Rule {
                    kind: RuleKind::Mwd(3, 2, 0),
                    time: 7200,
                },
                Rule {
                    kind: RuleKind::Mwd(11, 1, 0),
                    time: 7200,
                },
            )
        };
        if !p.eof() {
            return Err(TzError::new("trailing characters in TZ rule"));
        }
        Ok(PosixRule {
            std_offset,
            dst: Some(Dst {
                offset: dst_offset,
                start,
                end,
            }),
        })
    }
}

struct Cursor<'a> {
    b: &'a [u8],
    i: usize,
}

impl Cursor<'_> {
    fn eof(&self) -> bool {
        self.i >= self.b.len()
    }
    fn peek(&self) -> Option<u8> {
        self.b.get(self.i).copied()
    }
    fn number(&mut self) -> Result<i64, TzError> {
        let start = self.i;
        let mut n: i64 = 0;
        while let Some(c) = self.peek().filter(u8::is_ascii_digit) {
            n = n * 10 + (c - b'0') as i64;
            if n > 1_000_000 {
                return Err(TzError::new("number too large"));
            }
            self.i += 1;
        }
        if self.i == start {
            return Err(TzError::new("expected a number"));
        }
        Ok(n)
    }
    fn name(&mut self) -> Result<(), TzError> {
        let start = self.i;
        if self.peek() == Some(b'<') {
            while let Some(c) = self.peek() {
                self.i += 1;
                if c == b'>' {
                    return Ok(());
                }
            }
            return Err(TzError::new("unterminated quoted zone name"));
        }
        while self.peek().is_some_and(|c| c.is_ascii_alphabetic()) {
            self.i += 1;
        }
        if self.i - start < 3 {
            return Err(TzError::new("zone name needs three letters"));
        }
        Ok(())
    }
    /// `[+-]hh[:mm[:ss]]`, in seconds; the hour may reach `max_hours`.
    fn offset(&mut self, max_hours: i64) -> Result<i32, TzError> {
        let sign = match self.peek() {
            Some(b'-') => {
                self.i += 1;
                -1
            }
            Some(b'+') => {
                self.i += 1;
                1
            }
            _ => 1,
        };
        let h = self.number()?;
        if h > max_hours {
            return Err(TzError::new("hour out of range"));
        }
        let mut secs = h * 3600;
        if self.peek() == Some(b':') {
            self.i += 1;
            let m = self.number()?;
            if m > 59 {
                return Err(TzError::new("minute out of range"));
            }
            secs += m * 60;
            if self.peek() == Some(b':') {
                self.i += 1;
                let s = self.number()?;
                if s > 59 {
                    return Err(TzError::new("second out of range"));
                }
                secs += s;
            }
        }
        Ok((sign * secs) as i32)
    }
    fn rule(&mut self) -> Result<Rule, TzError> {
        let kind = match self.peek() {
            Some(b'M') => {
                self.i += 1;
                let m = self.number()?;
                if self.peek() != Some(b'.') {
                    return Err(TzError::new("malformed M rule"));
                }
                self.i += 1;
                let w = self.number()?;
                if self.peek() != Some(b'.') {
                    return Err(TzError::new("malformed M rule"));
                }
                self.i += 1;
                let d = self.number()?;
                if !(1..=12).contains(&m) || !(1..=5).contains(&w) || d > 6 {
                    return Err(TzError::new("M rule out of range"));
                }
                RuleKind::Mwd(m, w, d)
            }
            Some(b'J') => {
                self.i += 1;
                let n = self.number()?;
                if !(1..=365).contains(&n) {
                    return Err(TzError::new("J rule out of range"));
                }
                RuleKind::Julian1(n)
            }
            _ => {
                let n = self.number()?;
                if n > 365 {
                    return Err(TzError::new("day rule out of range"));
                }
                RuleKind::Julian0(n)
            }
        };
        let time = if self.peek() == Some(b'/') {
            self.i += 1;
            self.offset(167)? as i64
        } else {
            7200
        };
        Ok(Rule { kind, time })
    }
}

/// Offsets for a zone, as read from TZif data or a POSIX `TZ` string.
#[derive(Debug, Clone)]
pub struct TimeZoneData {
    /// `(transition instant in Unix seconds, index into offsets)`, ascending.
    transitions: Vec<(i64, usize)>,
    /// Seconds east of UTC for each local time type.
    offsets: Vec<i32>,
    rule: Option<PosixRule>,
    /// The IANA name this zone was loaded under, kept so serde can write it
    /// back. It is not part of equality.
    #[cfg(feature = "serde")]
    name: Option<String>,
}

impl PartialEq for TimeZoneData {
    fn eq(&self, other: &TimeZoneData) -> bool {
        self.transitions == other.transitions
            && self.offsets == other.offsets
            && self.rule == other.rule
    }
}

impl Eq for TimeZoneData {}

fn be(b: &[u8], at: usize, n: usize) -> Result<i64, TzError> {
    let s = b
        .get(at..at + n)
        .ok_or_else(|| TzError::new("truncated TZif data"))?;
    let v = s.iter().fold(0u64, |v, &x| (v << 8) | x as u64);
    Ok(if n == 4 {
        v as u32 as i32 as i64
    } else {
        v as i64
    })
}

struct Counts {
    isut: usize,
    isstd: usize,
    leap: usize,
    time: usize,
    typ: usize,
    chars: usize,
}

fn header(b: &[u8], at: usize) -> Result<(u8, Counts), TzError> {
    if b.get(at..at + 4) != Some(b"TZif") {
        return Err(TzError::new("missing TZif magic"));
    }
    let version = *b
        .get(at + 4)
        .ok_or_else(|| TzError::new("truncated TZif header"))?;
    let c = |k: usize| -> Result<usize, TzError> { Ok(be(b, at + 20 + 4 * k, 4)? as u32 as usize) };
    Ok((
        version,
        Counts {
            isut: c(0)?,
            isstd: c(1)?,
            leap: c(2)?,
            time: c(3)?,
            typ: c(4)?,
            chars: c(5)?,
        },
    ))
}

impl Counts {
    fn body_len(&self, time_size: usize) -> usize {
        self.time * time_size
            + self.time
            + self.typ * 6
            + self.chars
            + self.leap * (time_size + 4)
            + self.isstd
            + self.isut
    }
}

impl TimeZoneData {
    /// UTC.
    pub fn utc() -> TimeZoneData {
        TimeZoneData::fixed(Offset::UTC)
    }

    /// A zone that is always `offset`.
    pub fn fixed(offset: Offset) -> TimeZoneData {
        TimeZoneData {
            transitions: Vec::new(),
            offsets: vec![offset.as_secs()],
            rule: None,
            #[cfg(feature = "serde")]
            name: None,
        }
    }

    /// Parses a TZif file (versions 1 to 4).
    pub fn from_tzif(data: &[u8]) -> Result<TimeZoneData, TzError> {
        let (version, c1) = header(data, 0)?;
        let (time_size, at, counts) = if version >= b'2' {
            let second = 44 + c1.body_len(4);
            let (_, c2) = header(data, second)?;
            (8, second + 44, c2)
        } else {
            (4, 44, c1)
        };
        if counts.typ == 0 {
            return Err(TzError::new("no local time types"));
        }
        let times_at = at;
        let idx_at = times_at + counts.time * time_size;
        let types_at = idx_at + counts.time;
        let end = types_at
            + counts.typ * 6
            + counts.chars
            + counts.leap * (time_size + 4)
            + counts.isstd
            + counts.isut;
        if data.len() < end {
            return Err(TzError::new("truncated TZif data"));
        }
        let mut offsets = Vec::with_capacity(counts.typ);
        for k in 0..counts.typ {
            offsets.push(be(data, types_at + k * 6, 4)? as i32);
        }
        let mut transitions = Vec::with_capacity(counts.time);
        for k in 0..counts.time {
            let t = be(data, times_at + k * time_size, time_size)?;
            let i = data[idx_at + k] as usize;
            if i >= counts.typ {
                return Err(TzError::new("transition type out of range"));
            }
            transitions.push((t, i));
        }
        let mut rule = None;
        if version >= b'2' && data.get(end) == Some(&b'\n') {
            let rest = &data[end + 1..];
            if let Some(nl) = rest.iter().position(|&c| c == b'\n') {
                if nl > 0 {
                    rule = Some(PosixRule::parse(
                        core::str::from_utf8(&rest[..nl])
                            .map_err(|_| TzError::new("footer is not UTF-8"))?,
                    )?);
                }
            }
        }
        Ok(TimeZoneData {
            transitions,
            offsets,
            rule,
            #[cfg(feature = "serde")]
            name: None,
        })
    }

    /// Parses a POSIX `TZ` string such as `CET-1CEST,M3.5.0,M10.5.0/3`.
    pub fn from_posix(s: &str) -> Result<TimeZoneData, TzError> {
        Ok(TimeZoneData {
            transitions: Vec::new(),
            offsets: Vec::new(),
            rule: Some(PosixRule::parse(s)?),
            #[cfg(feature = "serde")]
            name: None,
        })
    }

    fn secs_to_offset(secs: i32) -> Offset {
        Offset::east(secs).unwrap_or(Offset::UTC)
    }

    /// The offset in force at `ts`.
    pub fn offset_at(&self, ts: Timestamp) -> Offset {
        TimeZoneData::secs_to_offset(self.offset_secs_at(ts.as_secs()))
    }

    fn offset_secs_at(&self, secs: i64) -> i32 {
        let Some(&(last_t, last_i)) = self.transitions.last() else {
            return match &self.rule {
                Some(r) => r.offset_at(secs),
                None => self.offsets.first().copied().unwrap_or(0),
            };
        };
        if secs < self.transitions[0].0 {
            return self.offsets[0];
        }
        if secs >= last_t {
            return match &self.rule {
                Some(r) => r.offset_at(secs),
                None => self.offsets[last_i],
            };
        }
        let at = self.transitions.partition_point(|&(t, _)| t <= secs);
        self.offsets[self.transitions[at - 1].1]
    }

    /// The offsets that map the local clock reading `local_secs` (seconds since
    /// the epoch as if the local time were UTC) to an instant: both `None` in
    /// a gap, equal for one match, the earlier instant first when ambiguous.
    pub fn offsets_for_local(&self, local_secs: i64) -> (Option<Offset>, Option<Offset>) {
        let mut valid: Vec<i32> = Vec::with_capacity(2);
        for guess in [local_secs - 86_400, local_secs + 86_400] {
            let off = self.offset_secs_at(guess);
            if self.offset_secs_at(local_secs - off as i64) == off && !valid.contains(&off) {
                valid.push(off);
            }
        }
        valid.sort_unstable_by(|a, b| b.cmp(a));
        let o = TimeZoneData::secs_to_offset;
        match valid.as_slice() {
            [] => (None, None),
            [a] => (Some(o(*a)), Some(o(*a))),
            [a, b, ..] => (Some(o(*a)), Some(o(*b))),
        }
    }

    /// Loads a zone by name (`Europe/Berlin`) from the system zoneinfo
    /// directories, `$TZDIR` first.
    ///
    /// The name must look like an IANA name: `/`-separated segments of ASCII
    /// letters, digits, `_`, `+` and `-`, none empty and none starting with
    /// `-`. Anything else (`..`, an absolute path, a backslash, a drive
    /// letter, a NUL) is rejected before any file is opened.
    pub fn from_name(name: &str) -> Result<TimeZoneData, TzError> {
        if !is_zone_name(name) {
            return Err(TzError::new("not a zone name"));
        }
        let mut dirs: Vec<OsString> = Vec::new();
        if let Some(d) = std::env::var_os("TZDIR") {
            dirs.push(d);
        }
        for d in [
            "/usr/share/zoneinfo",
            "/usr/lib/zoneinfo",
            "/usr/share/lib/zoneinfo",
            "/etc/zoneinfo",
        ] {
            dirs.push(d.into());
        }
        for dir in dirs {
            if let Ok(bytes) = std::fs::read(std::path::Path::new(&dir).join(name)) {
                #[cfg_attr(not(feature = "serde"), allow(unused_mut))]
                let mut zone = TimeZoneData::from_tzif(&bytes)?;
                #[cfg(feature = "serde")]
                {
                    zone.name = Some(String::from(name));
                }
                return Ok(zone);
            }
        }
        Err(TzError::new("zone not found"))
    }

    /// The IANA name this zone was loaded under with `from_name`, if any.
    #[cfg(feature = "serde")]
    pub(crate) fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    fn from_env_value(v: &OsStr) -> TimeZoneData {
        let Some(s) = v.to_str() else {
            return TimeZoneData::utc();
        };
        let s = s.strip_prefix(':').unwrap_or(s);
        if s.is_empty() {
            return TimeZoneData::utc();
        }
        if s.starts_with('/') {
            return std::fs::read(s)
                .ok()
                .and_then(|b| TimeZoneData::from_tzif(&b).ok())
                .unwrap_or_else(TimeZoneData::utc);
        }
        TimeZoneData::from_name(s)
            .or_else(|_| TimeZoneData::from_posix(s))
            .unwrap_or_else(|_| TimeZoneData::utc())
    }
}

type Cache = Mutex<Option<(Option<OsString>, Arc<TimeZoneData>)>>;
static LOCAL: Cache = Mutex::new(None);

/// The process's local zone: `TZ` when set (empty means UTC; a path, a zone
/// name or a POSIX rule), else `/etc/localtime`, else UTC. Cached, and re-read
/// whenever `TZ` changes.
pub fn local() -> Arc<TimeZoneData> {
    let key = std::env::var_os("TZ");
    let mut guard = LOCAL.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((k, v)) = guard.as_ref() {
        if *k == key {
            return Arc::clone(v);
        }
    }
    let data = Arc::new(match &key {
        Some(v) => TimeZoneData::from_env_value(v),
        None => std::fs::read("/etc/localtime")
            .ok()
            .and_then(|b| TimeZoneData::from_tzif(&b).ok())
            .unwrap_or_else(TimeZoneData::utc),
    });
    *guard = Some((key, Arc::clone(&data)));
    data
}

/// The local offset at `ts`.
pub fn local_offset(ts: Timestamp) -> Offset {
    local().offset_at(ts)
}

/// Whether `name` has the shape of an IANA zone name, so that joining it onto
/// a zoneinfo directory cannot leave that directory.
fn is_zone_name(name: &str) -> bool {
    name.len() <= 255
        && name.split('/').all(|seg| {
            !seg.is_empty()
                && !seg.starts_with('-')
                && seg
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'+' | b'-'))
        })
}

#[cfg(test)]
mod tests {
    #[test]
    fn zone_name_shape() {
        for ok in [
            "UTC",
            "Europe/Berlin",
            "America/Argentina/Buenos_Aires",
            "America/Port-au-Prince",
            "Etc/GMT+5",
            "Etc/GMT-14",
        ] {
            assert!(super::is_zone_name(ok), "{ok}");
        }
        for bad in [
            "",
            "..",
            ".",
            "./UTC",
            "/etc/passwd",
            "../etc/passwd",
            "America/../../etc/passwd",
            "\\etc\\passwd",
            "..\\..\\etc",
            "C:foo",
            "C:\\Windows",
            "UTC\0",
            "Europe//Berlin",
            "Europe/",
            "zone.tab",
            "-rf",
            "Europe/Berlin ",
            "Éurope",
        ] {
            assert!(!super::is_zone_name(bad), "{bad:?}");
            assert_eq!(
                TimeZoneData::from_name(bad).unwrap_err().to_string(),
                "invalid time zone data: not a zone name",
                "{bad:?}"
            );
        }
        assert!(!super::is_zone_name(&"A".repeat(256)));
    }

    use super::*;

    fn at(z: &TimeZoneData, secs: i64) -> i32 {
        z.offset_at(Timestamp::from_secs(secs).unwrap()).as_secs()
    }

    #[test]
    fn posix_us_eastern() {
        let z = TimeZoneData::from_posix("EST5EDT,M3.2.0,M11.1.0").unwrap();
        assert_eq!(at(&z, 1_700_000_000), -5 * 3600);
        assert_eq!(at(&z, 1_690_000_000), -4 * 3600);
        // 2023-03-12T06:59:59Z is still EST, 07:00:00Z is EDT.
        assert_eq!(at(&z, 1_678_604_399), -5 * 3600);
        assert_eq!(at(&z, 1_678_604_400), -4 * 3600);
    }

    #[test]
    fn posix_southern_and_negative_dst() {
        let sydney = TimeZoneData::from_posix("AEST-10AEDT,M10.1.0,M4.1.0/3").unwrap();
        assert_eq!(at(&sydney, 1_704_067_200), 11 * 3600); // 2024-01-01
        assert_eq!(at(&sydney, 1_719_792_000), 10 * 3600); // 2024-07-01
        let dublin = TimeZoneData::from_posix("IST-1GMT0,M10.5.0,M3.5.0/1").unwrap();
        assert_eq!(at(&dublin, 1_704_067_200), 0);
        assert_eq!(at(&dublin, 1_719_792_000), 3600);
    }

    #[test]
    fn posix_fixed_and_errors() {
        let z = TimeZoneData::from_posix("<+0530>-5:30").unwrap();
        assert_eq!(at(&z, 0), 19_800);
        assert!(TimeZoneData::from_posix("").is_err());
        assert!(TimeZoneData::from_posix("EST5EDT,M13.1.0,M11.1.0").is_err());
        assert!(TimeZoneData::from_posix("EST").is_err());
    }

    #[test]
    fn tzif_rejects_garbage() {
        assert!(TimeZoneData::from_tzif(b"nope").is_err());
        assert!(TimeZoneData::from_tzif(b"TZif2").is_err());
    }

    #[test]
    fn local_gap_and_fold() {
        let z = TimeZoneData::from_posix("EST5EDT,M3.2.0,M11.1.0").unwrap();
        // 2023-03-12 02:30 local does not exist.
        let gap = civil::days_from_civil(2023, 3, 12) * 86_400 + 2 * 3600 + 1800;
        assert_eq!(z.offsets_for_local(gap), (None, None));
        // 2023-11-05 01:30 local happens twice.
        let fold = civil::days_from_civil(2023, 11, 5) * 86_400 + 3600 + 1800;
        let (a, b) = z.offsets_for_local(fold);
        assert_eq!(
            (a.unwrap().as_secs(), b.unwrap().as_secs()),
            (-4 * 3600, -5 * 3600)
        );
        let plain = civil::days_from_civil(2023, 6, 1) * 86_400 + 43_200;
        let (a, b) = z.offsets_for_local(plain);
        assert_eq!(a, b);
    }
}
