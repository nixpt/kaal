use crate::date::{Date, Time, Weekday};
use crate::error::{FormatError, ParseError};
use crate::format::{self, Fields};
use crate::heap::*;
use crate::rfc2822;
use crate::rfc3339::{self, SecondsFormat};
#[cfg(feature = "std")]
use crate::tz::TimeZoneData;
use crate::{Offset, Span, Timestamp};
use core::cmp::Ordering;
use core::fmt;
use core::hash::{Hash, Hasher};
use core::str::FromStr;

/// An instant together with the fixed offset it is displayed in.
///
/// Equality, ordering and hashing look at the instant only, so `12:00+01:00`
/// equals `11:00Z`.
#[derive(Clone, Copy)]
pub struct Zoned {
    ts: Timestamp,
    off: Offset,
}

impl Zoned {
    /// The instant `ts` seen from `off`.
    pub const fn new(ts: Timestamp, off: Offset) -> Zoned {
        Zoned { ts, off }
    }

    /// The civil date and time in `off` converted to an instant; `None` out of range.
    pub fn from_civil(date: Date, time: Time, off: Offset) -> Option<Zoned> {
        let local = date.days_since_epoch() as i128 * 86_400 + time.secs_of_day() as i128;
        let total = (local - off.as_secs() as i128) * 1_000_000_000 + time.nanosecond() as i128;
        Some(Zoned::new(Timestamp::from_total_nanos(total)?, off))
    }

    /// The instant.
    pub const fn timestamp(&self) -> Timestamp {
        self.ts
    }
    /// The offset.
    pub const fn offset(&self) -> Offset {
        self.off
    }
    /// The same instant in another offset.
    pub fn with_offset(&self, off: Offset) -> Zoned {
        Zoned::new(self.ts, off)
    }

    /// Adds whole calendar months in this offset, keeping the clock time and
    /// clamping the day to the last day of the target month; `None` when the
    /// result leaves the supported range.
    ///
    /// The offset is held fixed, so no daylight-saving transition is involved:
    /// the local clock reading keeps its time of day.
    pub fn checked_add_months(self, months: i64) -> Option<Zoned> {
        Zoned::from_civil(
            self.date().checked_add_months(months)?,
            self.time(),
            self.off,
        )
    }

    /// Subtracts whole calendar months with the same clamping; `None` when the
    /// result leaves the supported range.
    pub fn checked_sub_months(self, months: i64) -> Option<Zoned> {
        Zoned::from_civil(
            self.date().checked_sub_months(months)?,
            self.time(),
            self.off,
        )
    }

    /// Rounds the instant to the nearest multiple of `unit` counted from the
    /// Unix epoch, keeping the offset; `None` for a zero unit or out of range.
    pub fn duration_round(self, unit: Span) -> Option<Zoned> {
        Some(Zoned::new(self.ts.duration_round(unit)?, self.off))
    }

    /// Rounds the instant toward the epoch to a multiple of `unit`, keeping the
    /// offset; `None` for a zero unit.
    pub fn duration_trunc(self, unit: Span) -> Option<Zoned> {
        Some(Zoned::new(self.ts.duration_trunc(unit)?, self.off))
    }

    /// Rounds the local date to the nearest date on `weekday`, keeping the wall
    /// clock time and the offset; `None` out of range.
    ///
    /// The offset is fixed, so there is no gap or fold to resolve: the time of
    /// day, nanoseconds included, is simply kept.
    ///
    /// ```
    /// use kaal::{Weekday, Zoned};
    ///
    /// let z: Zoned = "2023-11-14T22:13:20+05:30".parse().unwrap();
    /// assert_eq!(z.round_to_weekday(Weekday::Thu).unwrap().to_rfc3339(), "2023-11-16T22:13:20+05:30");
    /// ```
    pub fn round_to_weekday(self, weekday: Weekday) -> Option<Zoned> {
        Zoned::from_civil(
            self.date().round_to_weekday(weekday)?,
            self.time(),
            self.off,
        )
    }

    /// Moves the local date back to the most recent date on or before `self`
    /// that falls on `weekday`, keeping the time of day and the offset; `None`
    /// when the instant leaves the range.
    ///
    /// ```
    /// use kaal::{Weekday, Zoned};
    ///
    /// let z: Zoned = "2023-11-14T22:13:20+05:30".parse().unwrap();
    /// assert_eq!(z.trunc_to_weekday(Weekday::Mon).unwrap().to_rfc3339(), "2023-11-13T22:13:20+05:30");
    /// ```
    pub fn trunc_to_weekday(self, weekday: Weekday) -> Option<Zoned> {
        Zoned::from_civil(
            self.date().trunc_to_weekday(weekday)?,
            self.time(),
            self.off,
        )
    }

