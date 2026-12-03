use crate::error::ParseError;
use crate::{Date, Span, Time, Timestamp, Weekday};

/// A calendar date and a time of day with no zone.
///
/// There is no leap second: parsing `23:59:60` yields the first instant of the
/// following second (chrono keeps a nanosecond field above 10⁹ instead). On
/// the last second of the last supported day that carry is out of range and
/// parsing fails, where chrono accepts it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct NaiveDateTime {
    date: Date,
    time: Time,
}

impl NaiveDateTime {
    /// Combines a date and a time of day.
    pub const fn new(date: Date, time: Time) -> NaiveDateTime {
        NaiveDateTime { date, time }
    }

    /// The date part.
    pub const fn date(&self) -> Date {
        self.date
    }

    /// The time-of-day part.
    pub const fn time(&self) -> Time {
        self.time
    }

    /// Adds whole calendar months to the date, keeping the time of day and
    /// clamping the day to the last day of the target month; `None` when the
    /// result leaves the supported years.
    pub fn checked_add_months(self, months: i64) -> Option<NaiveDateTime> {
        Some(NaiveDateTime {
            date: self.date.checked_add_months(months)?,
            time: self.time,
        })
    }

    /// Subtracts whole calendar months with the same clamping; `None` when the
    /// result leaves the supported years.
    pub fn checked_sub_months(self, months: i64) -> Option<NaiveDateTime> {
        Some(NaiveDateTime {
            date: self.date.checked_sub_months(months)?,
            time: self.time,
        })
    }

    /// Reads this date and time as UTC.
    pub fn and_utc(&self) -> Timestamp {
        let t = self.time;
        let sod = t.hour() as i64 * 3600 + t.minute() as i64 * 60 + t.second() as i64;
        let secs = self.date.days_since_epoch() * 86_400 + sod;
        // Date and Timestamp share the same range, so this always fits.
        Timestamp::new(secs, t.nanosecond()).unwrap_or(Timestamp::MAX)
    }

    /// Adds `span` to the civil value, read as UTC; `None` when the result
    /// leaves the supported range.
    ///
    /// ```
    /// use kaal::{Date, NaiveDateTime, Span, Time};
    ///
    /// let dt = NaiveDateTime::new(
    ///     Date::from_ymd(2024, 12, 31).unwrap(),
    ///     Time::from_hms_nano(23, 0, 0, 0).unwrap(),
    /// );
    /// let expected = NaiveDateTime::new(
    ///     Date::from_ymd(2025, 1, 1).unwrap(),
    ///     Time::from_hms_nano(1, 0, 0, 0).unwrap(),
    /// );
    /// assert_eq!(dt.checked_add(Span::hours(2)), Some(expected));
    /// ```
    pub fn checked_add(self, span: Span) -> Option<NaiveDateTime> {
        Some(self.and_utc().checked_add(span)?.to_naive_utc())
    }

    /// Subtracts `span` from the civil value, read as UTC; `None` when the
    /// result leaves the supported range.
    pub fn checked_sub(self, span: Span) -> Option<NaiveDateTime> {
        Some(self.and_utc().checked_sub(span)?.to_naive_utc())
    }

    /// The signed length from `other` to `self`, reading both as UTC.
    ///
    /// The result is a fixed length, so it has no daylight-saving adjustment.
    ///
    /// ```
    /// use kaal::{Date, NaiveDateTime, Span, Time};
    ///
    /// let a = NaiveDateTime::new(
    ///     Date::from_ymd(2024, 3, 1).unwrap(),
    ///     Time::from_hms_nano(0, 0, 0, 0).unwrap(),
    /// );
    /// let b = NaiveDateTime::new(
    ///     Date::from_ymd(2024, 2, 29).unwrap(),
    ///     Time::from_hms_nano(12, 0, 0, 0).unwrap(),
    /// );
    /// assert_eq!(a.signed_duration_since(b), Span::hours(12));
    /// assert_eq!(b.signed_duration_since(a), Span::hours(-12));
    /// ```
    pub fn signed_duration_since(self, other: NaiveDateTime) -> Span {
        self.and_utc().signed_duration_since(other.and_utc())
    }

