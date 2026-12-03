use crate::error::ParseError;
use crate::{Date, Time, Timestamp};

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