    /// Rounds the local date to the nearest first day of a month, keeping the
    /// time of day and the offset; `None` when the instant leaves the range.
    ///
    /// ```
    /// use kaal::Zoned;
    ///
    /// let z: Zoned = "2023-11-20T22:13:20+05:30".parse().unwrap();
    /// assert_eq!(z.round_to_month().unwrap().to_rfc3339(), "2023-12-01T22:13:20+05:30");
    /// ```
    pub fn round_to_month(self) -> Option<Zoned> {
        Zoned::from_civil(self.date().round_to_month()?, self.time(), self.off)
    }

    /// Sets the local date to the first day of its month, keeping the time of
    /// day and the offset; `None` when the fixed offset pushes the instant out
    /// of the range.
    ///
    /// ```
    /// use kaal::Zoned;
    ///
    /// let z: Zoned = "2023-11-14T22:13:20+05:30".parse().unwrap();
    /// assert_eq!(z.trunc_to_month().unwrap().to_rfc3339(), "2023-11-01T22:13:20+05:30");
    /// ```
    pub fn trunc_to_month(self) -> Option<Zoned> {
        Zoned::from_civil(self.date().trunc_to_month(), self.time(), self.off)
    }

    /// Rounds the local date to the nearest date on `weekday` using `tz`'s
    /// rules, keeping the wall clock time; `None` when the target local time
    /// falls in a DST gap or a repeated hour, or leaves the range.
    ///
    /// Unlike the fixed-offset methods, the resulting offset is whatever `tz`
    /// says for the new date, so a rounding that crosses a transition changes
    /// the offset with it.
    ///
    /// ```
    /// use kaal::{tz::TimeZoneData, Weekday, Zoned};
    ///
    /// let ny = TimeZoneData::from_posix("EST5EDT,M3.2.0,M11.1.0").unwrap();
    /// let z: Zoned = "2024-03-20T12:00:00-04:00".parse().unwrap();
    /// assert_eq!(
    ///     z.round_to_weekday_in_zone(&ny, Weekday::Sun).unwrap().to_rfc3339(),
    ///     "2024-03-17T12:00:00-04:00"
    /// );
    /// ```
    #[cfg(feature = "std")]
    pub fn round_to_weekday_in_zone(self, tz: &TimeZoneData, weekday: Weekday) -> Option<Zoned> {
        self.resolved_in_zone(tz, self.date().round_to_weekday(weekday)?)
    }

    /// Moves the local date back to the most recent date on or before `self`
    /// that falls on `weekday` using `tz`'s rules, keeping the wall clock time;
    /// `None` when that local time falls in a DST gap or a repeated hour.
    ///
    /// ```
    /// use kaal::{tz::TimeZoneData, Weekday, Zoned};
    ///
    /// let ny = TimeZoneData::from_posix("EST5EDT,M3.2.0,M11.1.0").unwrap();
    /// let z: Zoned = "2024-03-20T12:00:00-04:00".parse().unwrap();
    /// assert_eq!(
    ///     z.trunc_to_weekday_in_zone(&ny, Weekday::Sun).unwrap().to_rfc3339(),
    ///     "2024-03-17T12:00:00-04:00"
    /// );
    /// ```
    #[cfg(feature = "std")]
    pub fn trunc_to_weekday_in_zone(self, tz: &TimeZoneData, weekday: Weekday) -> Option<Zoned> {
        self.resolved_in_zone(tz, self.date().trunc_to_weekday(weekday)?)
    }

    /// Rounds the local date to the nearest first day of a month using `tz`'s
    /// rules, keeping the wall clock time; `None` when that local time falls in
    /// a DST gap or a repeated hour, or leaves the range.
    ///
    /// The offset follows the zone, so rounding from March into April in a
    /// northern zone returns the summer offset.
    ///
    /// ```
    /// use kaal::{tz::TimeZoneData, Zoned};
    ///
    /// let ny = TimeZoneData::from_posix("EST5EDT,M3.2.0,M11.1.0").unwrap();
    /// let z: Zoned = "2024-03-20T12:00:00-04:00".parse().unwrap();
    /// assert_eq!(
    ///     z.round_to_month_in_zone(&ny).unwrap().to_rfc3339(),
    ///     "2024-04-01T12:00:00-04:00"
    /// );
    /// ```
    #[cfg(feature = "std")]
    pub fn round_to_month_in_zone(self, tz: &TimeZoneData) -> Option<Zoned> {
        self.resolved_in_zone(tz, self.date().round_to_month()?)
    }