    /// Rounds this date and time, read as UTC, to the nearest multiple of
    /// `unit` counted from the Unix epoch, halves away from zero; `None` for a
    /// zero unit or a result outside the supported range.
    ///
    /// ```
    /// use kaal::{Date, NaiveDateTime, Span, Time};
    ///
    /// let dt = NaiveDateTime::new(
    ///     Date::from_ymd(2023, 11, 14).unwrap(),
    ///     Time::from_hms_nano(22, 13, 20, 750_000_000).unwrap(),
    /// );
    /// assert_eq!(dt.duration_round(Span::seconds(1)).unwrap().time().to_string(), "22:13:21");
    /// ```
    pub fn duration_round(self, unit: Span) -> Option<NaiveDateTime> {
        from_timestamp(self.and_utc().duration_round(unit)?)
    }

    /// Rounds this date and time, read as UTC, toward the epoch to a multiple
    /// of `unit`; `None` for a zero unit.
    ///
    /// ```
    /// use kaal::{Date, NaiveDateTime, Span, Time};
    ///
    /// let dt = NaiveDateTime::new(
    ///     Date::from_ymd(2023, 11, 14).unwrap(),
    ///     Time::from_hms_nano(22, 13, 20, 750_000_000).unwrap(),
    /// );
    /// assert_eq!(dt.duration_trunc(Span::minutes(1)).unwrap().time().to_string(), "22:13:00");
    /// ```
    pub fn duration_trunc(self, unit: Span) -> Option<NaiveDateTime> {
        from_timestamp(self.and_utc().duration_trunc(unit)?)
    }

    /// Rounds the date to the nearest date on `weekday`, keeping the time of
    /// day; `None` when the result leaves the supported years.
    ///
    /// The clock time, nanoseconds included, is never changed: only the date
    /// moves.
    ///
    /// ```
    /// use kaal::{Date, NaiveDateTime, Time, Weekday};
    ///
    /// let dt = NaiveDateTime::new(
    ///     Date::from_ymd(2023, 11, 14).unwrap(),
    ///     Time::from_hms_nano(22, 13, 20, 0).unwrap(),
    /// );
    /// assert_eq!(dt.round_to_weekday(Weekday::Thu).unwrap().date().to_string(), "2023-11-16");
    /// ```
    pub fn round_to_weekday(self, weekday: Weekday) -> Option<NaiveDateTime> {
        Some(NaiveDateTime::new(
            self.date.round_to_weekday(weekday)?,
            self.time,
        ))
    }

    /// Moves to the most recent date on or before `self` that falls on
    /// `weekday`, keeping the time of day; `None` when the result leaves the
    /// supported years.
    ///
    /// ```
    /// use kaal::{Date, NaiveDateTime, Time, Weekday};
    ///
    /// let dt = NaiveDateTime::new(
    ///     Date::from_ymd(2023, 11, 14).unwrap(),
    ///     Time::from_hms_nano(22, 13, 20, 0).unwrap(),
    /// );
    /// assert_eq!(dt.trunc_to_weekday(Weekday::Mon).unwrap().date().to_string(), "2023-11-13");
    /// ```
    pub fn trunc_to_weekday(self, weekday: Weekday) -> Option<NaiveDateTime> {
        Some(NaiveDateTime::new(
            self.date.trunc_to_weekday(weekday)?,
            self.time,
        ))
    }

    /// Rounds the date to the nearest first day of a month, keeping the time of
    /// day; `None` when the next month leaves the supported years.
    ///
    /// ```
    /// use kaal::{Date, NaiveDateTime, Time};
    ///
    /// let dt = NaiveDateTime::new(
    ///     Date::from_ymd(2023, 11, 20).unwrap(),
    ///     Time::from_hms_nano(22, 13, 20, 0).unwrap(),
    /// );
    /// assert_eq!(dt.round_to_month().unwrap().date().to_string(), "2023-12-01");
    /// ```
    pub fn round_to_month(self) -> Option<NaiveDateTime> {
        Some(NaiveDateTime::new(self.date.round_to_month()?, self.time))
    }

    /// Sets the date to the first day of its month, keeping the time of day.
    ///
    /// ```
    /// use kaal::{Date, NaiveDateTime, Time};
    ///
    /// let dt = NaiveDateTime::new(
    ///     Date::from_ymd(2023, 11, 14).unwrap(),
    ///     Time::from_hms_nano(22, 13, 20, 0).unwrap(),
    /// );
    /// assert_eq!(dt.trunc_to_month().date().to_string(), "2023-11-01");
    /// assert_eq!(dt.trunc_to_month().time().to_string(), "22:13:20");
    /// ```
    pub fn trunc_to_month(self) -> NaiveDateTime {
        NaiveDateTime::new(self.date.trunc_to_month(), self.time)
    }

