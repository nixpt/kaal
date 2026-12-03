use crate::Span;
use crate::civil;
use crate::error::ParseError;
use crate::heap::*;
use core::fmt;
use core::str::FromStr;

/// Smallest and largest civil year, the same range chrono's `NaiveDate` has.
pub(crate) const MIN_YEAR: i64 = -262_143;
pub(crate) const MAX_YEAR: i64 = 262_142;

/// Day of the week.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub enum Weekday {
    /// Monday.
    Mon,
    /// Tuesday.
    Tue,
    /// Wednesday.
    Wed,
    /// Thursday.
    Thu,
    /// Friday.
    Fri,
    /// Saturday.
    Sat,
    /// Sunday.
    Sun,
}

impl Weekday {
    pub(crate) fn from_monday0(n: i64) -> Weekday {
        match n.rem_euclid(7) {
            0 => Weekday::Mon,
            1 => Weekday::Tue,
            2 => Weekday::Wed,
            3 => Weekday::Thu,
            4 => Weekday::Fri,
            5 => Weekday::Sat,
            _ => Weekday::Sun,
        }
    }
    /// Monday is 1, Sunday is 7.
    pub fn number_from_monday(self) -> u32 {
        self.num_days_from_monday() + 1
    }
    /// Sunday is 1, Saturday is 7.
    pub fn number_from_sunday(self) -> u32 {
        self.num_days_from_sunday() + 1
    }
    /// Monday is 0, Sunday is 6.
    pub fn num_days_from_monday(self) -> u32 {
        self as u32
    }
    /// Sunday is 0, Saturday is 6.
    pub fn num_days_from_sunday(self) -> u32 {
        (self as u32 + 1) % 7
    }
    /// The next day.
    pub fn succ(self) -> Weekday {
        Weekday::from_monday0(self as i64 + 1)
    }
    /// The previous day.
    pub fn pred(self) -> Weekday {
        Weekday::from_monday0(self as i64 - 1)
    }
}

impl fmt::Display for Weekday {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Weekday::Mon => "Mon",
            Weekday::Tue => "Tue",
            Weekday::Wed => "Wed",
            Weekday::Thu => "Thu",
            Weekday::Fri => "Fri",
            Weekday::Sat => "Sat",
            Weekday::Sun => "Sun",
        })
    }
}

/// A civil (calendar) date in the proleptic Gregorian calendar.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    year: i32,
    month: u8,
    day: u8,
}

impl Date {
    /// Builds a date; `None` when the year is outside ±262143 or the month/day do not exist.
    pub fn from_ymd(year: i32, month: u32, day: u32) -> Option<Date> {
        let y = year as i64;
        if !(MIN_YEAR..=MAX_YEAR).contains(&y) || !(1..=12).contains(&month) {
            return None;
        }
        if day < 1 || day as i64 > civil::days_in_month(y, month as i64) {
            return None;
        }
        Some(Date {
            year,
            month: month as u8,
            day: day as u8,
        })
    }

    pub(crate) fn from_civil_unchecked(y: i64, m: i64, d: i64) -> Date {
        Date {
            year: y as i32,
            month: m as u8,
            day: d as u8,
        }
    }

    /// Days since 1970-01-01 (negative before).
    pub fn from_days_since_epoch(days: i64) -> Option<Date> {
        let (y, m, d) = civil::civil_from_days(days);
        if !(MIN_YEAR..=MAX_YEAR).contains(&y) {
            return None;
        }
        Some(Date::from_civil_unchecked(y, m, d))
    }

    /// Days since 1970-01-01 (negative before).
    pub fn days_since_epoch(self) -> i64 {
        civil::days_from_civil(self.year as i64, self.month as i64, self.day as i64)
    }

    /// The year.
    pub fn year(self) -> i32 {
        self.year
    }
    /// The month, 1 to 12.
    pub fn month(self) -> u32 {
        self.month as u32
    }
    /// The day of the month, 1 to 31.
    pub fn day(self) -> u32 {
        self.day as u32
    }
    /// The day of the year, 1 to 366.
    pub fn ordinal(self) -> u32 {
        civil::ordinal(self.year as i64, self.month as i64, self.day as i64) as u32
    }
    /// The day of the week.
    pub fn weekday(self) -> Weekday {
        Weekday::from_monday0(self.days_since_epoch() + 3)
    }
    /// True in a leap year.
    pub fn is_leap_year(self) -> bool {
        civil::is_leap(self.year as i64)
    }

