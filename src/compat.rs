//! chrono-shaped names over kaal's types, so most call sites only change a
//! `use` line: `Utc`, `Local`, `FixedOffset`, `DateTime<Tz>`, `NaiveDate`,
//! `Duration`, `SecondsFormat`, `Datelike`, `Timelike`, `TimeZone`.
//!
//! Output, parsing and serde forms are the same as chrono's, apart from the
//! differences listed in the crate docs.

use crate::date::Date;
use crate::heap::*;
use crate::{Offset, Span, Timestamp, Zoned};
use core::borrow::Borrow;
use core::cmp::Ordering;
use core::fmt;
use core::hash::{Hash, Hasher};
use core::ops::{Add, AddAssign, Sub, SubAssign};
use core::str::FromStr;

pub use crate::date::Weekday;
pub use crate::error::{OutOfRangeError, ParseError};
pub use crate::months::Months;
pub use crate::rfc3339::SecondsFormat;
#[cfg(feature = "serde")]
pub use crate::serde;

/// chrono's `Duration`, `TimeDelta` and kaal's [`Span`] are one type.
pub type Duration = Span;
/// See [`Duration`].
pub type TimeDelta = Span;

/// The result of mapping a local clock reading to an instant.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LocalResult<T> {
    /// The reading never happens (a DST gap).
    None,
    /// Exactly one instant.
    Single(T),
    /// Two instants (a DST fold): earlier first.
    Ambiguous(T, T),
}

impl<T> LocalResult<T> {
    /// The only instant, if there is exactly one.
    pub fn single(self) -> Option<T> {
        match self {
            LocalResult::Single(t) => Some(t),
            _ => None,
        }
    }
    /// The earlier instant.
    pub fn earliest(self) -> Option<T> {
        match self {
            LocalResult::Single(t) | LocalResult::Ambiguous(t, _) => Some(t),
            LocalResult::None => None,
        }
    }
    /// The later instant.
    pub fn latest(self) -> Option<T> {
        match self {
            LocalResult::Single(t) | LocalResult::Ambiguous(_, t) => Some(t),
            LocalResult::None => None,
        }
    }
    /// Panics unless there is exactly one instant.
    pub fn unwrap(self) -> T {
        match self {
            LocalResult::None => panic!("No such local time"),
            LocalResult::Single(t) => t,
            LocalResult::Ambiguous(..) => panic!("Ambiguous local time"),
        }
    }
    /// Maps the instants.
    pub fn map<U, F: FnMut(T) -> U>(self, mut f: F) -> LocalResult<U> {
        match self {
            LocalResult::None => LocalResult::None,
            LocalResult::Single(t) => LocalResult::Single(f(t)),
            LocalResult::Ambiguous(a, b) => LocalResult::Ambiguous(f(a), f(b)),
        }
    }
}

/// Year, month, day access, as chrono's trait of the same name.
pub trait Datelike {
    /// The year.
    fn year(&self) -> i32;
    /// Month, 1 to 12.
    fn month(&self) -> u32;
    /// Month, 0 to 11.
    fn month0(&self) -> u32 {
        self.month() - 1
    }
    /// Day of the month, 1 to 31.
    fn day(&self) -> u32;
    /// Day of the month, 0 to 30.
    fn day0(&self) -> u32 {
        self.day() - 1
    }
    /// Day of the year, 1 to 366.
    fn ordinal(&self) -> u32;
    /// Day of the year, 0 to 365.
    fn ordinal0(&self) -> u32 {
        self.ordinal() - 1
    }
    /// Day of the week.
    fn weekday(&self) -> Weekday;
}

/// Hour, minute, second access, as chrono's trait of the same name.
pub trait Timelike {
    /// Hour, 0 to 23.
    fn hour(&self) -> u32;
    /// Minute, 0 to 59.
    fn minute(&self) -> u32;
    /// Second, 0 to 59.
    fn second(&self) -> u32;
    /// Nanosecond within the second.
    fn nanosecond(&self) -> u32;
}

/// A calendar date without a zone.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NaiveDate(Date);