    /// Sets the local date to the first day of its month using `tz`'s rules,
    /// keeping the wall clock time; `None` when that local time falls in a DST
    /// gap or a repeated hour.
    ///
    /// ```
    /// use kaal::{tz::TimeZoneData, Zoned};
    ///
    /// let ny = TimeZoneData::from_posix("EST5EDT,M3.2.0,M11.1.0").unwrap();
    /// let z: Zoned = "2024-03-20T12:00:00-04:00".parse().unwrap();
    /// assert_eq!(
    ///     z.trunc_to_month_in_zone(&ny).unwrap().to_rfc3339(),
    ///     "2024-03-01T12:00:00-05:00"
    /// );
    /// ```
    #[cfg(feature = "std")]
    pub fn trunc_to_month_in_zone(self, tz: &TimeZoneData) -> Option<Zoned> {
        self.resolved_in_zone(tz, self.date().trunc_to_month())
    }

    /// Resolves `date` at this zoned value's wall clock time through `tz`.
    ///
    /// Only a single valid offset is accepted: a gap or a fold has no unique
    /// instant to return, so the caller gets `None` instead of a guess.
    #[cfg(feature = "std")]
    fn resolved_in_zone(self, tz: &TimeZoneData, date: Date) -> Option<Zoned> {
        let time = self.time();
        let local = date
            .days_since_epoch()
            .checked_mul(86_400)?
            .checked_add(time.secs_of_day() as i64)?;
        match tz.offsets_for_local(local) {
            (Some(a), Some(b)) if a == b => Zoned::from_civil(date, time, a),
            _ => None,
        }
    }

    fn local_parts(&self) -> (i64, u32) {
        let local = self.ts.as_secs() + self.off.as_secs() as i64;
        (local.div_euclid(86_400), local.rem_euclid(86_400) as u32)
    }

    /// The civil date in this offset.
    pub fn date(&self) -> Date {
        let (days, _) = self.local_parts();
        let (y, m, d) = crate::civil::civil_from_days(days);
        Date::from_civil_unchecked(y, m, d)
    }
    /// The civil time of day in this offset.
    pub fn time(&self) -> Time {
        let (_, sod) = self.local_parts();
        Time::from_secs_of_day(sod, self.ts.subsec_nanos())
    }
    /// The day of the week in this offset.
    pub fn weekday(&self) -> Weekday {
        let (days, _) = self.local_parts();
        Weekday::from_monday0(days + 3)
    }

    /// RFC 3339 with `+HH:MM` always (never `Z`), like chrono's `to_rfc3339()`.
    pub fn to_rfc3339(&self) -> String {
        self.to_rfc3339_opts(SecondsFormat::AutoSi, false)
    }
    /// RFC 3339 with an explicit fraction rule; `use_z` selects `Z` for a zero offset.
    pub fn to_rfc3339_opts(&self, fmt: SecondsFormat, use_z: bool) -> String {
        let mut s = String::with_capacity(35);
        let _ = rfc3339::write(&mut s, self, fmt, use_z);
        s
    }
    pub(crate) fn write_rfc3339(
        &self,
        w: &mut dyn fmt::Write,
        fmt: SecondsFormat,
        use_z: bool,
    ) -> fmt::Result {
        rfc3339::write(w, self, fmt, use_z)
    }

    /// Formats as RFC 2822 (`Tue, 14 Nov 2023 22:13:20 +0000`), the form
    /// chrono's `to_rfc2822` prints.
    ///
    /// Panics outside years 0 to 9999, where chrono panics too.
    pub fn to_rfc2822(&self) -> String {
        let mut s = String::with_capacity(31);
        let _ = rfc2822::write(&mut s, self);
        s
    }

    /// Parses RFC 2822 as chrono's `DateTime::parse_from_rfc2822` does, with
    /// the same accepted inputs and error kinds: obsolete zone names, nested
    /// comments and short years included. The one difference is a leap second
    /// (`:60`), read as the first instant of the next second.
    pub fn parse_rfc2822(s: &str) -> Result<Zoned, ParseError> {
        rfc2822::parse(s)
    }

    /// Parses strict RFC 3339 exactly as chrono's `DateTime::parse_from_rfc3339` does:
    /// four-digit year, `T`/`t`/space separator, `Z` or `+HH:MM`.
    pub fn parse_rfc3339(s: &str) -> Result<Zoned, ParseError> {
        rfc3339::parse(s)
    }

