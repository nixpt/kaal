use crate::Offset;
use crate::civil;
use crate::date::{MAX_YEAR, MIN_YEAR};
use crate::error::ParseError;
use crate::heap::*;
use crate::naive::NaiveDateTime;
use crate::rfc3339::SecondsFormat;
use crate::span::Span;
use crate::zoned::Zoned;
use core::fmt;
use core::ops::{Add, AddAssign, Sub, SubAssign};
use core::str::FromStr;

pub(crate) const MIN_SECS: i64 = civil::days_from_civil(MIN_YEAR, 1, 1) * 86_400;
pub(crate) const MAX_SECS: i64 = civil::days_from_civil(MAX_YEAR + 1, 1, 1) * 86_400 - 1;
const NANOS_PER_SEC: i128 = 1_000_000_000;

/// An instant on the UTC timeline: whole seconds since the Unix epoch plus nanoseconds.
///
/// The range is years -262143 to 262142, the same as chrono's `DateTime<Utc>`.
/// There are no leap seconds: a Unix timestamp is a count of uniform seconds.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Timestamp {
    secs: i64,
    nanos: u32,
}

impl Timestamp {
    /// 1970-01-01T00:00:00Z.
    pub const UNIX_EPOCH: Timestamp = Timestamp { secs: 0, nanos: 0 };
    /// The earliest instant: -262143-01-01T00:00:00Z.
    pub const MIN: Timestamp = Timestamp {
        secs: MIN_SECS,
        nanos: 0,
    };
    /// The latest instant: +262142-12-31T23:59:59.999999999Z.
    pub const MAX: Timestamp = Timestamp {
        secs: MAX_SECS,
        nanos: 999_999_999,
    };

    /// `secs` since the epoch plus `nanos` (below 10⁹); `None` out of range.
    pub const fn new(secs: i64, nanos: u32) -> Option<Timestamp> {
        if nanos < 1_000_000_000 && secs >= MIN_SECS && secs <= MAX_SECS {
            Some(Timestamp { secs, nanos })
        } else {
            None
        }
    }

    /// Whole seconds since the epoch.
    pub const fn from_secs(secs: i64) -> Option<Timestamp> {
        Timestamp::new(secs, 0)
    }
    /// Milliseconds since the epoch (floor semantics before 1970).
    pub fn from_millis(ms: i64) -> Option<Timestamp> {
        Timestamp::from_total_nanos(ms as i128 * 1_000_000)
    }
    /// Microseconds since the epoch.
    pub fn from_micros(us: i64) -> Option<Timestamp> {
        Timestamp::from_total_nanos(us as i128 * 1000)
    }
    /// Nanoseconds since the epoch (every `i64` is in range).
    pub fn from_nanos(ns: i64) -> Timestamp {
        Timestamp::from_total_nanos(ns as i128).expect("i64 nanoseconds are always in range")
    }

    pub(crate) fn from_total_nanos(n: i128) -> Option<Timestamp> {
        let secs = i64::try_from(n.div_euclid(NANOS_PER_SEC)).ok()?;
        Timestamp::new(secs, n.rem_euclid(NANOS_PER_SEC) as u32)
    }

    pub(crate) fn total_nanos(self) -> i128 {
        self.secs as i128 * NANOS_PER_SEC + self.nanos as i128
    }