impl NaiveDate {
    /// `None` when the year is outside ±262143 or the month/day do not exist.
    pub fn from_ymd_opt(y: i32, m: u32, d: u32) -> Option<NaiveDate> {
        Date::from_ymd(y, m, d).map(NaiveDate)
    }
    /// Like [`NaiveDate::from_ymd_opt`], panicking on invalid input.
    pub fn from_ymd(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).expect("invalid or out-of-range date")
    }
    /// Parses by a strptime-style format; see [`Date::parse_from_str`].
    pub fn parse_from_str(s: &str, fmt: &str) -> Result<NaiveDate, ParseError> {
        Date::parse_from_str(s, fmt).map(NaiveDate)
    }
    /// The next day.
    pub fn succ_opt(&self) -> Option<NaiveDate> {
        self.0.checked_add_days(1).map(NaiveDate)
    }
    /// The previous day.
    pub fn pred_opt(&self) -> Option<NaiveDate> {
        self.0.checked_add_days(-1).map(NaiveDate)
    }
    /// Adds a span, truncated to whole days; `None` out of range.
    pub fn checked_add_signed(self, rhs: Duration) -> Option<NaiveDate> {
        self.0.checked_add_days(rhs.num_days()).map(NaiveDate)
    }
    /// Subtracts a span, truncated to whole days; `None` out of range.
    pub fn checked_sub_signed(self, rhs: Duration) -> Option<NaiveDate> {
        self.0.checked_add_days(-rhs.num_days()).map(NaiveDate)
    }
    /// Adds calendar months, clamping the day to the end of the target month.
    pub fn checked_add_months(self, months: Months) -> Option<NaiveDate> {
        self.0
            .checked_add_months(months.as_u32() as i64)
            .map(NaiveDate)
    }
    /// Subtracts calendar months, clamping the day to the end of the target month.
    pub fn checked_sub_months(self, months: Months) -> Option<NaiveDate> {
        self.0
            .checked_sub_months(months.as_u32() as i64)
            .map(NaiveDate)
    }
    /// `self - rhs` in whole days.
    pub fn signed_duration_since(self, rhs: NaiveDate) -> Duration {
        Span::days(self.0.days_since(rhs.0))
    }
    /// Formats with strftime patterns (date specifiers only).
    pub fn format(&self, pattern: &str) -> DelayedFormat {
        DelayedFormat {
            kind: FormatKind::Date(self.0),
            pattern: pattern.to_string(),
        }
    }
    /// The kaal date.
    pub fn into_date(self) -> Date {
        self.0
    }
}

impl Add<Duration> for NaiveDate {
    type Output = NaiveDate;
    /// Adds whole days (the sub-day part is dropped). Panics when the result is out of range.
    fn add(self, rhs: Duration) -> NaiveDate {
        self.checked_add_signed(rhs)
            .expect("`NaiveDate + TimeDelta` overflowed")
    }
}

impl Sub<Duration> for NaiveDate {
    type Output = NaiveDate;
    /// Subtracts whole days (the sub-day part is dropped). Panics when the result is out of range.
    fn sub(self, rhs: Duration) -> NaiveDate {
        self.checked_sub_signed(rhs)
            .expect("`NaiveDate - TimeDelta` overflowed")
    }
}

impl AddAssign<Duration> for NaiveDate {
    fn add_assign(&mut self, rhs: Duration) {
        *self = *self + rhs;
    }
}

impl SubAssign<Duration> for NaiveDate {
    fn sub_assign(&mut self, rhs: Duration) {
        *self = *self - rhs;
    }
}

impl Sub<NaiveDate> for NaiveDate {
    type Output = Duration;
    fn sub(self, rhs: NaiveDate) -> Duration {
        self.signed_duration_since(rhs)
    }
}

impl From<Date> for NaiveDate {
    fn from(d: Date) -> NaiveDate {
        NaiveDate(d)
    }
}
impl From<NaiveDate> for Date {
    fn from(d: NaiveDate) -> Date {
        d.0
    }
}
impl Datelike for NaiveDate {
    fn year(&self) -> i32 {
        self.0.year()
    }
    fn month(&self) -> u32 {
        self.0.month()
    }
    fn day(&self) -> u32 {
        self.0.day()
    }
    fn ordinal(&self) -> u32 {
        self.0.ordinal()
    }
    fn weekday(&self) -> Weekday {
        self.0.weekday()
    }
}
impl fmt::Display for NaiveDate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}
impl fmt::Debug for NaiveDate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}
impl FromStr for NaiveDate {
    type Err = ParseError;
    fn from_str(s: &str) -> Result<NaiveDate, ParseError> {
        s.parse().map(NaiveDate)
    }
}
#[cfg(feature = "serde")]
impl ::serde::Serialize for NaiveDate {
    fn serialize<S: ::serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(s)
    }
}
#[cfg(feature = "serde")]
impl<'de> ::serde::Deserialize<'de> for NaiveDate {
    fn deserialize<D: ::serde::Deserializer<'de>>(d: D) -> Result<NaiveDate, D::Error> {
        Date::deserialize(d).map(NaiveDate)
    }
}

/// A fixed offset from UTC.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct FixedOffset(Offset);