    /// ISO 8601 week-based year and week number (1 to 53).
    pub(crate) fn iso_week(self) -> (i32, u32) {
        let y = self.year as i64;
        let wd = self.weekday().number_from_monday() as i64;
        let week = (self.ordinal() as i64 - wd + 10) / 7;
        let weeks_in = |y: i64| {
            let jan1 = Weekday::from_monday0(civil::days_from_civil(y, 1, 1) + 3);
            if jan1 == Weekday::Thu || (civil::is_leap(y) && jan1 == Weekday::Wed) {
                53
            } else {
                52
            }
        };
        if week < 1 {
            (self.year - 1, weeks_in(y - 1) as u32)
        } else if week > weeks_in(y) {
            (self.year + 1, 1)
        } else {
            (self.year, week as u32)
        }
    }

    /// Week of the year with weeks starting on Sunday (`%U`) or Monday (`%W`).
    pub(crate) fn weeks_from(self, monday: bool) -> i64 {
        let days_since = if monday {
            self.weekday().num_days_from_monday()
        } else {
            self.weekday().num_days_from_sunday()
        };
        (self.ordinal() as i64 - days_since as i64 + 6) / 7
    }

    /// Adds (or, when negative, subtracts) whole days; `None` out of range.
    pub fn checked_add_days(self, days: i64) -> Option<Date> {
        Date::from_days_since_epoch(self.days_since_epoch().checked_add(days)?)
    }

    /// Adds whole calendar months, keeping the day of the month or clamping it
    /// to the last day of the target month (`2023-01-31` plus one month is
    /// `2023-02-28`); `None` when the result leaves the supported years.
    ///
    /// ```
    /// let d = kaal::Date::from_ymd(2024, 1, 31).unwrap();
    /// assert_eq!(d.checked_add_months(1).unwrap().to_string(), "2024-02-29");
    /// assert_eq!(d.checked_add_months(-1).unwrap().to_string(), "2023-12-31");
    /// ```
    pub fn checked_add_months(self, months: i64) -> Option<Date> {
        let total = (self.year as i64)
            .checked_mul(12)?
            .checked_add(self.month as i64 - 1)?
            .checked_add(months)?;
        let year = total.div_euclid(12);
        let month = total.rem_euclid(12) + 1;
        if !(MIN_YEAR..=MAX_YEAR).contains(&year) {
            return None;
        }
        let day = (self.day as i64).min(civil::days_in_month(year, month));
        Some(Date::from_civil_unchecked(year, month, day))
    }

    /// Subtracts whole calendar months with the same clamping; `None` when the
    /// result leaves the supported years.
    pub fn checked_sub_months(self, months: i64) -> Option<Date> {
        self.checked_add_months(months.checked_neg()?)
    }

    /// The signed number of days from `other` to `self`.
    pub fn days_since(self, other: Date) -> i64 {
        self.days_since_epoch() - other.days_since_epoch()
    }

    /// Rounds the date's midnight, read as UTC, to the nearest multiple of
    /// `unit` counted from the Unix epoch; `None` for a zero unit, a result
    /// outside the supported years, or a unit that does not leave the instant
    /// at midnight (for example five hours).
    ///
    /// ```
    /// use kaal::{Date, Span};
    ///
    /// let d = Date::from_ymd(2024, 1, 1).unwrap();
    /// assert_eq!(d.duration_round(Span::days(7)).unwrap().to_string(), "2024-01-04");
    /// assert_eq!(d.duration_round(Span::hours(5)), None);
    /// ```
    pub fn duration_round(self, unit: Span) -> Option<Date> {
        self.midnight_rounded(unit, true)
    }

    /// Rounds the date's midnight, read as UTC, toward the epoch to a multiple
    /// of `unit`; `None` for a zero unit or a unit that does not leave the
    /// instant at midnight.
    ///
    /// ```
    /// use kaal::{Date, Span};
    ///
    /// let d = Date::from_ymd(2024, 1, 1).unwrap();
    /// assert_eq!(d.duration_trunc(Span::days(7)).unwrap().to_string(), "2023-12-28");
    /// ```
    pub fn duration_trunc(self, unit: Span) -> Option<Date> {
        self.midnight_rounded(unit, false)
    }