    /// The current time.
    #[cfg(feature = "std")]
    pub fn now() -> Timestamp {
        match std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
            Ok(d) => Timestamp {
                secs: d.as_secs() as i64,
                nanos: d.subsec_nanos(),
            },
            Err(e) => {
                let d = e.duration();
                let total = -(d.as_nanos() as i128);
                Timestamp::from_total_nanos(total).unwrap_or(Timestamp::MIN)
            }
        }
    }

    /// Whole seconds since the epoch (floor).
    pub const fn as_secs(self) -> i64 {
        self.secs
    }
    /// The nanoseconds within the second, `0..1_000_000_000`.
    pub const fn subsec_nanos(self) -> u32 {
        self.nanos
    }
    /// Milliseconds since the epoch (floor).
    pub fn as_millis(self) -> i64 {
        self.secs * 1000 + (self.nanos / 1_000_000) as i64
    }
    /// Microseconds since the epoch (floor).
    pub fn as_micros(self) -> i64 {
        self.secs * 1_000_000 + (self.nanos / 1000) as i64
    }
    /// Nanoseconds since the epoch; `None` outside roughly 1677..2262.
    pub fn as_nanos_opt(self) -> Option<i64> {
        i64::try_from(self.total_nanos()).ok()
    }

    /// Adds a span; `None` if the result is out of range.
    pub fn checked_add(self, span: Span) -> Option<Timestamp> {
        Timestamp::from_total_nanos(self.total_nanos() + span.total_nanos())
    }
    /// Subtracts a span; `None` if the result is out of range.
    pub fn checked_sub(self, span: Span) -> Option<Timestamp> {
        Timestamp::from_total_nanos(self.total_nanos() - span.total_nanos())
    }

    /// Adds whole calendar months to the UTC date, keeping the time of day and
    /// clamping the day to the last of the target month; `None` out of range.
    pub fn checked_add_months(self, months: i64) -> Option<Timestamp> {
        self.to_zoned(Offset::UTC)
            .checked_add_months(months)
            .map(|z| z.timestamp())
    }
    /// Subtracts whole calendar months from the UTC date with the same clamping;
    /// `None` out of range.
    pub fn checked_sub_months(self, months: i64) -> Option<Timestamp> {
        self.to_zoned(Offset::UTC)
            .checked_sub_months(months)
            .map(|z| z.timestamp())
    }

    /// Rounds the instant to the nearest multiple of `unit` counted from the
    /// Unix epoch, halves away from zero; `None` for a zero unit or out of range.
    ///
    /// ```
    /// use kaal::{Span, Timestamp};
    ///
    /// let t = Timestamp::parse_rfc3339("2023-11-14T22:13:20.750Z").unwrap();
    /// assert_eq!(t.duration_round(Span::seconds(1)).unwrap().to_string(), "2023-11-14T22:13:21Z");
    /// ```
    pub fn duration_round(self, unit: Span) -> Option<Timestamp> {
        Timestamp::from_total_nanos(crate::span::round_nanos(self.total_nanos(), unit, true)?)
    }

    /// Rounds the instant toward the epoch to a multiple of `unit`; `None` for a
    /// zero unit.
    ///
    /// ```
    /// use kaal::{Span, Timestamp};
    ///
    /// let t = Timestamp::parse_rfc3339("2023-11-14T22:13:20.750Z").unwrap();
    /// assert_eq!(t.duration_trunc(Span::seconds(1)).unwrap().to_string(), "2023-11-14T22:13:20Z");
    /// ```
    pub fn duration_trunc(self, unit: Span) -> Option<Timestamp> {
        Timestamp::from_total_nanos(crate::span::round_nanos(self.total_nanos(), unit, false)?)
    }
    /// `self - earlier` as a signed span.
    pub fn signed_duration_since(self, earlier: Timestamp) -> Span {
        Span::from_total_nanos(self.total_nanos() - earlier.total_nanos())
            .expect("difference of two timestamps exceeds the Span range")
    }

    /// The same instant seen from `offset`.
    ///
    /// # Panics
    ///
    /// Panics when the local date and time at `offset` would fall outside the
    /// supported years, as for [`Timestamp::MAX`] at a positive offset. Use
    /// [`Zoned::checked_new`] to get `None` instead.
    pub fn to_zoned(self, offset: Offset) -> Zoned {
        Zoned::new(self, offset)
    }

    /// The same instant as a civil date and time in UTC.
    ///
    /// The inverse of [`NaiveDateTime::and_utc`].
    ///
    /// ```
    /// use kaal::{Date, Time, Timestamp};
    ///
    /// let t = Timestamp::parse_rfc3339("2024-02-29T12:34:56Z").unwrap();
    /// let dt = t.to_naive_utc();
    /// assert_eq!(dt.date(), Date::from_ymd(2024, 2, 29).unwrap());
    /// assert_eq!(dt.time(), Time::from_hms_nano(12, 34, 56, 0).unwrap());
    /// assert_eq!(dt.and_utc(), t);
    /// ```
    pub fn to_naive_utc(self) -> NaiveDateTime {
        let z = self.to_zoned(Offset::UTC);
        NaiveDateTime::new(z.date(), z.time())
    }

    /// RFC 3339 with `+00:00` for UTC, like chrono's `to_rfc3339()` on `DateTime<Utc>`.
    pub fn to_rfc3339(self) -> String {
        self.to_zoned(Offset::UTC).to_rfc3339()
    }
    /// RFC 3339 with the given fraction rule; `use_z` selects `Z` over `+00:00`.
    pub fn to_rfc3339_opts(self, fmt: SecondsFormat, use_z: bool) -> String {
        self.to_zoned(Offset::UTC).to_rfc3339_opts(fmt, use_z)
    }
    /// Formats with strftime patterns, in UTC (`%Z` prints `UTC`).
    pub fn format(self, pattern: &str) -> Result<String, crate::FormatError> {
        self.to_zoned(Offset::UTC)
            .format_named(pattern, Some("UTC"))
    }
    /// RFC 2822 in UTC (`Tue, 14 Nov 2023 22:13:20 +0000`); panics outside
    /// years 0 to 9999, as chrono's formatter does.
    pub fn to_rfc2822(self) -> String {
        self.to_zoned(Offset::UTC).to_rfc2822()
    }
    /// Parses RFC 2822 (any offset) and converts to UTC; see [`Zoned::parse_rfc2822`].
    pub fn parse_rfc2822(s: &str) -> Result<Timestamp, ParseError> {
        Zoned::parse_rfc2822(s).map(|z| z.timestamp())
    }
    /// Parses strict RFC 3339 (any offset) and converts to UTC.
    pub fn parse_rfc3339(s: &str) -> Result<Timestamp, ParseError> {
        Zoned::parse_rfc3339(s).map(|z| z.timestamp())
    }
}