impl FixedOffset {
    /// Seconds east of UTC; `None` unless strictly inside ±24 h.
    pub fn east_opt(secs: i32) -> Option<FixedOffset> {
        Offset::east(secs).map(FixedOffset)
    }
    /// Seconds west of UTC; `None` unless strictly inside ±24 h.
    pub fn west_opt(secs: i32) -> Option<FixedOffset> {
        Offset::west(secs).map(FixedOffset)
    }
    /// Like [`FixedOffset::east_opt`], panicking when out of range.
    pub fn east(secs: i32) -> FixedOffset {
        FixedOffset::east_opt(secs).expect("FixedOffset::east out of bounds")
    }
    /// Like [`FixedOffset::west_opt`], panicking when out of range.
    pub fn west(secs: i32) -> FixedOffset {
        FixedOffset::west_opt(secs).expect("FixedOffset::west out of bounds")
    }
    /// Seconds east of UTC.
    pub fn local_minus_utc(&self) -> i32 {
        self.0.as_secs()
    }
    /// This offset.
    pub fn fix(&self) -> FixedOffset {
        *self
    }
}
impl From<Offset> for FixedOffset {
    fn from(o: Offset) -> FixedOffset {
        FixedOffset(o)
    }
}
impl From<FixedOffset> for Offset {
    fn from(o: FixedOffset) -> Offset {
        o.0
    }
}
impl fmt::Display for FixedOffset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}
impl fmt::Debug for FixedOffset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

/// Coordinated Universal Time.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Utc;

impl Utc {
    /// The current time.
    #[cfg(feature = "std")]
    pub fn now() -> DateTime<Utc> {
        DateTime::from_parts(Timestamp::now(), Utc)
    }
}
impl fmt::Display for Utc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("UTC")
    }
}
impl fmt::Debug for Utc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Z")
    }
}

/// The system's local zone, from `TZ` or `/etc/localtime`.
#[cfg(feature = "std")]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub struct Local;

#[cfg(feature = "std")]
impl Local {
    /// The current time.
    pub fn now() -> DateTime<Local> {
        DateTime::from_parts(Timestamp::now(), Local)
    }
}

/// A time zone: something that knows the offset in force at an instant.
pub trait TimeZone: Clone + Sized {
    #[doc(hidden)]
    fn offset_for(&self, ts: Timestamp) -> Offset;
    #[doc(hidden)]
    fn offsets_for_local(&self, local_secs: i64) -> (Option<Offset>, Option<Offset>);
    #[doc(hidden)]
    fn is_utc(&self) -> bool {
        false
    }

    /// The instant `secs` + `nsecs` after the epoch in this zone.
    fn timestamp_opt(&self, secs: i64, nsecs: u32) -> LocalResult<DateTime<Self>> {
        match Timestamp::new(secs, nsecs) {
            Some(ts) => DateTime::try_from_parts(ts, self.clone())
                .map_or(LocalResult::None, LocalResult::Single),
            None => LocalResult::None,
        }
    }
    /// Milliseconds after the epoch in this zone.
    fn timestamp_millis_opt(&self, ms: i64) -> LocalResult<DateTime<Self>> {
        match Timestamp::from_millis(ms) {
            Some(ts) => DateTime::try_from_parts(ts, self.clone())
                .map_or(LocalResult::None, LocalResult::Single),
            None => LocalResult::None,
        }
    }
    /// Nanoseconds after the epoch in this zone.
    fn timestamp_nanos(&self, ns: i64) -> DateTime<Self> {
        DateTime::from_parts(Timestamp::from_nanos(ns), self.clone())
    }
    /// The instant a local clock reading maps to in this zone.
    fn with_ymd_and_hms(
        &self,
        year: i32,
        month: u32,
        day: u32,
        hour: u32,
        min: u32,
        sec: u32,
    ) -> LocalResult<DateTime<Self>> {
        let (Some(date), Some(time)) = (
            Date::from_ymd(year, month, day),
            crate::Time::from_hms_nano(hour, min, sec, 0),
        ) else {
            return LocalResult::None;
        };
        let local_secs = date.days_since_epoch() * 86_400 + time.secs_of_day() as i64;
        let make = |off: Offset| {
            Zoned::from_civil(date, time, off)
                .and_then(|z| DateTime::try_from_parts(z.timestamp(), self.clone()))
        };
        match self.offsets_for_local(local_secs) {
            (Some(a), Some(b)) if a == b => make(a).map_or(LocalResult::None, LocalResult::Single),
            (Some(a), Some(b)) => match (make(a), make(b)) {
                (Some(x), Some(y)) => LocalResult::Ambiguous(x, y),
                _ => LocalResult::None,
            },
            _ => LocalResult::None,
        }
    }
}