    fn midnight_rounded(self, unit: Span, round: bool) -> Option<Date> {
        let midnight = crate::NaiveDateTime::new(self, Time::from_secs_of_day(0, 0));
        let shifted = if round {
            midnight.duration_round(unit)?
        } else {
            midnight.duration_trunc(unit)?
        };
        if shifted.time() != Time::from_secs_of_day(0, 0) {
            return None;
        }
        Some(shifted.date())
    }

    /// Formats with strftime patterns. Time-of-day and zone specifiers are rejected.
    pub fn format(self, pattern: &str) -> Result<String, crate::FormatError> {
        let mut out = String::new();
        crate::format::write(
            &mut out,
            &crate::format::Fields {
                date: Some(self),
                ..Default::default()
            },
            pattern,
        )
        .map_err(|_| crate::FormatError)?;
        Ok(out)
    }

    pub(crate) fn write(self, w: &mut dyn fmt::Write) -> fmt::Result {
        crate::rfc3339::write_year(w, self.year as i64)?;
        write!(w, "-{:02}-{:02}", self.month, self.day)
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.write(f)
    }
}

impl fmt::Debug for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.write(f)
    }
}

impl FromStr for Date {
    type Err = ParseError;

    /// Parses `YYYY-MM-DD`, with an explicit sign for years outside 0..=9999.
    fn from_str(s: &str) -> Result<Date, ParseError> {
        let b = s.as_bytes();
        let (neg, mut i) = match b.first() {
            Some(b'+') => (false, 1),
            Some(b'-') => (true, 1),
            _ => (false, 0),
        };
        let start = i;
        let mut year: i64 = 0;
        while i < b.len() && b[i].is_ascii_digit() && i - start < 6 {
            year = year * 10 + (b[i] - b'0') as i64;
            i += 1;
        }
        if i - start < 4 {
            return Err(if i >= b.len() {
                ParseError::TOO_SHORT
            } else {
                ParseError::INVALID
            });
        }
        let two = |at: usize| -> Result<u32, ParseError> {
            match (b.get(at), b.get(at + 1)) {
                (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                    Ok(((x - b'0') * 10 + (y - b'0')) as u32)
                }
                (None, _) | (_, None) => Err(ParseError::TOO_SHORT),
                _ => Err(ParseError::INVALID),
            }
        };
        if b.get(i) != Some(&b'-') {
            return Err(if i >= b.len() {
                ParseError::TOO_SHORT
            } else {
                ParseError::INVALID
            });
        }
        let month = two(i + 1)?;
        if b.get(i + 3) != Some(&b'-') {
            return Err(if i + 3 >= b.len() {
                ParseError::TOO_SHORT
            } else {
                ParseError::INVALID
            });
        }
        let day = two(i + 4)?;
        if b.len() > i + 6 {
            return Err(ParseError::TOO_LONG);
        }
        let year = if neg { -year } else { year };
        Date::from_ymd(year as i32, month, day).ok_or(ParseError::OUT_OF_RANGE)
    }
}

/// A time of day, nanosecond resolution, no leap seconds.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Time {
    hour: u8,
    minute: u8,
    second: u8,
    nanos: u32,
}

impl Time {
    /// Builds a time; `None` for hour ≥ 24, minute or second ≥ 60, nanos ≥ 10⁹.
    pub fn from_hms_nano(hour: u32, minute: u32, second: u32, nanos: u32) -> Option<Time> {
        if hour < 24 && minute < 60 && second < 60 && nanos < 1_000_000_000 {
            Some(Time {
                hour: hour as u8,
                minute: minute as u8,
                second: second as u8,
                nanos,
            })
        } else {
            None
        }
    }
    pub(crate) fn from_secs_of_day(sod: u32, nanos: u32) -> Time {
        Time {
            hour: (sod / 3600) as u8,
            minute: (sod / 60 % 60) as u8,
            second: (sod % 60) as u8,
            nanos,
        }
    }
    /// Hour, 0 to 23.
    pub fn hour(self) -> u32 {
        self.hour as u32
    }
    /// Minute, 0 to 59.
    pub fn minute(self) -> u32 {
        self.minute as u32
    }
    /// Second, 0 to 59.
    pub fn second(self) -> u32 {
        self.second as u32
    }
    /// Nanosecond within the second.
    pub fn nanosecond(self) -> u32 {
        self.nanos
    }
    pub(crate) fn secs_of_day(self) -> u32 {
        self.hour as u32 * 3600 + self.minute as u32 * 60 + self.second as u32
    }
}