impl Add<Span> for Timestamp {
    type Output = Timestamp;
    fn add(self, rhs: Span) -> Timestamp {
        self.checked_add(rhs)
            .expect("`Timestamp + Span` overflowed")
    }
}
impl Sub<Span> for Timestamp {
    type Output = Timestamp;
    fn sub(self, rhs: Span) -> Timestamp {
        self.checked_sub(rhs)
            .expect("`Timestamp - Span` overflowed")
    }
}
impl Sub<Timestamp> for Timestamp {
    type Output = Span;
    fn sub(self, rhs: Timestamp) -> Span {
        self.signed_duration_since(rhs)
    }
}
impl AddAssign<Span> for Timestamp {
    fn add_assign(&mut self, rhs: Span) {
        *self = *self + rhs;
    }
}
impl SubAssign<Span> for Timestamp {
    fn sub_assign(&mut self, rhs: Span) {
        *self = *self - rhs;
    }
}

#[cfg(feature = "std")]
impl From<std::time::SystemTime> for Timestamp {
    /// Converts, saturating at [`Timestamp::MAX`] or [`Timestamp::MIN`] when the
    /// system time lies beyond the supported range on that side.
    fn from(t: std::time::SystemTime) -> Timestamp {
        match t.duration_since(std::time::UNIX_EPOCH) {
            Ok(d) => Timestamp::from_total_nanos(d.as_nanos() as i128).unwrap_or(Timestamp::MAX),
            Err(e) => Timestamp::from_total_nanos(-(e.duration().as_nanos() as i128))
                .unwrap_or(Timestamp::MIN),
        }
    }
}