impl TimeZone for Utc {
    fn offset_for(&self, _: Timestamp) -> Offset {
        Offset::UTC
    }
    fn offsets_for_local(&self, _: i64) -> (Option<Offset>, Option<Offset>) {
        (Some(Offset::UTC), Some(Offset::UTC))
    }
    fn is_utc(&self) -> bool {
        true
    }
}
impl TimeZone for FixedOffset {
    fn offset_for(&self, _: Timestamp) -> Offset {
        self.0
    }
    fn offsets_for_local(&self, _: i64) -> (Option<Offset>, Option<Offset>) {
        (Some(self.0), Some(self.0))
    }
}
#[cfg(feature = "std")]
impl TimeZone for Local {
    fn offset_for(&self, ts: Timestamp) -> Offset {
        crate::tz::local_offset(ts)
    }
    fn offsets_for_local(&self, local_secs: i64) -> (Option<Offset>, Option<Offset>) {
        crate::tz::local().offsets_for_local(local_secs)
    }
}

/// A date and a time of day with no zone.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct NaiveDateTime(crate::NaiveDateTime);

impl NaiveDateTime {
    /// Parses by a strptime-style format; see [`crate::NaiveDateTime::parse_from_str`].
    pub fn parse_from_str(s: &str, fmt: &str) -> Result<NaiveDateTime, ParseError> {
        crate::NaiveDateTime::parse_from_str(s, fmt).map(NaiveDateTime)
    }
    /// The date part.
    pub fn date(&self) -> NaiveDate {
        NaiveDate(self.0.date())
    }
    /// Reads this date and time as UTC.
    pub fn and_utc(&self) -> DateTime<Utc> {
        DateTime::from_parts(self.0.and_utc(), Utc)
    }
    /// Adds calendar months, keeping the time of day and clamping the day to
    /// the end of the target month.
    pub fn checked_add_months(self, months: Months) -> Option<NaiveDateTime> {
        self.0
            .checked_add_months(months.as_u32() as i64)
            .map(NaiveDateTime)
    }
    /// Subtracts calendar months, keeping the time of day and clamping the day
    /// to the end of the target month.
    pub fn checked_sub_months(self, months: Months) -> Option<NaiveDateTime> {
        self.0
            .checked_sub_months(months.as_u32() as i64)
            .map(NaiveDateTime)
    }
}

/// An instant in a time zone.
#[derive(Clone, Copy)]
pub struct DateTime<Tz: TimeZone> {
    z: Zoned,
    tz: Tz,
}

impl<Tz: TimeZone> DateTime<Tz> {
    /// `None` when the instant seen from the zone's offset would put the local
    /// date outside the supported years.
    fn try_from_parts(ts: Timestamp, tz: Tz) -> Option<DateTime<Tz>> {
        Some(DateTime {
            z: Zoned::checked_new(ts, tz.offset_for(ts))?,
            tz,
        })
    }

    /// Panics where [`try_from_parts`](Self::try_from_parts) is `None`.
    fn from_parts(ts: Timestamp, tz: Tz) -> DateTime<Tz> {
        DateTime::try_from_parts(ts, tz).expect("instant is out of range for the zone's offset")
    }

    /// Whole seconds since the epoch.
    pub fn timestamp(&self) -> i64 {
        self.z.timestamp().as_secs()
    }
    /// Milliseconds since the epoch.
    pub fn timestamp_millis(&self) -> i64 {
        self.z.timestamp().as_millis()
    }
    /// Microseconds since the epoch.
    pub fn timestamp_micros(&self) -> i64 {
        self.z.timestamp().as_micros()
    }
    /// Nanoseconds since the epoch; `None` outside roughly 1677..2262.
    pub fn timestamp_nanos_opt(&self) -> Option<i64> {
        self.z.timestamp().as_nanos_opt()
    }
    /// Nanoseconds within the second.
    pub fn timestamp_subsec_nanos(&self) -> u32 {
        self.z.timestamp().subsec_nanos()
    }
    /// Microseconds within the second.
    pub fn timestamp_subsec_micros(&self) -> u32 {
        self.z.timestamp().subsec_nanos() / 1000
    }
    /// Milliseconds within the second.
    pub fn timestamp_subsec_millis(&self) -> u32 {
        self.z.timestamp().subsec_nanos() / 1_000_000
    }