impl fmt::Display for Time {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}:{:02}", self.hour, self.minute, self.second)?;
        crate::rfc3339::write_auto_fraction(f, self.nanos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn construct_and_weekday() {
        let d = Date::from_ymd(2024, 2, 29).unwrap();
        assert_eq!(d.weekday(), Weekday::Thu);
        assert_eq!(d.ordinal(), 60);
        assert!(Date::from_ymd(2023, 2, 29).is_none());
        assert!(Date::from_ymd(2024, 13, 1).is_none());
        assert_eq!(Date::from_ymd(1970, 1, 1).unwrap().weekday(), Weekday::Thu);
        assert_eq!(
            Date::from_ymd(1969, 12, 31).unwrap().weekday(),
            Weekday::Wed
        );
    }

    #[test]
    fn display_parse() {
        let d = Date::from_ymd(5, 3, 9).unwrap();
        assert_eq!(d.to_string(), "0005-03-09");
        assert_eq!("0005-03-09".parse::<Date>().unwrap(), d);
        let d = Date::from_ymd(-12, 1, 2).unwrap();
        assert_eq!(d.to_string(), "-0012-01-02");
        assert_eq!("-0012-01-02".parse::<Date>().unwrap(), d);
        let d = Date::from_ymd(12_345, 1, 2).unwrap();
        assert_eq!(d.to_string(), "+12345-01-02");
        assert_eq!("+12345-01-02".parse::<Date>().unwrap(), d);
        assert!("2024-02-30".parse::<Date>().is_err());
        assert!("2024-02-01x".parse::<Date>().is_err());
    }

    #[test]
    fn days_roundtrip() {
        let d = Date::from_ymd(2024, 12, 31).unwrap();
        assert_eq!(Date::from_days_since_epoch(d.days_since_epoch()), Some(d));
        assert_eq!(d.checked_add_days(1), Date::from_ymd(2025, 1, 1));
    }

    #[test]
    fn month_arithmetic() {
        let jan31 = Date::from_ymd(2023, 1, 31).unwrap();
        assert_eq!(jan31.checked_add_months(1), Date::from_ymd(2023, 2, 28));
        assert_eq!(jan31.checked_add_months(2), Date::from_ymd(2023, 3, 31));
        assert_eq!(
            Date::from_ymd(2020, 1, 31).unwrap().checked_add_months(1),
            Date::from_ymd(2020, 2, 29)
        );
        assert_eq!(
            Date::from_ymd(2023, 3, 31).unwrap().checked_sub_months(1),
            Date::from_ymd(2023, 2, 28)
        );
        assert_eq!(
            Date::from_ymd(2023, 12, 31).unwrap().checked_add_months(1),
            Date::from_ymd(2024, 1, 31)
        );
        assert_eq!(
            Date::from_ymd(2023, 1, 15).unwrap().checked_add_months(-13),
            Date::from_ymd(2021, 12, 15)
        );
        assert_eq!(jan31.checked_add_months(0), Some(jan31));
        assert_eq!(jan31.checked_add_months(i64::MAX), None);
        assert_eq!(jan31.checked_sub_months(i64::MIN), None);
        assert_eq!(
            Date::from_ymd(MAX_YEAR as i32, 12, 31)
                .unwrap()
                .checked_add_months(1),
            None
        );
        assert_eq!(
            Date::from_ymd(MIN_YEAR as i32, 1, 1)
                .unwrap()
                .checked_sub_months(1),
            None
        );
    }

    #[test]
    fn rounding_dates() {
        let d = Date::from_ymd(2024, 1, 1).unwrap();
        assert_eq!(
            d.duration_trunc(Span::days(7)),
            Date::from_ymd(2023, 12, 28)
        );
        assert_eq!(d.duration_round(Span::days(7)), Date::from_ymd(2024, 1, 4));
        assert_eq!(d.duration_round(Span::hours(12)), Some(d));
        assert_eq!(d.duration_round(Span::hours(5)), None);
        assert_eq!(d.duration_trunc(Span::ZERO), None);
    }

    #[test]
    fn weekday_helpers() {
        assert_eq!(Weekday::Sun.num_days_from_sunday(), 0);
        assert_eq!(Weekday::Mon.number_from_monday(), 1);
        assert_eq!(Weekday::Sun.succ(), Weekday::Mon);
        assert_eq!(Weekday::Mon.pred(), Weekday::Sun);
    }
}