    /// Formats with strftime patterns; `%Z` prints the offset (`+09:00`).
    pub fn format(&self, pattern: &str) -> Result<String, FormatError> {
        self.format_named(pattern, None)
    }

    pub(crate) fn format_named(
        &self,
        pattern: &str,
        zone_name: Option<&str>,
    ) -> Result<String, FormatError> {
        let mut out = String::new();
        self.write_format(&mut out, pattern, zone_name)
            .map_err(|_| FormatError)?;
        Ok(out)
    }

    pub(crate) fn write_format(
        &self,
        w: &mut dyn fmt::Write,
        pattern: &str,
        zone_name: Option<&str>,
    ) -> fmt::Result {
        let name = match zone_name {
            Some(n) => n.to_string(),
            None => self.off.to_string(),
        };
        format::write(
            w,
            &Fields {
                date: Some(self.date()),
                time: Some(self.time()),
                off: Some(self.off),
                name: Some(name),
                unix: Some(self.ts.as_secs()),
            },
            pattern,
        )
    }
}

impl PartialEq for Zoned {
    fn eq(&self, other: &Zoned) -> bool {
        self.ts == other.ts
    }
}
impl Eq for Zoned {}
impl PartialOrd for Zoned {
    fn partial_cmp(&self, other: &Zoned) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Zoned {
    fn cmp(&self, other: &Zoned) -> Ordering {
        self.ts.cmp(&other.ts)
    }
}
impl Hash for Zoned {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.ts.hash(state)
    }
}

impl fmt::Display for Zoned {
    /// RFC 3339 with `Z` for a zero offset.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        rfc3339::write(f, self, SecondsFormat::AutoSi, true)
    }
}
impl fmt::Debug for Zoned {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}
impl FromStr for Zoned {
    type Err = ParseError;
    /// The relaxed grammar of chrono's `FromStr for DateTime`: unpadded fields,
    /// spaces between components, signed years outside 0..=9999, `UTC`, offsets
    /// without a colon. Use [`Zoned::parse_rfc3339`] for the strict form.
    fn from_str(s: &str) -> Result<Zoned, ParseError> {
        rfc3339::parse_relaxed(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "std")]
    #[test]
    fn zone_aware_calendar_rounding() {
        use crate::tz::TimeZoneData;
        let ny = TimeZoneData::from_posix("EST5EDT,M3.2.0,M11.1.0").unwrap();

        // Rounding across a transition takes the offset of the target date.
        let march: Zoned = "2024-03-20T12:00:00-04:00".parse().unwrap();
        assert_eq!(
            march.trunc_to_month_in_zone(&ny).unwrap().to_rfc3339(),
            "2024-03-01T12:00:00-05:00"
        );
        assert_eq!(
            march.round_to_month_in_zone(&ny).unwrap().to_rfc3339(),
            "2024-04-01T12:00:00-04:00"
        );
        assert_eq!(
            march
                .round_to_weekday_in_zone(&ny, Weekday::Sun)
                .unwrap()
                .to_rfc3339(),
            "2024-03-17T12:00:00-04:00"
        );

        // 2024-03-10 02:30 does not exist in New York; 02:30 on 2024-11-03
        // happens twice. Both are refused rather than guessed.
        let gap: Zoned = "2024-03-08T02:30:00-05:00".parse().unwrap();
        assert_eq!(gap.round_to_weekday_in_zone(&ny, Weekday::Sun), None);
        let fold: Zoned = "2024-11-01T01:30:00-04:00".parse().unwrap();
        assert_eq!(fold.round_to_weekday_in_zone(&ny, Weekday::Sun), None);

        // The same transition at a unique time of day resolves normally.
        let after: Zoned = "2024-11-04T03:30:00-05:00".parse().unwrap();
        assert_eq!(
            after
                .trunc_to_weekday_in_zone(&ny, Weekday::Sun)
                .unwrap()
                .to_rfc3339(),
            "2024-11-03T03:30:00-05:00"
        );
    }

    fn rand64(state: &mut u64) -> u64 {
        *state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        *state
    }