    /// The offset in force at this instant.
    pub fn offset(&self) -> FixedOffset {
        FixedOffset(self.z.offset())
    }
    /// The zone.
    pub fn timezone(&self) -> Tz {
        self.tz.clone()
    }
    /// The same instant in another zone.
    ///
    /// # Panics
    ///
    /// Panics when the zone's offset puts the local date outside the
    /// supported years, which only happens within a day of the range ends.
    pub fn with_timezone<Tz2: TimeZone>(&self, tz: &Tz2) -> DateTime<Tz2> {
        DateTime::from_parts(self.z.timestamp(), tz.clone())
    }
    /// The same instant in UTC.
    pub fn to_utc(&self) -> DateTime<Utc> {
        DateTime::from_parts(self.z.timestamp(), Utc)
    }
    /// The local calendar date.
    pub fn date_naive(&self) -> NaiveDate {
        NaiveDate(self.z.date())
    }
    /// The instant, as a kaal [`Timestamp`].
    pub fn into_timestamp(self) -> Timestamp {
        self.z.timestamp()
    }

    /// RFC 3339 with `+HH:MM` always (never `Z`).
    pub fn to_rfc3339(&self) -> String {
        self.z.to_rfc3339()
    }
    /// RFC 2822 in this zone's offset; panics outside years 0 to 9999, as
    /// chrono's formatter does.
    pub fn to_rfc2822(&self) -> String {
        self.z.to_rfc2822()
    }
    /// RFC 3339 with an explicit fraction rule; `use_z` selects `Z` for a zero offset.
    pub fn to_rfc3339_opts(&self, secform: SecondsFormat, use_z: bool) -> String {
        self.z.to_rfc3339_opts(secform, use_z)
    }
    /// Formats with strftime patterns; formatting panics on an unsupported
    /// pattern when the result is displayed, as chrono does.
    pub fn format(&self, pattern: &str) -> DelayedFormat {
        DelayedFormat {
            kind: FormatKind::Zoned(
                self.z,
                if self.tz.is_utc() {
                    "UTC".to_string()
                } else {
                    self.z.offset().to_string()
                },
            ),
            pattern: pattern.to_string(),
        }
    }

    /// `self - rhs`.
    pub fn signed_duration_since<Tz2: TimeZone>(self, rhs: impl Borrow<DateTime<Tz2>>) -> Duration {
        self.z
            .timestamp()
            .signed_duration_since(rhs.borrow().z.timestamp())
    }
    /// Adds a span; `None` out of range.
    pub fn checked_add_signed(self, rhs: Duration) -> Option<DateTime<Tz>> {
        self.z
            .timestamp()
            .checked_add(rhs)
            .and_then(|ts| DateTime::try_from_parts(ts, self.tz))
    }
    /// Subtracts a span; `None` out of range.
    pub fn checked_sub_signed(self, rhs: Duration) -> Option<DateTime<Tz>> {
        self.z
            .timestamp()
            .checked_sub(rhs)
            .and_then(|ts| DateTime::try_from_parts(ts, self.tz))
    }
    /// Adds calendar months, keeping the local clock time and clamping the day
    /// to the end of the target month.
    ///
    /// `None` when the result is out of range, or when the local time at the
    /// resulting date does not exist or is ambiguous (a daylight-saving gap or
    /// fold), as in chrono.
    pub fn checked_add_months(self, months: Months) -> Option<DateTime<Tz>> {
        self.shift_months(months.as_u32() as i64)
    }
    /// Subtracts calendar months with the same rules as
    /// [`DateTime::checked_add_months`].
    pub fn checked_sub_months(self, months: Months) -> Option<DateTime<Tz>> {
        self.shift_months(-(months.as_u32() as i64))
    }
    /// Rounds the instant to the nearest multiple of `duration` counted from
    /// the Unix epoch, halves away from zero; `None` for a zero duration.
    pub fn duration_round(self, duration: Duration) -> Option<DateTime<Tz>> {
        self.z
            .timestamp()
            .duration_round(duration)
            .and_then(|ts| DateTime::try_from_parts(ts, self.tz))
    }

    /// Rounds the instant toward the epoch to a multiple of `duration`; `None`
    /// for a zero duration.
    pub fn duration_trunc(self, duration: Duration) -> Option<DateTime<Tz>> {
        self.z
            .timestamp()
            .duration_trunc(duration)
            .and_then(|ts| DateTime::try_from_parts(ts, self.tz))
    }

    fn shift_months(self, months: i64) -> Option<DateTime<Tz>> {
        let date = self.z.date().checked_add_months(months)?;
        let time = self.z.time();
        let local_secs = date.days_since_epoch() * 86_400 + time.secs_of_day() as i64;
        let tz = self.tz.clone();
        let make = move |off: crate::Offset| {
            crate::Zoned::from_civil(date, time, off)
                .and_then(|z| DateTime::try_from_parts(z.timestamp(), tz.clone()))
        };
        match self.tz.offsets_for_local(local_secs) {
            (Some(a), Some(b)) if a == b => make(a),
            _ => None,
        }
    }
}

