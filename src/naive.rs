use crate::error::ParseError;
use crate::{Date, Span, Time, Timestamp};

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