    /// Parses `s` by a strptime-style `fmt` with chrono's rules, errors included.
    ///
    /// The format needs a date (year with month and day, or year with day of
    /// the year) and a time (hour or 12-hour clock with am/pm, and minute).
    /// See the [`strptime`](crate#strptime) notes for the supported specifiers;
    /// others fail with [`ParseError::is_unsupported_specifier`].
    pub fn parse_from_str(s: &str, fmt: &str) -> Result<NaiveDateTime, ParseError> {
        let (date, time) = crate::strptime::parse_date_time(s, fmt)?;
        Ok(NaiveDateTime { date, time })
    }
}

impl core::ops::Add<Span> for NaiveDateTime {
    type Output = NaiveDateTime;
    /// Adds a span, read as UTC; panics when the result is out of range.
    fn add(self, rhs: Span) -> NaiveDateTime {
        self.checked_add(rhs)
            .expect("`NaiveDateTime + Span` overflowed")
    }
}

impl core::ops::Sub<Span> for NaiveDateTime {
    type Output = NaiveDateTime;
    /// Subtracts a span, read as UTC; panics when the result is out of range.
    fn sub(self, rhs: Span) -> NaiveDateTime {
        self.checked_sub(rhs)
            .expect("`NaiveDateTime - Span` overflowed")
    }
}

impl core::ops::Sub<NaiveDateTime> for NaiveDateTime {
    type Output = Span;
    /// The signed length from `rhs` to `self`, reading both as UTC.
    fn sub(self, rhs: NaiveDateTime) -> Span {
        self.signed_duration_since(rhs)
    }
}

impl Date {
    /// Parses a date from `s` by a strptime-style `fmt` with chrono's rules,
    /// errors included. Time fields in the format are parsed and ignored.
    ///
    /// ```
    /// let d = kaal::Date::parse_from_str("14/11/2023", "%d/%m/%Y").unwrap();
    /// assert_eq!((d.year(), d.month(), d.day()), (2023, 11, 14));
    /// ```
    pub fn parse_from_str(s: &str, fmt: &str) -> Result<Date, ParseError> {
        crate::strptime::parse_date(s, fmt)
    }
}

/// The civil fields of `ts` read as UTC; `None` outside the supported years.
fn from_timestamp(ts: Timestamp) -> Option<NaiveDateTime> {
    let secs = ts.as_secs();
    let date = Date::from_days_since_epoch(secs.div_euclid(86_400))?;
    let time = Time::from_secs_of_day(secs.rem_euclid(86_400) as u32, ts.subsec_nanos());
    Some(NaiveDateTime { date, time })
}