impl DateTime<Utc> {
    /// 1970-01-01T00:00:00Z.
    pub const UNIX_EPOCH: DateTime<Utc> = DateTime {
        z: Zoned::new(Timestamp::UNIX_EPOCH, Offset::UTC),
        tz: Utc,
    };
    /// The earliest representable instant.
    pub const MIN_UTC: DateTime<Utc> = DateTime {
        z: Zoned::new(Timestamp::MIN, Offset::UTC),
        tz: Utc,
    };
    /// The latest representable instant.
    pub const MAX_UTC: DateTime<Utc> = DateTime {
        z: Zoned::new(Timestamp::MAX, Offset::UTC),
        tz: Utc,
    };

    /// `secs` and `nsecs` since the epoch; `None` out of range.
    pub fn from_timestamp(secs: i64, nsecs: u32) -> Option<DateTime<Utc>> {
        Timestamp::new(secs, nsecs).and_then(|ts| DateTime::try_from_parts(ts, Utc))
    }
    /// Milliseconds since the epoch.
    pub fn from_timestamp_millis(ms: i64) -> Option<DateTime<Utc>> {
        Timestamp::from_millis(ms).and_then(|ts| DateTime::try_from_parts(ts, Utc))
    }
    /// Microseconds since the epoch.
    pub fn from_timestamp_micros(us: i64) -> Option<DateTime<Utc>> {
        Timestamp::from_micros(us).and_then(|ts| DateTime::try_from_parts(ts, Utc))
    }
    /// Nanoseconds since the epoch.
    pub fn from_timestamp_nanos(ns: i64) -> DateTime<Utc> {
        DateTime::from_parts(Timestamp::from_nanos(ns), Utc)
    }
}

impl DateTime<FixedOffset> {
    /// Parses RFC 2822 as chrono's `DateTime::parse_from_rfc2822` does, except
    /// that a leap second (`:60`) is read as the first instant of the next second.
    pub fn parse_from_rfc2822(s: &str) -> Result<DateTime<FixedOffset>, ParseError> {
        crate::Zoned::parse_rfc2822(s).map(|z| DateTime {
            z,
            tz: FixedOffset(z.offset()),
        })
    }
    /// Parses RFC 3339 exactly as chrono's `DateTime::parse_from_rfc3339` does.
    pub fn parse_from_rfc3339(s: &str) -> Result<DateTime<FixedOffset>, ParseError> {
        Zoned::parse_rfc3339(s).map(|z| DateTime {
            z,
            tz: FixedOffset(z.offset()),
        })
    }
}

impl<Tz: TimeZone> Datelike for DateTime<Tz> {
    fn year(&self) -> i32 {
        self.z.date().year()
    }
    fn month(&self) -> u32 {
        self.z.date().month()
    }
    fn day(&self) -> u32 {
        self.z.date().day()
    }
    fn ordinal(&self) -> u32 {
        self.z.date().ordinal()
    }
    fn weekday(&self) -> Weekday {
        self.z.weekday()
    }
}
impl<Tz: TimeZone> Timelike for DateTime<Tz> {
    fn hour(&self) -> u32 {
        self.z.time().hour()
    }
    fn minute(&self) -> u32 {
        self.z.time().minute()
    }
    fn second(&self) -> u32 {
        self.z.time().second()
    }
    fn nanosecond(&self) -> u32 {
        self.z.time().nanosecond()
    }
}

impl<Tz: TimeZone, Tz2: TimeZone> PartialEq<DateTime<Tz2>> for DateTime<Tz> {
    fn eq(&self, other: &DateTime<Tz2>) -> bool {
        self.z == other.z
    }
}
impl<Tz: TimeZone> Eq for DateTime<Tz> {}
impl<Tz: TimeZone, Tz2: TimeZone> PartialOrd<DateTime<Tz2>> for DateTime<Tz> {
    fn partial_cmp(&self, other: &DateTime<Tz2>) -> Option<Ordering> {
        Some(self.z.cmp(&other.z))
    }
}
impl<Tz: TimeZone> Ord for DateTime<Tz> {
    fn cmp(&self, other: &DateTime<Tz>) -> Ordering {
        self.z.cmp(&other.z)
    }
}
impl<Tz: TimeZone> Hash for DateTime<Tz> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.z.hash(state)
    }
}