    #[test]
    fn calendar_boundary_invariants_keep_offset() {
        let mut state = 0x00DD_BA11_CAFE_D00D_u64;
        for _ in 0..10_000 {
            let days = (rand64(&mut state) as i64).rem_euclid(200_001) - 100_000;
            let date = Date::from_days_since_epoch(days).unwrap();
            let time = Time::from_secs_of_day(
                (rand64(&mut state) % 86_400) as u32,
                (rand64(&mut state) % 1_000_000_000) as u32,
            );
            let secs = (rand64(&mut state) % 172_799) as i32 - 86_399;
            let off = Offset::east(secs).unwrap();
            let Some(z) = Zoned::from_civil(date, time, off) else {
                continue;
            };
            let target = Weekday::from_monday0((rand64(&mut state) % 7) as i64);

            let truncated = z.trunc_to_month().unwrap();
            assert_eq!(truncated.off, off);
            assert_eq!(truncated.date(), date.trunc_to_month());
            assert_eq!(truncated.time(), time);

            if let Some(r) = z.round_to_month() {
                assert_eq!(r.off, off);
                assert_eq!(r.date(), date.round_to_month().unwrap());
                assert_eq!(r.time(), time);
            }
            if let Some(r) = z.round_to_weekday(target) {
                assert_eq!(r.off, off);
                assert_eq!(r.date(), date.round_to_weekday(target).unwrap());
                assert_eq!(r.time(), time);
            }
            if let Some(r) = z.trunc_to_weekday(target) {
                assert_eq!(r.off, off);
                assert_eq!(r.date(), date.trunc_to_weekday(target).unwrap());
                assert_eq!(r.time(), time);
            }
        }
    }

    #[test]
    fn civil_fields() {
        let ts = Timestamp::new(1_700_000_000, 5).unwrap();
        let z = ts.to_zoned(Offset::east(9 * 3600).unwrap());
        assert_eq!(z.date(), Date::from_ymd(2023, 11, 15).unwrap());
        assert_eq!(
            (z.time().hour(), z.time().minute(), z.time().second()),
            (7, 13, 20)
        );
        assert_eq!(z.weekday(), Weekday::Wed);
        assert_eq!(z.to_rfc3339(), "2023-11-15T07:13:20.000000005+09:00");
    }

    #[test]
    fn eq_ignores_offset() {
        let a: Zoned = "2020-01-01T12:00:00+01:00".parse().unwrap();
        let b: Zoned = "2020-01-01T11:00:00Z".parse().unwrap();
        assert_eq!(a, b);
        assert_ne!(a.offset(), b.offset());
    }

    #[test]
    fn months_keep_local_time() {
        let z: Zoned = "2020-01-31T23:30:00+01:00".parse().unwrap();
        assert_eq!(
            z.checked_add_months(1).unwrap().to_rfc3339(),
            "2020-02-29T23:30:00+01:00"
        );
        assert_eq!(
            z.checked_sub_months(1).unwrap().to_rfc3339(),
            "2019-12-31T23:30:00+01:00"
        );
    }

    #[test]
    fn calendar_rounding_keeps_wall_time_and_offset() {
        let z: Zoned = "2023-11-14T22:13:20.750+05:30".parse().unwrap();
        assert_eq!(
            z.round_to_weekday(Weekday::Thu).unwrap().to_rfc3339(),
            "2023-11-16T22:13:20.750+05:30"
        );
        assert_eq!(
            z.trunc_to_weekday(Weekday::Mon).unwrap().to_rfc3339(),
            "2023-11-13T22:13:20.750+05:30"
        );
        assert_eq!(
            z.trunc_to_month().unwrap().to_rfc3339(),
            "2023-11-01T22:13:20.750+05:30"
        );
        let late: Zoned = "2023-11-20T22:13:20.750+05:30".parse().unwrap();
        assert_eq!(
            late.round_to_month().unwrap().to_rfc3339(),
            "2023-12-01T22:13:20.750+05:30"
        );
    }

    #[test]
    fn rounding_keeps_the_offset() {
        let z: Zoned = "2023-11-14T22:13:20.750+05:30".parse().unwrap();
        assert_eq!(
            z.duration_round(Span::seconds(1)).unwrap().to_rfc3339(),
            "2023-11-14T22:13:21+05:30"
        );
        assert_eq!(
            z.duration_trunc(Span::minutes(1)).unwrap().to_rfc3339(),
            "2023-11-14T22:13:00+05:30"
        );
        assert_eq!(z.duration_round(Span::ZERO), None);
    }

    #[test]
    fn from_civil_roundtrip() {
        let off = Offset::west(5 * 3600).unwrap();
        let z = Zoned::from_civil(
            Date::from_ymd(1969, 7, 20).unwrap(),
            Time::from_hms_nano(15, 17, 40, 0).unwrap(),
            off,
        )
        .unwrap();
        assert_eq!(z.timestamp().as_secs(), -14_182_940);
        assert_eq!(z.to_rfc3339(), "1969-07-20T15:17:40-05:00");
    }
}