impl fmt::Display for Timestamp {
    /// RFC 3339 in UTC, `Z` suffix, 0, 3, 6 or 9 fraction digits.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.to_zoned(Offset::UTC)
            .write_rfc3339(f, SecondsFormat::AutoSi, true)
    }
}
impl fmt::Debug for Timestamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}
impl FromStr for Timestamp {
    type Err = ParseError;
    /// The relaxed grammar described at [`Zoned`]'s `FromStr`.
    fn from_str(s: &str) -> Result<Timestamp, ParseError> {
        s.parse::<Zoned>().map(|z| z.timestamp())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rand64(state: &mut u64) -> u64 {
        *state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        *state
    }

    fn rand128(state: &mut u64) -> i128 {
        ((rand64(state) as i128) << 64) | rand64(state) as i128
    }

    /// The multiple of `u` nearest to `x`, halves away from zero.
    fn nearest_multiple(x: i128, u: i128) -> i128 {
        let below = x.div_euclid(u) * u;
        let above = below + u;
        match (x - below).cmp(&(above - x)) {
            core::cmp::Ordering::Less => below,
            core::cmp::Ordering::Greater => above,
            core::cmp::Ordering::Equal if x >= 0 => above,
            core::cmp::Ordering::Equal => below,
        }
    }

    #[test]
    fn rounding_invariants_hold() {
        let mut state = 0x9E37_79B9_7F4A_7C15;
        let min = Timestamp::MIN.total_nanos();
        let max = Timestamp::MAX.total_nanos();
        let max_unit = Span::MAX.total_nanos();
        for _ in 0..100_000 {
            let n = rand128(&mut state).rem_euclid(max - min + 1) + min;
            let instant = Timestamp::from_total_nanos(n).unwrap();
            let raw_unit = rand128(&mut state).rem_euclid(max_unit) + 1;
            let unit = if raw_unit <= i64::MAX as i128 {
                Span::nanoseconds(raw_unit as i64)
            } else {
                Span::milliseconds((raw_unit / 1_000_000) as i64)
            };
            let u = unit.total_nanos();

            let truncated = instant
                .duration_trunc(unit)
                .expect("truncation never leaves the range");
            let s = truncated.total_nanos();
            assert_eq!(s % u, 0, "trunc({n}, {u}) = {s} is not a multiple");
            assert!((n - s).abs() < u, "trunc({n}, {u}) = {s} is a unit away");
            assert!(
                s.abs() <= n.abs(),
                "trunc({n}, {u}) = {s} moved away from the epoch"
            );
            assert_eq!(truncated.duration_trunc(unit), Some(truncated));
            assert_eq!(truncated.duration_round(unit), Some(truncated));

            match instant.duration_round(unit) {
                Some(rounded) => {
                    let r = rounded.total_nanos();
                    assert_eq!(r % u, 0, "round({n}, {u}) = {r} is not a multiple");
                    assert!(
                        (r - n).abs() * 2 <= u,
                        "round({n}, {u}) = {r} is over half a unit away"
                    );
                    assert_eq!(rounded.duration_round(unit), Some(rounded));
                    assert_eq!(rounded.duration_trunc(unit), Some(rounded));
                    if (r - n).abs() * 2 == u {
                        let below = n.div_euclid(u) * u;
                        assert_eq!(r, if n >= 0 { below + u } else { below });
                    }
                }
                None => {
                    let nearest = nearest_multiple(n, u);
                    assert!(
                        nearest < min || nearest > max,
                        "round({n}, {u}) returned None but {nearest} is representable"
                    );
                }
            }
        }
    }

    #[test]
    fn bounds_match_documented_years() {
        assert_eq!(Timestamp::MIN.to_string(), "-262143-01-01T00:00:00Z");
        assert_eq!(
            Timestamp::MAX.to_string(),
            "+262142-12-31T23:59:59.999999999Z"
        );
        assert!(Timestamp::new(MIN_SECS - 1, 0).is_none());
        assert!(Timestamp::new(MAX_SECS + 1, 0).is_none());
        assert!(Timestamp::new(0, 1_000_000_000).is_none());
    }

    #[test]
    fn floor_semantics_before_epoch() {
        let t = Timestamp::from_millis(-1).unwrap();
        assert_eq!(t.as_secs(), -1);
        assert_eq!(t.subsec_nanos(), 999_000_000);
        assert_eq!(t.as_millis(), -1);
    }

    #[test]
    fn arithmetic() {
        let a = Timestamp::new(100, 500_000_000).unwrap();
        let b = a + Span::milliseconds(750);
        assert_eq!((b.as_secs(), b.subsec_nanos()), (101, 250_000_000));
        assert_eq!(b - a, Span::milliseconds(750));
        assert!(Timestamp::MAX.checked_add(Span::nanoseconds(1)).is_none());
    }

    #[test]
    fn rounding_instants() {
        let t = Timestamp::parse_rfc3339("2023-11-14T22:13:20.750Z").unwrap();
        assert_eq!(
            t.duration_round(Span::seconds(1)).unwrap().to_string(),
            "2023-11-14T22:13:21Z"
        );
        assert_eq!(
            t.duration_trunc(Span::seconds(1)).unwrap().to_string(),
            "2023-11-14T22:13:20Z"
        );
        // Before the epoch: halves away from zero, truncation toward the epoch.
        let half = Timestamp::parse_rfc3339("1969-12-31T23:59:59.500Z").unwrap();
        assert_eq!(
            half.duration_round(Span::seconds(1)).unwrap().to_string(),
            "1969-12-31T23:59:59Z"
        );
        assert_eq!(
            half.duration_trunc(Span::seconds(1)).unwrap().to_string(),
            "1970-01-01T00:00:00Z"
        );
        assert_eq!(t.duration_round(Span::ZERO), None);
        // `MAX` has an odd nanosecond field, so rounding up to 2 ns leaves the range.
        assert_eq!(Timestamp::MAX.duration_round(Span::nanoseconds(2)), None);
    }

    #[test]
    fn months_in_utc() {
        let t = Timestamp::parse_rfc3339("2020-01-31T00:00:00Z").unwrap();
        assert_eq!(
            t.checked_add_months(1).unwrap().to_string(),
            "2020-02-29T00:00:00Z"
        );
        assert_eq!(
            t.checked_sub_months(13).unwrap().to_string(),
            "2018-12-31T00:00:00Z"
        );
    }

    #[test]
    fn rfc3339_roundtrip() {
        let t = Timestamp::new(1_700_000_000, 123_000_000).unwrap();
        assert_eq!(t.to_string(), "2023-11-14T22:13:20.123Z");
        assert_eq!(t.to_string().parse::<Timestamp>().unwrap(), t);
    }
}