impl<Tz: TimeZone> Add<Duration> for DateTime<Tz> {
    type Output = DateTime<Tz>;
    fn add(self, rhs: Duration) -> DateTime<Tz> {
        self.checked_add_signed(rhs)
            .expect("`DateTime + Duration` overflowed")
    }
}
impl<Tz: TimeZone> Sub<Duration> for DateTime<Tz> {
    type Output = DateTime<Tz>;
    fn sub(self, rhs: Duration) -> DateTime<Tz> {
        self.checked_sub_signed(rhs)
            .expect("`DateTime - Duration` overflowed")
    }
}
impl<Tz: TimeZone> AddAssign<Duration> for DateTime<Tz> {
    fn add_assign(&mut self, rhs: Duration) {
        *self = self.clone() + rhs;
    }
}
impl<Tz: TimeZone> SubAssign<Duration> for DateTime<Tz> {
    fn sub_assign(&mut self, rhs: Duration) {
        *self = self.clone() - rhs;
    }
}
impl<Tz: TimeZone, Tz2: TimeZone> Sub<DateTime<Tz2>> for DateTime<Tz> {
    type Output = Duration;
    fn sub(self, rhs: DateTime<Tz2>) -> Duration {
        self.signed_duration_since(rhs)
    }
}
impl<Tz: TimeZone, Tz2: TimeZone> Sub<&DateTime<Tz2>> for DateTime<Tz> {
    type Output = Duration;
    fn sub(self, rhs: &DateTime<Tz2>) -> Duration {
        self.signed_duration_since(rhs)
    }
}

impl<Tz: TimeZone> fmt::Display for DateTime<Tz> {
    /// `2020-01-02 03:04:05.678 UTC`, `... +09:00` for other zones.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.z.date(), self.z.time())?;
        f.write_str(" ")?;
        if self.tz.is_utc() {
            f.write_str("UTC")
        } else {
            fmt::Display::fmt(&self.z.offset(), f)
        }
    }
}
impl<Tz: TimeZone> fmt::Debug for DateTime<Tz> {
    /// `2020-01-02T03:04:05.678Z`, `...+09:00` for other zones.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}T{}", self.z.date(), self.z.time())?;
        if self.tz.is_utc() {
            f.write_str("Z")
        } else {
            fmt::Display::fmt(&self.z.offset(), f)
        }
    }
}

impl From<Timestamp> for DateTime<Utc> {
    fn from(ts: Timestamp) -> DateTime<Utc> {
        DateTime::from_parts(ts, Utc)
    }
}
impl From<DateTime<Utc>> for Timestamp {
    fn from(dt: DateTime<Utc>) -> Timestamp {
        dt.z.timestamp()
    }
}
#[cfg(feature = "std")]
impl From<std::time::SystemTime> for DateTime<Utc> {
    fn from(t: std::time::SystemTime) -> DateTime<Utc> {
        DateTime::from_parts(Timestamp::from(t), Utc)
    }
}
#[cfg(feature = "std")]
impl From<std::time::SystemTime> for DateTime<Local> {
    fn from(t: std::time::SystemTime) -> DateTime<Local> {
        DateTime::from_parts(Timestamp::from(t), Local)
    }
}
#[cfg(feature = "std")]
impl<Tz: TimeZone> From<DateTime<Tz>> for std::time::SystemTime {
    fn from(dt: DateTime<Tz>) -> std::time::SystemTime {
        let nanos = dt.z.timestamp().total_nanos();
        if nanos >= 0 {
            std::time::UNIX_EPOCH
                + std::time::Duration::new(
                    (nanos / 1_000_000_000) as u64,
                    (nanos % 1_000_000_000) as u32,
                )
        } else {
            let n = -nanos;
            std::time::UNIX_EPOCH
                - std::time::Duration::new((n / 1_000_000_000) as u64, (n % 1_000_000_000) as u32)
        }
    }
}
impl From<DateTime<FixedOffset>> for DateTime<Utc> {
    fn from(dt: DateTime<FixedOffset>) -> DateTime<Utc> {
        dt.to_utc()
    }
}
impl From<DateTime<Utc>> for DateTime<FixedOffset> {
    fn from(dt: DateTime<Utc>) -> DateTime<FixedOffset> {
        dt.with_timezone(&FixedOffset(Offset::UTC))
    }
}
#[cfg(feature = "std")]
impl From<DateTime<Utc>> for DateTime<Local> {
    fn from(dt: DateTime<Utc>) -> DateTime<Local> {
        dt.with_timezone(&Local)
    }
}
#[cfg(feature = "std")]
impl From<DateTime<Local>> for DateTime<Utc> {
    fn from(dt: DateTime<Local>) -> DateTime<Utc> {
        dt.to_utc()
    }
}