/// Checks a strftime pattern without formatting a value.
///
/// Returns the error [`Timestamp::format`] would return for the pattern, so a
/// caller can reject a bad pattern before it looks at the value.
pub fn validate_format(pattern: &str) -> Result<(), crate::FormatError> {
    Timestamp::UNIX_EPOCH.format(pattern).map(|_| ())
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

    #[test]
    fn calendar_boundary_invariants_keep_time() {
        let mut state = 0xFEED_FACE_CAFE_BEEF;
        for _ in 0..20_000 {
            let days = (rand64(&mut state) as i64).rem_euclid(200_001) - 100_000;
            let date = Date::from_days_since_epoch(days).unwrap();
            let time = Time::from_secs_of_day(
                (rand64(&mut state) % 86_400) as u32,
                (rand64(&mut state) % 1_000_000_000) as u32,
            );
            let dt = NaiveDateTime::new(date, time);
            let target = Weekday::from_monday0((rand64(&mut state) % 7) as i64);

            let truncated = dt.trunc_to_month();
            assert_eq!(truncated.date(), date.trunc_to_month());
            assert_eq!(truncated.time(), time);
            assert_eq!(truncated.trunc_to_month(), truncated);

            if let Some(r) = dt.round_to_month() {
                assert_eq!(r.date(), date.round_to_month().unwrap());
                assert_eq!(r.time(), time);
                assert_eq!(r.round_to_month(), Some(r));
            }
            assert_eq!(
                dt.round_to_weekday(target).map(|r| r.date()),
                date.round_to_weekday(target)
            );
            if let Some(r) = dt.round_to_weekday(target) {
                assert_eq!(r.time(), time);
            }
            assert_eq!(
                dt.trunc_to_weekday(target).map(|r| r.date()),
                date.trunc_to_weekday(target)
            );
            if let Some(r) = dt.trunc_to_weekday(target) {
                assert_eq!(r.time(), time);
            }
        }
    }

    #[test]
    fn span_arithmetic_and_differences() {
        let a = NaiveDateTime::new(
            Date::from_ymd(2024, 3, 1).unwrap(),
            Time::from_hms_nano(0, 0, 0, 0).unwrap(),
        );
        let b = NaiveDateTime::new(
            Date::from_ymd(2024, 2, 29).unwrap(),
            Time::from_hms_nano(12, 0, 0, 0).unwrap(),
        );
        assert_eq!(a.checked_sub(Span::hours(12)), Some(b));
        assert_eq!(a - b, Span::hours(12));
        assert_eq!(b - a, Span::hours(-12));
        assert_eq!(a + Span::days(1) - Span::days(1), a);
        assert_eq!(
            a.checked_add(Span::nanoseconds(1))
                .unwrap()
                .time()
                .nanosecond(),
            1
        );
        assert_eq!(
            Timestamp::MAX
                .to_naive_utc()
                .checked_add(Span::nanoseconds(1)),
            None
        );
        assert_eq!(
            Timestamp::MIN
                .to_naive_utc()
                .checked_sub(Span::nanoseconds(1)),
            None
        );
    }

    #[test]
    fn rounding_civil_fields() {
        let dt = NaiveDateTime::new(
            Date::from_ymd(2023, 11, 14).unwrap(),
            Time::from_hms_nano(22, 13, 20, 750_000_000).unwrap(),
        );
        assert_eq!(
            dt.duration_round(Span::seconds(1)).unwrap().time(),
            Time::from_hms_nano(22, 13, 21, 0).unwrap()
        );
        assert_eq!(
            dt.duration_trunc(Span::minutes(1)).unwrap().time(),
            Time::from_hms_nano(22, 13, 0, 0).unwrap()
        );
        // Before the epoch the same rule as instants applies.
        let before = NaiveDateTime::new(
            Date::from_ymd(1969, 12, 31).unwrap(),
            Time::from_hms_nano(23, 59, 59, 500_000_000).unwrap(),
        );
        assert_eq!(
            before.duration_round(Span::seconds(1)).unwrap().time(),
            Time::from_hms_nano(23, 59, 59, 0).unwrap()
        );
        assert_eq!(
            before.duration_trunc(Span::seconds(1)).unwrap(),
            NaiveDateTime::new(
                Date::from_ymd(1970, 1, 1).unwrap(),
                Time::from_hms_nano(0, 0, 0, 0).unwrap()
            )
        );
        assert_eq!(dt.duration_round(Span::ZERO), None);
    }

    #[test]
    fn calendar_rounding_keeps_the_time_of_day() {
        let time = Time::from_hms_nano(22, 13, 20, 750_000_000).unwrap();
        let dt = NaiveDateTime::new(Date::from_ymd(2023, 11, 14).unwrap(), time);
        assert_eq!(
            dt.round_to_weekday(Weekday::Thu).unwrap(),
            NaiveDateTime::new(Date::from_ymd(2023, 11, 16).unwrap(), time)
        );
        assert_eq!(
            dt.trunc_to_weekday(Weekday::Mon).unwrap().date(),
            Date::from_ymd(2023, 11, 13).unwrap()
        );
        assert_eq!(
            dt.trunc_to_month().date(),
            Date::from_ymd(2023, 11, 1).unwrap()
        );
        assert_eq!(dt.trunc_to_month().time(), time);
        assert_eq!(
            dt.round_to_month().unwrap().date(),
            Date::from_ymd(2023, 11, 1).unwrap()
        );
        let late = NaiveDateTime::new(Date::from_ymd(2023, 11, 20).unwrap(), time);
        assert_eq!(
            late.round_to_month().unwrap().date(),
            Date::from_ymd(2023, 12, 1).unwrap()
        );
        assert_eq!(late.round_to_month().unwrap().time(), time);
    }

    #[test]
    fn months_keep_the_time_of_day() {
        let dt = NaiveDateTime::new(
            Date::from_ymd(2020, 1, 31).unwrap(),
            Time::from_hms_nano(23, 59, 59, 5).unwrap(),
        );
        let later = dt.checked_add_months(1).unwrap();
        assert_eq!(later.date(), Date::from_ymd(2020, 2, 29).unwrap());
        assert_eq!(later.time(), dt.time());
        assert_eq!(
            dt.checked_sub_months(1).unwrap().date(),
            Date::from_ymd(2019, 12, 31).unwrap()
        );
    }
}
