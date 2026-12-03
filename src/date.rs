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

    /// The ISO 8601 week-based year and week number.
    ///
    /// At the start or end of a year, the ISO year can differ from the
    /// calendar year: 2023-01-01 is in ISO week 2022-W52. At the end of the
    /// supported range the ISO year can fall one outside it: +262142-12-31 is
    /// in ISO week +262143-W01. [`IsoWeek::weekday`] still maps every such
    /// week back to its dates inside the range.
    ///
    /// ```
    /// use kaal::{Date, IsoWeek, Weekday};
    ///
    /// let date = Date::from_ymd(2023, 1, 1).unwrap();
    /// assert_eq!(date.iso_week(), IsoWeek::new(2022, 52).unwrap());
    /// assert_eq!(date.iso_week().weekday(date.weekday()), Some(date));
    /// assert_eq!(Date::from_iso_week_date(2022, 52, Weekday::Sun), Some(date));
    /// ```
    pub fn iso_week(self) -> IsoWeek {
        let wd = self.weekday().number_from_monday() as i64;
        let week = (self.ordinal() as i64 - wd + 10) / 7;
        if week < 1 {
            IsoWeek {
                year: self.year - 1,
                week: iso_weeks_in_year(self.year as i64 - 1),
            }
        } else if week > iso_weeks_in_year(self.year as i64) as i64 {
            IsoWeek {
                year: self.year + 1,
                week: 1,
            }
        } else {
            IsoWeek {
                year: self.year,
                week: week as u32,
            }
        }
    }

    /// The date in an ISO 8601 week-year at a weekday; `None` for week 0, a
    /// week the year does not have, or a day outside the supported range.
    ///
    /// The range is checked on the resulting day, not on the week's Monday, so
    /// every date inside the range has a week date that maps back to it,
    /// including the first and last days of the range.
    ///
    /// ```
    /// use kaal::{Date, Weekday};
    ///
    /// assert_eq!(
    ///     Date::from_iso_week_date(2024, 1, Weekday::Mon),
    ///     Date::from_ymd(2024, 1, 1)
    /// );
    /// assert_eq!(
    ///     Date::from_iso_week_date(2020, 53, Weekday::Thu),
    ///     Date::from_ymd(2020, 12, 31)
    /// );
    /// assert_eq!(Date::from_iso_week_date(2021, 53, Weekday::Mon), None);
    /// ```
    pub fn from_iso_week_date(year: i32, week: u32, weekday: Weekday) -> Option<Date> {
        let year = year as i64;
        if week == 0 || week > iso_weeks_in_year(year) {
            return None;
        }
        Date::from_days_since_epoch(
            iso_week1_monday(year) + (week as i64 - 1) * 7 + weekday.num_days_from_monday() as i64,
        )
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

    /// Rounds to the nearest date that falls on `weekday`; `None` when the
    /// result leaves the supported years.
    ///
    /// Weeks are seven days, so the nearest day of the week is always unique.
    ///
    /// ```
    /// use kaal::{Date, Weekday};
    ///
    /// let monday = Date::from_ymd(2024, 1, 1).unwrap();
    /// assert_eq!(monday.round_to_weekday(Weekday::Thu).unwrap().to_string(), "2024-01-04");
    /// assert_eq!(monday.round_to_weekday(Weekday::Sun).unwrap().to_string(), "2023-12-31");
    /// ```
    pub fn round_to_weekday(self, weekday: Weekday) -> Option<Date> {
        let forward = (weekday.num_days_from_monday() as i64
            - self.weekday().num_days_from_monday() as i64)
            .rem_euclid(7);
        let shift = if forward <= 3 { forward } else { forward - 7 };
        self.checked_add_days(shift)
    }

    /// Moves to the most recent date on or before `self` that falls on
    /// `weekday`; `None` when the result leaves the supported years.
    ///
    /// ```
    /// use kaal::{Date, Weekday};
    ///
    /// let monday = Date::from_ymd(2024, 1, 1).unwrap();
    /// assert_eq!(monday.trunc_to_weekday(Weekday::Fri).unwrap().to_string(), "2023-12-29");
    /// assert_eq!(monday.trunc_to_weekday(Weekday::Mon), Some(monday));
    /// ```
    pub fn trunc_to_weekday(self, weekday: Weekday) -> Option<Date> {
        let back = (self.weekday().num_days_from_monday() as i64
            - weekday.num_days_from_monday() as i64)
            .rem_euclid(7);
        self.checked_add_days(-back)
    }

    /// The first day of this date's month.
    ///
    /// ```
    /// use kaal::Date;
    ///
    /// let d = Date::from_ymd(2024, 2, 29).unwrap();
    /// assert_eq!(d.trunc_to_month().to_string(), "2024-02-01");
    /// ```
    pub fn trunc_to_month(self) -> Date {
        Date::from_civil_unchecked(self.year as i64, self.month as i64, 1)
    }

    /// Rounds to the nearest first day of a month; `None` when the next month
    /// leaves the supported years.
    ///
    /// The midpoint between two month starts goes to the later month, so
    /// `2023-02-15` rounds to March 1st.
    ///
    /// ```
    /// use kaal::{Date, Weekday};
    ///
    /// let early = Date::from_ymd(2024, 1, 15).unwrap();
    /// assert_eq!(early.round_to_month().unwrap().to_string(), "2024-01-01");
    /// let late = Date::from_ymd(2024, 1, 17).unwrap();
    /// assert_eq!(late.round_to_month().unwrap().to_string(), "2024-02-01");
    /// ```
    pub fn round_to_month(self) -> Option<Date> {
        let len = civil::days_in_month(self.year as i64, self.month as i64);
        let day = self.day as i64;
        if day - 1 < len - day + 1 {
            Some(self.trunc_to_month())
        } else {
            self.trunc_to_month().checked_add_months(1)
        }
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

/// An ISO 8601 week-based year and week number.
///
/// Weeks start on Monday and week 1 is the week containing January 4. A date's
/// ISO year can differ from its calendar year at a year boundary.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct IsoWeek {
    year: i32,
    week: u32,
}

/// Days since the epoch of the Monday that starts ISO week 1 of `year`.
fn iso_week1_monday(year: i64) -> i64 {
    let jan4 = civil::days_from_civil(year, 1, 4);
    // 1970-01-01 was a Thursday, so `days + 3` counts days from a Monday.
    jan4 - (jan4 + 3).rem_euclid(7)
}

/// 52 or 53: the number of ISO weeks in the week-year `year`.
fn iso_weeks_in_year(year: i64) -> u32 {
    ((iso_week1_monday(year + 1) - iso_week1_monday(year)) / 7) as u32
}

impl IsoWeek {
    /// The ISO week `week` of `year`; `None` for week 0, a week the year does
    /// not have, or a week with no day inside the supported range.
    ///
    /// A week at either end of the range can start before the first
    /// supported date or end after the last one, so `year` may be one outside
    /// the supported calendar years: +262143-W01 holds +262142-12-31.
    ///
    /// ```
    /// use kaal::IsoWeek;
    ///
    /// assert_eq!(IsoWeek::new(2020, 53).unwrap().week(), 53);
    /// assert!(IsoWeek::new(2021, 53).is_none());
    /// assert!(IsoWeek::new(2024, 0).is_none());
    /// ```
    pub fn new(year: i32, week: u32) -> Option<IsoWeek> {
        let year = year as i64;
        if week == 0 || week > iso_weeks_in_year(year) {
            return None;
        }
        let first = iso_week1_monday(year) + (week as i64 - 1) * 7;
        let min = civil::days_from_civil(MIN_YEAR, 1, 1);
        let max = civil::days_from_civil(MAX_YEAR, 12, 31);
        if first + 6 < min || first > max {
            return None;
        }
        Some(IsoWeek {
            year: year as i32,
            week,
        })
    }

    /// The ISO week-based year.
    pub fn year(self) -> i32 {
        self.year
    }

    /// The week number, 1 to 53.
    pub fn week(self) -> u32 {
        self.week
    }

    /// The date at `weekday` in this ISO week; `None` when that day is outside
    /// the supported range (possible in the first and last week of the range).
    pub fn weekday(self, weekday: Weekday) -> Option<Date> {
        Date::from_iso_week_date(self.year, self.week, weekday)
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
    /// Builds a time from seconds since midnight and nanoseconds; `None` for
    /// `secs` of 86,400 or more, or `nanos` of 10⁹ or more.
    ///
    /// ```
    /// use kaal::Time;
    ///
    /// let t = Time::from_num_seconds_from_midnight(45_296, 0).unwrap();
    /// assert_eq!((t.hour(), t.minute(), t.second()), (12, 34, 56));
    /// assert!(Time::from_num_seconds_from_midnight(86_400, 0).is_none());
    /// ```
    pub const fn from_num_seconds_from_midnight(secs: u32, nanos: u32) -> Option<Time> {
        if secs < 86_400 && nanos < 1_000_000_000 {
            Some(Time {
                hour: (secs / 3600) as u8,
                minute: (secs / 60 % 60) as u8,
                second: (secs % 60) as u8,
                nanos,
            })
        } else {
            None
        }
    }

    /// Builds a whole-second time; `None` for hour ≥ 24, minute or second ≥ 60.
    pub fn from_hms(hour: u32, minute: u32, second: u32) -> Option<Time> {
        Time::from_hms_nano(hour, minute, second, 0)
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

    /// Whole seconds since midnight, 0 to 86,399; the fraction is excluded.
    pub const fn num_seconds_from_midnight(self) -> u32 {
        self.hour as u32 * 3600 + self.minute as u32 * 60 + self.second as u32
    }

    fn total_nanos(self) -> i128 {
        self.num_seconds_from_midnight() as i128 * 1_000_000_000 + self.nanos as i128
    }

    fn shift(self, nanos: i128) -> (Time, i64) {
        const NANOS_PER_DAY: i128 = 86_400 * 1_000_000_000;
        let total = self.total_nanos() + nanos;
        let days = total.div_euclid(NANOS_PER_DAY);
        let rest = total.rem_euclid(NANOS_PER_DAY);
        let secs = (rest / 1_000_000_000) as u32;
        let nanos = (rest % 1_000_000_000) as u32;
        (Time::from_secs_of_day(secs, nanos), days as i64)
    }

    /// Adds a span, wrapping around midnight; returns the time and the number of
    /// whole days wrapped past.
    ///
    /// A time of day has no date, so a day is always 24 hours and no calendar
    /// rule applies.
    ///
    /// ```
    /// use kaal::{Span, Time};
    ///
    /// let late = Time::from_hms(23, 59, 59).unwrap();
    /// let (wrapped, days) = late.overflowing_add(Span::seconds(2));
    /// assert_eq!(wrapped, Time::from_hms(0, 0, 1).unwrap());
    /// assert_eq!(days, 1);
    /// ```
    pub fn overflowing_add(self, span: Span) -> (Time, i64) {
        self.shift(span.total_nanos())
    }

    /// Subtracts a span, wrapping around midnight; returns the time and the
    /// number of whole days wrapped past (negative when wrapping backwards).
    pub fn overflowing_sub(self, span: Span) -> (Time, i64) {
        self.shift(-span.total_nanos())
    }

    /// Adds a span and wraps around midnight; whole days are discarded.
    pub fn wrapping_add(self, span: Span) -> Time {
        self.shift(span.total_nanos()).0
    }

    /// Subtracts a span and wraps around midnight; whole days are discarded.
    pub fn wrapping_sub(self, span: Span) -> Time {
        self.shift(-span.total_nanos()).0
    }

    /// The signed time-of-day distance from `other`, within ±24 hours.
    pub fn signed_duration_since(self, other: Time) -> Span {
        Span::from_total_nanos(self.total_nanos() - other.total_nanos())
            .expect("time-of-day difference fits in a span")
    }

    /// Formats with strftime patterns. Date, zone and timestamp specifiers are
    /// rejected.
    ///
    /// ```
    /// use kaal::Time;
    ///
    /// let t = Time::from_hms_nano(13, 4, 5, 123_000_000).unwrap();
    /// assert_eq!(t.format("%H:%M:%S%.3f").unwrap(), "13:04:05.123");
    /// assert!(t.format("%Y").is_err());
    /// ```
    pub fn format(self, pattern: &str) -> Result<String, crate::FormatError> {
        let mut out = String::new();
        crate::format::write(
            &mut out,
            &crate::format::Fields {
                time: Some(self),
                ..Default::default()
            },
            pattern,
        )
        .map_err(|_| crate::FormatError)?;
        Ok(out)
    }

    /// Parses a time of day by a strptime-style `fmt` with chrono's rules.
    ///
    /// The format needs an hour and a minute; seconds and fractions are
    /// optional. A leap second (`:60`) carries into the next second, so
    /// `12:00:60` is `12:01:00`. A time of day has no date to carry into, so
    /// `23:59:60` is an out-of-range error rather than `00:00:00`.
    ///
    /// ```
    /// use kaal::Time;
    ///
    /// let t = Time::parse_from_str("1:04 PM", "%I:%M %p").unwrap();
    /// assert_eq!(t, Time::from_hms(13, 4, 0).unwrap());
    /// assert!(Time::parse_from_str("23:59:60", "%H:%M:%S").is_err());
    /// ```
    pub fn parse_from_str(s: &str, fmt: &str) -> Result<Time, ParseError> {
        crate::strptime::parse_time(s, fmt)
    }
}

impl fmt::Display for Time {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}:{:02}", self.hour, self.minute, self.second)?;
        crate::rfc3339::write_auto_fraction(f, self.nanos)
    }
}

impl FromStr for Time {
    type Err = ParseError;

    /// Parses `HH:MM:SS` with an optional fraction, the form [`Time`] prints.
    /// A leap second follows [`Time::parse_from_str`].
    fn from_str(s: &str) -> Result<Time, ParseError> {
        Time::parse_from_str(s, "%H:%M:%S%.f")
    }
}

impl core::ops::Add<Span> for Time {
    type Output = Time;
    /// Adds elapsed time, wrapping around midnight and discarding whole days.
    fn add(self, rhs: Span) -> Time {
        self.wrapping_add(rhs)
    }
}
impl core::ops::Sub<Span> for Time {
    type Output = Time;
    /// Subtracts elapsed time, wrapping around midnight and discarding whole days.
    fn sub(self, rhs: Span) -> Time {
        self.wrapping_sub(rhs)
    }
}
impl core::ops::AddAssign<Span> for Time {
    fn add_assign(&mut self, rhs: Span) {
        *self = *self + rhs;
    }
}
impl core::ops::SubAssign<Span> for Time {
    fn sub_assign(&mut self, rhs: Span) {
        *self = *self - rhs;
    }
}
impl core::ops::Sub<Time> for Time {
    type Output = Span;
    /// The signed time-of-day distance from `rhs` to `self`.
    fn sub(self, rhs: Time) -> Span {
        self.signed_duration_since(rhs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_seconds_of_day_and_formatting() {
        let t = Time::from_num_seconds_from_midnight(45_296, 123_000_000).unwrap();
        assert_eq!(t, Time::from_hms_nano(12, 34, 56, 123_000_000).unwrap());
        assert_eq!(t.num_seconds_from_midnight(), 45_296);
        assert_eq!(t.format("%H:%M:%S%.3f").unwrap(), "12:34:56.123");
        assert_eq!(t.format("%I:%M %p").unwrap(), "12:34 PM");
        assert_eq!(t.format("%-H:%-M").unwrap(), "12:34");
        assert!(t.format("%Y").is_err());
        assert!(Time::from_num_seconds_from_midnight(86_400, 0).is_none());
        assert!(Time::from_num_seconds_from_midnight(0, 1_000_000_000).is_none());
    }

    #[test]
    fn time_parsing_and_from_str() {
        let t = Time::from_hms_nano(13, 4, 5, 123_456_789).unwrap();
        assert_eq!(t.to_string(), "13:04:05.123456789");
        assert_eq!("13:04:05.123456789".parse::<Time>().unwrap(), t);
        assert_eq!(
            "13:04:05".parse::<Time>().unwrap(),
            Time::from_hms(13, 4, 5).unwrap()
        );
        assert_eq!(
            Time::parse_from_str("1:04 PM", "%I:%M %p").unwrap(),
            Time::from_hms(13, 4, 0).unwrap()
        );
        assert!("25:00:00".parse::<Time>().is_err());
        assert!("12:60:00".parse::<Time>().is_err());
        assert!("12:00:61".parse::<Time>().is_err());
        assert!("".parse::<Time>().is_err());
        assert!("12:00:00 ".parse::<Time>().is_err());
        assert!("12:00:00x".parse::<Time>().is_err());
        assert!(Time::parse_from_str("13:04", "%H:%M:%S").is_err());
    }

    #[test]
    fn time_leap_second_carries_or_is_rejected() {
        // :60 carries into the next second, as for a date and time.
        assert_eq!(
            "12:00:60".parse::<Time>().unwrap(),
            Time::from_hms(12, 1, 0).unwrap()
        );
        assert_eq!(
            "12:59:60".parse::<Time>().unwrap(),
            Time::from_hms(13, 0, 0).unwrap()
        );
        assert_eq!(
            "12:00:60.25".parse::<Time>().unwrap(),
            Time::from_hms_nano(12, 1, 0, 250_000_000).unwrap()
        );
        assert_eq!(
            "23:58:60".parse::<Time>().unwrap(),
            Time::from_hms(23, 59, 0).unwrap()
        );
        // A carry past midnight has no date to land in: an error, not 00:00:00.
        for bad in ["23:59:60", "23:59:60.5", "23:59:60.999999999"] {
            assert_eq!(bad.parse::<Time>(), Err(ParseError::OUT_OF_RANGE), "{bad}");
        }
        assert_eq!(
            Time::parse_from_str("23:59:60", "%H:%M:%S"),
            Err(ParseError::OUT_OF_RANGE)
        );
        assert!(Time::parse_from_str("11:59:60 PM", "%I:%M:%S %p").is_err());
        assert_eq!(
            Time::parse_from_str("11:58:60 PM", "%I:%M:%S %p").unwrap(),
            Time::from_hms(23, 59, 0).unwrap()
        );
    }

    #[test]
    fn time_arithmetic_wraps_within_the_day() {
        let late = Time::from_hms_nano(23, 59, 59, 500_000_000).unwrap();
        assert_eq!(
            late.overflowing_add(Span::milliseconds(500)),
            (Time::from_hms(0, 0, 0).unwrap(), 1)
        );
        assert_eq!(
            Time::from_hms(0, 0, 0)
                .unwrap()
                .overflowing_sub(Span::milliseconds(1)),
            (Time::from_hms_nano(23, 59, 59, 999_000_000).unwrap(), -1)
        );
        assert_eq!(
            late.wrapping_add(Span::hours(2)),
            Time::from_hms_nano(1, 59, 59, 500_000_000).unwrap()
        );
        assert_eq!(
            late + Span::seconds(1),
            Time::from_hms_nano(0, 0, 0, 500_000_000).unwrap()
        );
        assert_eq!(
            Time::from_hms(0, 0, 0).unwrap() - Span::seconds(1),
            Time::from_hms(23, 59, 59).unwrap()
        );
        assert_eq!(late.overflowing_add(Span::hours(48)).1, 2);
        assert_eq!(late.wrapping_add(Span::hours(-24 * 3)), late);

        let mut assigned = Time::from_hms(12, 0, 0).unwrap();
        assigned += Span::hours(13);
        assigned -= Span::minutes(1);
        assert_eq!(assigned, Time::from_hms(0, 59, 0).unwrap());

        let a = Time::from_hms(13, 0, 0).unwrap();
        let b = Time::from_hms(11, 30, 0).unwrap();
        assert_eq!(a - b, Span::hours(1) + Span::minutes(30));
        assert_eq!(b - a, Span::hours(-1) - Span::minutes(30));
        assert_eq!(a.signed_duration_since(a), Span::ZERO);
    }

    #[test]
    fn iso_week_round_trips() {
        for (calendar, iso_year, iso_week) in [
            ((2023, 1, 1), 2022, 52),
            ((2024, 1, 1), 2024, 1),
            ((2020, 12, 31), 2020, 53),
            ((2021, 1, 1), 2020, 53),
            ((2024, 12, 30), 2025, 1),
        ] {
            let date = Date::from_ymd(calendar.0, calendar.1, calendar.2).unwrap();
            let week = date.iso_week();
            assert_eq!((week.year(), week.week()), (iso_year, iso_week), "{date}");
            assert_eq!(week.weekday(date.weekday()), Some(date));
            assert_eq!(
                Date::from_iso_week_date(iso_year, iso_week, date.weekday()),
                Some(date)
            );
        }

        assert_eq!(IsoWeek::new(2020, 53).unwrap().year(), 2020);
        assert_eq!(IsoWeek::new(2021, 53), None);
        assert_eq!(IsoWeek::new(2024, 0), None);
        assert_eq!(Date::from_iso_week_date(2024, 0, Weekday::Mon), None);
        assert_eq!(Date::from_iso_week_date(2024, 53, Weekday::Mon), None);
    }

    #[test]
    fn iso_week_round_trips_at_the_range_edges() {
        let first = Date::from_ymd(-262_143, 1, 1).unwrap();
        let last = Date::from_ymd(262_142, 12, 31).unwrap();

        // The Monday of the first date's week is before the range, but the
        // week itself exists and holds the first date.
        let week = first.iso_week();
        assert_eq!((week.year(), week.week()), (-262_143, 1));
        assert_eq!(week.weekday(first.weekday()), Some(first));
        assert_eq!(week.weekday(Weekday::Mon), None);
        assert_eq!(IsoWeek::new(-262_143, 1), Some(week));
        // Every date in the first and last few years round-trips.
        for start in [first, Date::from_ymd(262_139, 1, 1).unwrap()] {
            let mut date = start;
            for _ in 0..4 * 366 {
                let week = date.iso_week();
                assert_eq!(week.weekday(date.weekday()), Some(date), "{date}");
                assert_eq!(
                    Date::from_iso_week_date(week.year(), week.week(), date.weekday()),
                    Some(date),
                    "{date}"
                );
                match date.checked_add_days(1) {
                    Some(next) => date = next,
                    None => break,
                }
            }
        }

        // The last date is in a week-year past the last calendar year.
        let week = last.iso_week();
        assert_eq!((week.year(), week.week()), (262_143, 1));
        assert_eq!(week.weekday(last.weekday()), Some(last));
        assert_eq!(IsoWeek::new(262_143, 1), Some(week));
        assert_eq!(last.checked_add_days(1), None);

        // Week dates whose day is outside the range are errors.
        assert_eq!(Date::from_iso_week_date(262_143, 1, Weekday::Tue), None);
        assert_eq!(Date::from_iso_week_date(262_144, 1, Weekday::Mon), None);
        assert_eq!(Date::from_iso_week_date(-262_145, 1, Weekday::Mon), None);
        assert_eq!(Date::from_iso_week_date(i32::MAX, 1, Weekday::Mon), None);
        assert_eq!(Date::from_iso_week_date(i32::MIN, 1, Weekday::Mon), None);
        assert_eq!(IsoWeek::new(262_144, 1), None);
        assert_eq!(IsoWeek::new(-262_145, 52), None);
        assert_eq!(IsoWeek::new(i32::MAX, 1), None);
        assert_eq!(IsoWeek::new(i32::MIN, 1), None);
    }

    #[test]
    fn iso_week_edge_dates_are_exact() {
        // 262142-12-31 is a Monday in 262143-W01; Tuesday to Sunday of that
        // week are past the range.
        let last = Date::from_ymd(262_142, 12, 31).unwrap();
        assert_eq!(last.weekday(), Weekday::Mon);
        assert_eq!(
            Date::from_iso_week_date(262_143, 1, Weekday::Mon),
            Some(last)
        );
        assert_eq!(Date::from_iso_week_date(262_143, 1, Weekday::Tue), None);
        assert_eq!(Date::from_iso_week_date(262_143, 1, Weekday::Sun), None);
        assert_eq!(
            IsoWeek::new(262_143, 1).unwrap().weekday(Weekday::Sun),
            None
        );
        // -262143-01-01 is a Thursday in -262143-W01; Monday to Wednesday of
        // that week are before the range.
        let first = Date::from_ymd(-262_143, 1, 1).unwrap();
        assert_eq!(first.weekday(), Weekday::Thu);
        assert_eq!(
            Date::from_iso_week_date(-262_143, 1, Weekday::Thu),
            Some(first)
        );
        assert_eq!(Date::from_iso_week_date(-262_143, 1, Weekday::Wed), None);
        assert_eq!(Date::from_iso_week_date(-262_143, 1, Weekday::Mon), None);
        // The week before that one is entirely before the range.
        assert_eq!(IsoWeek::new(-262_144, 52), None);
        assert_eq!(Date::from_iso_week_date(-262_144, 52, Weekday::Sun), None);
    }

    #[test]
    fn iso_week_parsing_and_formatting() {
        let new_year = Date::from_ymd(2023, 1, 1).unwrap();
        assert_eq!(new_year.format("%G-W%V-%u").unwrap(), "2022-W52-7");
        assert_eq!(new_year.format("%g-W%V-%w").unwrap(), "22-W52-0");
        assert_eq!(
            Date::parse_from_str("2022-W52-7", "%G-W%V-%u").unwrap(),
            new_year
        );
        assert_eq!(
            Date::parse_from_str("22-W52-7", "%g-W%V-%u").unwrap(),
            new_year
        );
        assert_eq!(
            Date::parse_from_str("2022-W52-Sun", "%G-W%V-%a").unwrap(),
            new_year
        );
        assert_eq!(
            Date::parse_from_str("2022-W52-0", "%G-W%V-%w").unwrap(),
            new_year
        );

        let sunday = Date::from_ymd(2024, 1, 7).unwrap();
        assert_eq!(
            Date::parse_from_str("2024-W01-0", "%G-W%V-%w").unwrap(),
            sunday
        );
        let date_time =
            crate::NaiveDateTime::parse_from_str("2022-W52-7 12:34", "%G-W%V-%u %H:%M").unwrap();
        assert_eq!(
            date_time,
            crate::NaiveDateTime::new(new_year, Time::from_hms_nano(12, 34, 0, 0).unwrap())
        );
        assert!(Date::parse_from_str("2024-W53-1", "%G-W%V-%u").is_err());
        assert!(Date::parse_from_str("2024-W01", "%G-W%V").is_err());
        assert!(Date::parse_from_str("2024-W01-1 2023", "%G-W%V-%u %Y").is_err());
    }

    #[test]
    fn iso_week_parsing_at_the_range_edges() {
        let first = Date::from_ymd(-262_143, 1, 1).unwrap();
        let last = Date::from_ymd(262_142, 12, 31).unwrap();
        assert_eq!(first.format("%G-W%V-%u").unwrap(), "-262143-W01-4");
        assert_eq!(
            Date::parse_from_str("-262143-W01-4", "%G-W%V-%u").unwrap(),
            first
        );
        assert!(Date::parse_from_str("-262143-W01-1", "%G-W%V-%u").is_err());
        assert_eq!(last.format("%G-W%V-%u").unwrap(), "+262143-W01-1");
        assert_eq!(
            Date::parse_from_str("+262143-W01-1", "%G-W%V-%u").unwrap(),
            last
        );
        assert!(Date::parse_from_str("+262143-W01-2", "%G-W%V-%u").is_err());
        assert!(Date::parse_from_str("+262144-W01-1", "%G-W%V-%u").is_err());
    }

    fn rand64(state: &mut u64) -> u64 {
        *state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        *state
    }

    #[test]
    fn calendar_boundary_invariants() {
        let mut state = 0x0BAD_F00D_DEAD_BEEF;
        let min = Date::from_ymd(MIN_YEAR as i32, 1, 1)
            .unwrap()
            .days_since_epoch();
        let max = Date::from_ymd(MAX_YEAR as i32, 12, 31)
            .unwrap()
            .days_since_epoch();
        let months = |d: Date| d.year() as i64 * 12 + d.month() as i64 - 1;

        for _ in 0..50_000 {
            let days = (rand64(&mut state) as i64).rem_euclid(max - min + 1) + min;
            let d = Date::from_days_since_epoch(days).unwrap();
            let target = Weekday::from_monday0((rand64(&mut state) % 7) as i64);

            // Weekday: truncation goes back at most six days; rounding takes the
            // nearer direction, which is unique because a week has seven days.
            let current = d.weekday().num_days_from_monday() as i64;
            let want = target.num_days_from_monday() as i64;
            let forward = (want - current).rem_euclid(7);
            let back = if forward == 0 { 0 } else { 7 - forward };
            let nearest = if forward <= back {
                d.checked_add_days(forward)
            } else {
                d.checked_add_days(-back)
            };
            assert_eq!(
                d.round_to_weekday(target),
                nearest,
                "round_to_weekday({d}, {target})"
            );
            assert_eq!(
                d.trunc_to_weekday(target),
                d.checked_add_days(-back),
                "trunc_to_weekday({d}, {target})"
            );
            if let Some(t) = d.trunc_to_weekday(target) {
                assert_eq!(t.weekday(), target);
                assert!(t <= d);
                assert!(d.days_since(t) < 7);
                assert_eq!(t.trunc_to_weekday(target), Some(t));
                assert_eq!(t.round_to_weekday(target), Some(t));
            }
            if let Some(r) = nearest {
                assert_eq!(r.weekday(), target);
                assert!(r.days_since(d).abs() <= 3);
                assert_eq!(r.round_to_weekday(target), Some(r));
                assert_eq!(r.trunc_to_weekday(target), Some(r));
            }

            // Month: the nearer month start wins, and a midpoint goes later. When
            // that later month is out of range there is no nearest representable
            // start, so the result is `None` rather than the farther month.
            let first = d.trunc_to_month();
            assert_eq!(first.day(), 1);
            assert_eq!((first.year(), first.month()), (d.year(), d.month()));
            assert!(first <= d);
            assert_eq!(first.trunc_to_month(), first);
            assert_eq!(first.round_to_month(), Some(first));

            let day = d.day() as i64;
            let len = crate::civil::days_in_month(d.year() as i64, d.month() as i64);
            let to_first = day - 1;
            let to_next = len - day + 1;
            let expected = if to_next <= to_first {
                first.checked_add_months(1)
            } else {
                Some(first)
            };
            assert_eq!(d.round_to_month(), expected, "round_to_month({d})");
            if let Some(rounded) = expected {
                assert_eq!(rounded.day(), 1);
                assert!(rounded.days_since(d).abs() <= 15);
                assert!((months(rounded) - months(d)).abs() <= 1);
                assert_eq!(rounded.round_to_month(), Some(rounded));
                assert_eq!(rounded.trunc_to_month(), rounded);
            }
        }
    }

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
    fn calendar_rounding() {
        let monday = Date::from_ymd(2024, 1, 1).unwrap();
        assert_eq!(monday.weekday(), Weekday::Mon);
        assert_eq!(monday.round_to_weekday(Weekday::Mon), Some(monday));
        assert_eq!(monday.trunc_to_weekday(Weekday::Mon), Some(monday));
        assert_eq!(
            monday.round_to_weekday(Weekday::Thu),
            Date::from_ymd(2024, 1, 4)
        );
        assert_eq!(
            monday.round_to_weekday(Weekday::Fri),
            Date::from_ymd(2023, 12, 29)
        );
        assert_eq!(
            monday.round_to_weekday(Weekday::Sun),
            Date::from_ymd(2023, 12, 31)
        );
        assert_eq!(
            monday.trunc_to_weekday(Weekday::Fri),
            Date::from_ymd(2023, 12, 29)
        );
        assert_eq!(
            monday.trunc_to_weekday(Weekday::Sun),
            Date::from_ymd(2023, 12, 31)
        );

        let jan = Date::from_ymd(2024, 1, 31).unwrap();
        assert_eq!(jan.trunc_to_month(), Date::from_ymd(2024, 1, 1).unwrap());
        assert_eq!(jan.round_to_month(), Date::from_ymd(2024, 2, 1));
        assert_eq!(
            Date::from_ymd(2024, 1, 15).unwrap().round_to_month(),
            Date::from_ymd(2024, 1, 1)
        );
        assert_eq!(
            Date::from_ymd(2024, 1, 17).unwrap().round_to_month(),
            Date::from_ymd(2024, 2, 1)
        );
        assert_eq!(
            Date::from_ymd(2024, 2, 15).unwrap().round_to_month(),
            Date::from_ymd(2024, 2, 1)
        );
        // A 28-day February has a tie on the 15th, and April a tie on the 16th;
        // both go to the later month.
        assert_eq!(
            Date::from_ymd(2023, 2, 15).unwrap().round_to_month(),
            Date::from_ymd(2023, 3, 1)
        );
        assert_eq!(
            Date::from_ymd(2024, 4, 16).unwrap().round_to_month(),
            Date::from_ymd(2024, 5, 1)
        );

        let last = Date::from_ymd(MAX_YEAR as i32, 12, 31).unwrap();
        assert_eq!(
            last.trunc_to_month(),
            Date::from_ymd(MAX_YEAR as i32, 12, 1).unwrap()
        );
        assert_eq!(last.round_to_month(), None);
        let ahead = Weekday::from_monday0(last.weekday().num_days_from_monday() as i64 + 3);
        assert_eq!(last.round_to_weekday(ahead), None);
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