impl FromStr for DateTime<FixedOffset> {
    type Err = ParseError;
    /// The relaxed grammar chrono's `FromStr` accepts (see [`Zoned`]'s `FromStr`).
    fn from_str(s: &str) -> Result<DateTime<FixedOffset>, ParseError> {
        s.parse::<Zoned>().map(|z| DateTime {
            z,
            tz: FixedOffset(z.offset()),
        })
    }
}
impl FromStr for DateTime<Utc> {
    type Err = ParseError;
    fn from_str(s: &str) -> Result<DateTime<Utc>, ParseError> {
        s.parse::<DateTime<FixedOffset>>().map(|dt| dt.to_utc())
    }
}
#[cfg(feature = "std")]
impl FromStr for DateTime<Local> {
    type Err = ParseError;
    fn from_str(s: &str) -> Result<DateTime<Local>, ParseError> {
        s.parse::<DateTime<FixedOffset>>()
            .map(|dt| dt.with_timezone(&Local))
    }
}

#[cfg(feature = "serde")]
impl<Tz: TimeZone> ::serde::Serialize for DateTime<Tz> {
    fn serialize<S: ::serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        struct Rfc3339<'a>(&'a Zoned);
        impl fmt::Display for Rfc3339<'_> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.write_rfc3339(f, SecondsFormat::AutoSi, true)
            }
        }
        s.collect_str(&Rfc3339(&self.z))
    }
}
#[cfg(feature = "serde")]
impl<'de> ::serde::Deserialize<'de> for DateTime<FixedOffset> {
    fn deserialize<D: ::serde::Deserializer<'de>>(d: D) -> Result<DateTime<FixedOffset>, D::Error> {
        Zoned::deserialize(d).map(|z| DateTime {
            z,
            tz: FixedOffset(z.offset()),
        })
    }
}
#[cfg(feature = "serde")]
impl<'de> ::serde::Deserialize<'de> for DateTime<Utc> {
    fn deserialize<D: ::serde::Deserializer<'de>>(d: D) -> Result<DateTime<Utc>, D::Error> {
        Timestamp::deserialize(d).and_then(|ts| {
            DateTime::try_from_parts(ts, Utc).ok_or_else(|| {
                <D::Error as ::serde::de::Error>::custom(
                    "instant is out of range for the zone's offset",
                )
            })
        })
    }
}
#[cfg(all(feature = "serde", feature = "std"))]
impl<'de> ::serde::Deserialize<'de> for DateTime<Local> {
    fn deserialize<D: ::serde::Deserializer<'de>>(d: D) -> Result<DateTime<Local>, D::Error> {
        Timestamp::deserialize(d).and_then(|ts| {
            DateTime::try_from_parts(ts, Local).ok_or_else(|| {
                <D::Error as ::serde::de::Error>::custom(
                    "instant is out of range for the zone's offset",
                )
            })
        })
    }
}
#[cfg(feature = "serde")]
impl crate::serde::UnixTime for DateTime<Utc> {
    fn from_unix_parts(secs: i64, nanos: u32) -> Option<Self> {
        DateTime::from_timestamp(secs, nanos)
    }
    fn from_unix_millis(ms: i64) -> Option<Self> {
        DateTime::from_timestamp_millis(ms)
    }
    fn from_unix_micros(us: i64) -> Option<Self> {
        DateTime::from_timestamp_micros(us)
    }
    fn from_unix_nanos(ns: i64) -> Option<Self> {
        Some(DateTime::from_timestamp_nanos(ns))
    }
    fn unix_secs(&self) -> i64 {
        self.timestamp()
    }
    fn unix_millis(&self) -> i64 {
        self.timestamp_millis()
    }
    fn unix_micros(&self) -> i64 {
        self.timestamp_micros()
    }
    fn unix_nanos_opt(&self) -> Option<i64> {
        self.timestamp_nanos_opt()
    }
}
enum FormatKind {
    Zoned(Zoned, String),
    Date(Date),
}

/// A value plus a strftime pattern, formatted when displayed. Displaying an
/// unsupported pattern returns `fmt::Error` (so `to_string` panics), as in chrono.
pub struct DelayedFormat {
    kind: FormatKind,
    pattern: String,
}

impl fmt::Display for DelayedFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut out = String::new();
        match &self.kind {
            FormatKind::Zoned(z, name) => z.write_format(&mut out, &self.pattern, Some(name))?,
            FormatKind::Date(d) => crate::format::write(
                &mut out,
                &crate::format::Fields {
                    date: Some(*d),
                    ..Default::default()
                },
                &self.pattern,
            )?,
        }
        f.pad(&out)
    }
}
impl fmt::Debug for DelayedFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}
