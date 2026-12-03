//! Calendar systems other than Gregorian.
//!
//! Every type here converts through [`Date`], so a calendar date and its
//! Gregorian date always denote the same day: the conversion is exact and no
//! day is skipped. Years are the calendar's own year numbers, except
//! [`JapaneseEra`], which pairs a Gregorian year with an era; `Julian` follows
//! astronomical numbering, where year 0 exists and `-1` is 2 BC, as [`Date`]
//! does.
//!
//! ```
//! use kaal::calendar::{BikramSambat, Calendar, Julian};
//!
//! let bs = BikramSambat::from_gregorian(kaal::Date::from_ymd(2024, 4, 13).unwrap()).unwrap();
//! assert_eq!((bs.year(), bs.month(), bs.day()), (2081, 1, 1));
//! assert_eq!(bs.to_gregorian().unwrap().to_string(), "2024-04-13");
//!
//! let julian = Julian::from_ymd(2024, 3, 31).unwrap();
//! assert_eq!(julian.to_gregorian().unwrap().to_string(), "2024-04-13");
//! ```
//!
//! Supported: [`Julian`], [`Buddhist`] (Thai Buddhist Era), [`Minguo`]
//! (Republic of China), [`JapaneseEra`] (Taishō to Reiwa), [`BikramSambat`]
//! (Nepal, BS 1975 to 2100), the tabular [`Islamic`] and [`IslamicAstronomical`]
//! calendars, the Persian Solar Hijri calendar under the 33-year arithmetic
//! rule, and the Chinese lunisolar calendar (1901 to 2100, with leap months). The Hebrew calendar is not covered, because it needs data this
//! crate does not carry.

mod bikram_sambat_data;
mod chinese;

pub use chinese::Chinese;

use crate::Date;
use crate::error::ParseError;
use core::fmt;
use core::str::FromStr;

/// A date in a calendar other than Gregorian.
///
/// The two directions are exact inverses on every representable day: if
/// `calendar.to_gregorian()` is `Some(d)`, then `Self::from_gregorian(d)`
/// returns the original value. Calendars with variants are split into separate
/// types, so this holds for each of them.
pub trait Calendar {
    /// The Gregorian date for this calendar date, or `None` when the date does
    /// not exist or falls outside the representable range.
    fn to_gregorian(&self) -> Option<Date>;

    /// This calendar's date for `date`, or `None` when the calendar does not
    /// cover that day.
    fn from_gregorian(date: Date) -> Option<Self>
    where
        Self: Sized;
}

/// Days between 1970-01-01 and Julian day number 0, as a day number.
const JULIAN_DAY_OF_UNIX_EPOCH: i64 = 2_440_588;

/// Writes a year the way [`Date`] does: four digits, a sign outside 0..=9999.
fn write_year(f: &mut fmt::Formatter<'_>, year: i32) -> fmt::Result {
    let year = year as i64;
    if (0..=9999).contains(&year) {
        write!(f, "{year:04}")
    } else if year < 0 {
        write!(f, "-{:04}", -year)
    } else {
        write!(f, "+{year:05}")
    }
}

/// A date in the proleptic Julian calendar.
///
/// Years use astronomical numbering, so `0` is 1 BC and `-1` is 2 BC. Leap
/// years are every fourth year, including 1900 (which the Gregorian calendar
/// skips), which is why the calendars differ by 13 days between 1900 and 2100.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Julian {
    year: i32,
    month: u32,
    day: u32,
}

impl Julian {
    /// Builds a Julian date; `None` when the day does not exist in that month or
    /// the Gregorian equivalent is outside the representable range.
    pub fn from_ymd(year: i32, month: u32, day: u32) -> Option<Julian> {
        let date = Julian { year, month, day };
        date.to_gregorian().map(|_| date)
    }

    /// The year.
    pub fn year(&self) -> i32 {
        self.year
    }

    /// The month, 1 to 12.
    pub fn month(&self) -> u32 {
        self.month
    }

    /// The day of the month.
    pub fn day(&self) -> u32 {
        self.day
    }

    /// The Julian day number, or `None` for an impossible date.
    fn julian_day(&self) -> Option<i64> {
        if !(1..=12).contains(&self.month) || self.day < 1 {
            return None;
        }
        if self.day as i64 > julian_days_in_month(self.year as i64, self.month as i64) {
            return None;
        }
        let month = self.month as i64;
        let year = self.year as i64;
        let a = (14 - month).div_euclid(12);
        let y = year + 4800 - a;
        let m = month + 12 * a - 3;
        Some(self.day as i64 + (153 * m + 2).div_euclid(5) + 365 * y + y.div_euclid(4) - 32_083)
    }
}

impl Calendar for Julian {
    fn to_gregorian(&self) -> Option<Date> {
        Date::from_days_since_epoch(self.julian_day()? - JULIAN_DAY_OF_UNIX_EPOCH)
    }

    fn from_gregorian(date: Date) -> Option<Julian> {
        let julian = date.days_since_epoch() + JULIAN_DAY_OF_UNIX_EPOCH;
        let c = julian + 32_082;
        let d = (4 * c + 3).div_euclid(1461);
        let e = c - (1461 * d).div_euclid(4);
        let m = (5 * e + 2).div_euclid(153);
        let day = (e - (153 * m + 2).div_euclid(5) + 1) as u32;
        let month = (m + 3 - 12 * m.div_euclid(10)) as u32;
        let year = d - 4800 + m.div_euclid(10);
        Some(Julian {
            year: i32::try_from(year).ok()?,
            month,
            day,
        })
    }
}

impl fmt::Display for Julian {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_year(f, self.year)?;
        write!(f, "-{:02}-{:02}", self.month, self.day)
    }
}

fn julian_days_in_month(year: i64, month: i64) -> i64 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ if year.rem_euclid(4) == 0 => 29,
        _ => 28,
    }
}

/// A date in the Thai Buddhist Era calendar.
///
/// The calendar is the Gregorian one with the year counted from the Buddha's
/// passing, 543 years earlier: `2567-04-13` is `2024-04-13`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Buddhist {
    year: i32,
    month: u32,
    day: u32,
}

impl Buddhist {
    /// Builds a Buddhist date; `None` when the day does not exist in that month
    /// or the Gregorian equivalent is outside the representable range.
    pub fn from_ymd(year: i32, month: u32, day: u32) -> Option<Buddhist> {
        let date = Buddhist { year, month, day };
        date.to_gregorian().map(|_| date)
    }

    /// The year.
    pub fn year(&self) -> i32 {
        self.year
    }

    /// The month, 1 to 12.
    pub fn month(&self) -> u32 {
        self.month
    }

    /// The day of the month.
    pub fn day(&self) -> u32 {
        self.day
    }
}

impl Calendar for Buddhist {
    fn to_gregorian(&self) -> Option<Date> {
        Date::from_ymd(self.year.checked_sub(543)?, self.month, self.day)
    }

    fn from_gregorian(date: Date) -> Option<Buddhist> {
        Some(Buddhist {
            year: date.year().checked_add(543)?,
            month: date.month(),
            day: date.day(),
        })
    }
}

impl fmt::Display for Buddhist {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_year(f, self.year)?;
        write!(f, "-{:02}-{:02}", self.month, self.day)
    }
}

/// A date in the Minguo (Republic of China) calendar.
///
/// The year is the Gregorian year minus 1911, so `113-04-13` is `2024-04-13`.
/// Dates before 1912-01-01 have no Minguo equivalent.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Minguo {
    year: i32,
    month: u32,
    day: u32,
}

impl Minguo {
    /// Builds a Minguo date; `None` when the year is before 1, the day does not
    /// exist in that month, or the Gregorian equivalent is out of range.
    pub fn from_ymd(year: i32, month: u32, day: u32) -> Option<Minguo> {
        if year < 1 {
            return None;
        }
        let date = Minguo { year, month, day };
        date.to_gregorian().map(|_| date)
    }

    /// The year.
    pub fn year(&self) -> i32 {
        self.year
    }

    /// The month, 1 to 12.
    pub fn month(&self) -> u32 {
        self.month
    }

    /// The day of the month.
    pub fn day(&self) -> u32 {
        self.day
    }
}

impl Calendar for Minguo {
    fn to_gregorian(&self) -> Option<Date> {
        Date::from_ymd(self.year.checked_add(1911)?, self.month, self.day)
    }

    fn from_gregorian(date: Date) -> Option<Minguo> {
        let year = date.year().checked_sub(1911)?;
        if year < 1 {
            return None;
        }
        Some(Minguo {
            year,
            month: date.month(),
            day: date.day(),
        })
    }
}

impl fmt::Display for Minguo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_year(f, self.year)?;
        write!(f, "-{:02}-{:02}", self.month, self.day)
    }
}

/// A Japanese era name.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Era {
    /// Taishō, from 1912-07-30.
    Taisho,
    /// Shōwa, from 1926-12-25.
    Showa,
    /// Heisei, from 1989-01-08.
    Heisei,
    /// Reiwa, from 2019-05-01.
    Reiwa,
}

impl Era {
    /// The era name.
    pub const fn name(self) -> &'static str {
        match self {
            Era::Taisho => "Taishō",
            Era::Showa => "Shōwa",
            Era::Heisei => "Heisei",
            Era::Reiwa => "Reiwa",
        }
    }

    /// The Gregorian date the era began, as `(year, month, day)`.
    const fn start(self) -> (i32, u32, u32) {
        match self {
            Era::Taisho => (1912, 7, 30),
            Era::Showa => (1926, 12, 25),
            Era::Heisei => (1989, 1, 8),
            Era::Reiwa => (2019, 5, 1),
        }
    }

    const fn next(self) -> Option<Era> {
        match self {
            Era::Taisho => Some(Era::Showa),
            Era::Showa => Some(Era::Heisei),
            Era::Heisei => Some(Era::Reiwa),
            Era::Reiwa => None,
        }
    }
}

impl fmt::Display for Era {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// The first Gregorian date of an era. The starts are fixed values, so this
/// cannot fail.
fn era_start(era: Era) -> Date {
    let (year, month, day) = era.start();
    Date::from_ymd(year, month, day).expect("era start is a valid Gregorian date")
}

/// A date in the Japanese era calendar, Taishō onward.
///
/// The year counts from the start of the era, and the month and day are the
/// Gregorian ones: `Reiwa 6-04-13` is `2024-04-13`. Dates before 1912-07-30
/// have no era here. The Meiji era is left out because its first years are
/// lunisolar and start dates differ between conventions.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct JapaneseEra {
    era: Era,
    year: u32,
    month: u32,
    day: u32,
}

impl JapaneseEra {
    /// Builds an era date; `None` when year 1 starts before the era did, the
    /// date belongs to the following era, or the day does not exist.
    pub fn from_ymd(era: Era, year: u32, month: u32, day: u32) -> Option<JapaneseEra> {
        if year == 0 {
            return None;
        }
        let date = JapaneseEra {
            era,
            year,
            month,
            day,
        };
        date.to_gregorian().map(|_| date)
    }

    /// The era.
    pub fn era(&self) -> Era {
        self.era
    }

    /// The year within the era, starting at 1.
    pub fn year(&self) -> u32 {
        self.year
    }

    /// The month, 1 to 12.
    pub fn month(&self) -> u32 {
        self.month
    }

    /// The day of the month.
    pub fn day(&self) -> u32 {
        self.day
    }
}

impl Calendar for JapaneseEra {
    fn to_gregorian(&self) -> Option<Date> {
        let (start_year, _, _) = self.era.start();
        let year = i32::try_from((start_year as i64).checked_add(self.year as i64 - 1)?).ok()?;
        let date = Date::from_ymd(year, self.month, self.day)?;
        let start = era_start(self.era);
        let next = self.era.next().map(era_start);
        if date < start || next.is_some_and(|next| date >= next) {
            return None;
        }
        Some(date)
    }

    fn from_gregorian(date: Date) -> Option<JapaneseEra> {
        let eras = [Era::Reiwa, Era::Heisei, Era::Showa, Era::Taisho];
        let era = *eras.iter().find(|&&era| date >= era_start(era))?;
        let start = era_start(era);
        Some(JapaneseEra {
            era,
            year: (date.year() - start.year() + 1) as u32,
            month: date.month(),
            day: date.day(),
        })
    }
}

impl fmt::Display for JapaneseEra {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} {}-{:02}-{:02}",
            self.era.name(),
            self.year,
            self.month,
            self.day
        )
    }
}

/// English month names, Baisakh to Chaitra.
pub const MONTH_NAMES: [&str; 12] = [
    "Baisakh", "Jestha", "Ashar", "Shrawan", "Bhadra", "Ashwin", "Kartik", "Mangsir", "Poush",
    "Magh", "Falgun", "Chaitra",
];

/// Nepali month names in Devanagari, Baisakh to Chaitra.
pub const MONTH_NAMES_NEPALI: [&str; 12] = [
    "बैशाख",
    "जेठ",
    "असार",
    "श्रावण",
    "भदौ",
    "असोज",
    "कार्तिक",
    "मंसिर",
    "पौष",
    "माघ",
    "फाल्गुन",
    "चैत",
];

/// Other spellings accepted when parsing, indexed by month.
const MONTH_ALIASES: [&[&str]; 12] = [
    &["Baishakh"],
    &["Jetha"],
    &["Ashadh", "Ashad", "Asar"],
    &["Sawan", "Shravan", "साउन"],
    &["Bhada"],
    &["Asoj", "Ashoj", "Ashvin"],
    &["Kartika"],
    &["Marga"],
    &["Pus", "Push"],
    &["Magha"],
    &["Phalgun", "Fagun", "फागुन"],
    &["Chait", "चैत्र"],
];

/// Julian day number of the day before 1 Muharram 1 AH in the civil epoch.
const CIVIL_EPOCH_JDN: i64 = 1_948_439;

/// Julian day number of the day before 1 Muharram 1 AH in the astronomical
/// epoch, one day before the civil epoch.
const ASTRONOMICAL_EPOCH_JDN: i64 = 1_948_438;

/// A date in the tabular (arithmetic) Islamic calendar, civil epoch.
///
/// The year has 12 lunar months of 30 and 29 days, and 11 of every 30 years are
/// leap years with an extra day in Dhu al-Hijjah. This is the arithmetic
/// calendar, not the observed Umm al-Qura calendar, so a date can differ by a
/// day from the calendar actually used in Saudi Arabia.
///
/// 1 Muharram 1 AH is Friday 16 July 622 (Julian). [`IslamicAstronomical`] is
/// the same arithmetic with an epoch one day earlier.
///
/// Years count from the Hijra, months run Muharram (1) to Dhu al-Hijjah (12):
/// `1445-09-01` (Ramadan) is `2024-03-11`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Islamic {
    year: i32,
    month: u32,
    day: u32,
}

impl Islamic {
    /// Builds a civil-epoch Islamic date; `None` when the year is before 1, the
    /// day does not exist in that month, or the Gregorian equivalent is out of
    /// range.
    pub fn from_ymd(year: i32, month: u32, day: u32) -> Option<Islamic> {
        let date = Islamic { year, month, day };
        date.to_gregorian().map(|_| date)
    }

    /// The year.
    pub fn year(&self) -> i32 {
        self.year
    }

    /// The month, 1 (Muharram) to 12 (Dhu al-Hijjah).
    pub fn month(&self) -> u32 {
        self.month
    }

    /// The day of the month.
    pub fn day(&self) -> u32 {
        self.day
    }
}

impl Calendar for Islamic {
    fn to_gregorian(&self) -> Option<Date> {
        islamic_to_gregorian(CIVIL_EPOCH_JDN, self.year, self.month, self.day)
    }

    fn from_gregorian(date: Date) -> Option<Islamic> {
        let (year, month, day) = islamic_from_gregorian(CIVIL_EPOCH_JDN, date)?;
        Some(Islamic { year, month, day })
    }
}

impl fmt::Display for Islamic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_year(f, self.year)?;
        write!(f, "-{:02}-{:02}", self.month, self.day)
    }
}

/// A date in the tabular (arithmetic) Islamic calendar, astronomical epoch.
///
/// The arithmetic is the same as [`Islamic`], but 1 Muharram 1 AH is Thursday
/// 15 July 622 (Julian), one day earlier, so a given Gregorian day has a date
/// one day later than the civil epoch.
///
/// `1445-09-01` (Ramadan) is `2024-03-10`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct IslamicAstronomical {
    year: i32,
    month: u32,
    day: u32,
}

impl IslamicAstronomical {
    /// Builds an astronomical-epoch Islamic date; `None` when the year is before
    /// 1, the day does not exist in that month, or the Gregorian equivalent is
    /// out of range.
    pub fn from_ymd(year: i32, month: u32, day: u32) -> Option<IslamicAstronomical> {
        let date = IslamicAstronomical { year, month, day };
        date.to_gregorian().map(|_| date)
    }

    /// The year.
    pub fn year(&self) -> i32 {
        self.year
    }

    /// The month, 1 (Muharram) to 12 (Dhu al-Hijjah).
    pub fn month(&self) -> u32 {
        self.month
    }

    /// The day of the month.
    pub fn day(&self) -> u32 {
        self.day
    }
}

impl Calendar for IslamicAstronomical {
    fn to_gregorian(&self) -> Option<Date> {
        islamic_to_gregorian(ASTRONOMICAL_EPOCH_JDN, self.year, self.month, self.day)
    }

    fn from_gregorian(date: Date) -> Option<IslamicAstronomical> {
        let (year, month, day) = islamic_from_gregorian(ASTRONOMICAL_EPOCH_JDN, date)?;
        Some(IslamicAstronomical { year, month, day })
    }
}

impl fmt::Display for IslamicAstronomical {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_year(f, self.year)?;
        write!(f, "-{:02}-{:02}", self.month, self.day)
    }
}

fn islamic_to_gregorian(epoch_jdn: i64, year: i32, month: u32, day: u32) -> Option<Date> {
    if year < 1 || !(1..=12).contains(&month) || day < 1 {
        return None;
    }
    if day as i64 > islamic_days_in_month(year as i64, month as i64) {
        return None;
    }
    let jdn = islamic_jdn(epoch_jdn, year as i64, month as i64, day as i64);
    Date::from_days_since_epoch(jdn - JULIAN_DAY_OF_UNIX_EPOCH)
}

fn islamic_from_gregorian(epoch_jdn: i64, date: Date) -> Option<(i32, u32, u32)> {
    let jdn = date.days_since_epoch() + JULIAN_DAY_OF_UNIX_EPOCH;
    if jdn <= epoch_jdn {
        return None;
    }
    let (year, month, day) = islamic_from_jdn(epoch_jdn, jdn);
    Some((
        i32::try_from(year).ok()?,
        u32::try_from(month).ok()?,
        u32::try_from(day).ok()?,
    ))
}

fn islamic_jdn(epoch_jdn: i64, year: i64, month: i64, day: i64) -> i64 {
    let months = (59 * (month - 1) + 1).div_euclid(2);
    epoch_jdn + day + months + (year - 1) * 354 + (3 + 11 * year).div_euclid(30)
}

fn islamic_from_jdn(epoch_jdn: i64, jdn: i64) -> (i64, i64, i64) {
    let days = jdn - epoch_jdn;
    let mut year = (30 * days - 1).div_euclid(10_631) + 1;
    let mut offset = days - (islamic_jdn(epoch_jdn, year, 1, 1) - epoch_jdn);
    while offset < 0 {
        year -= 1;
        offset = days - (islamic_jdn(epoch_jdn, year, 1, 1) - epoch_jdn);
    }
    let mut month = 1;
    while month < 12 {
        let length = if month % 2 == 1 { 30 } else { 29 };
        if offset < length {
            break;
        }
        offset -= length;
        month += 1;
    }
    (year, month, offset + 1)
}

fn islamic_leap(year: i64) -> bool {
    (14 + 11 * year).rem_euclid(30) < 11
}

fn islamic_days_in_month(year: i64, month: i64) -> i64 {
    match month {
        12 => {
            if islamic_leap(year) {
                30
            } else {
                29
            }
        }
        month if month % 2 == 1 => 30,
        _ => 29,
    }
}

/// Julian day number of 1 Farvardin 1 AP in this rule: 21 March 622 (proleptic
/// Gregorian). With this epoch the 33-year rule reproduces the official new-year
/// day (1 Farvardin) for 1395 to 1404 (2016 to 2025).
const PERSIAN_EPOCH_JDN: i64 = 1_948_320;

/// Leap years in the 33-year arithmetic cycle, by year modulo 33.
const PERSIAN_LEAP_RESIDUES: [i64; 8] = [1, 5, 9, 13, 17, 22, 26, 30];

/// A date in the Persian Solar Hijri calendar, using the 33-year arithmetic
/// rule.
///
/// The arithmetic year starts on a fixed new-year day that approximates the
/// vernal equinox. The first six months have 31 days, the next five 30, and
/// Esfand 29, or 30 in a leap year. Leap years are the years whose remainder
/// modulo 33 is 1, 5, 9, 13, 17, 22, 26 or 30.
///
/// This is the arithmetic rule, not the astronomical calendar that Iran
/// publishes. It gives the official 1 Farvardin for the years checked (1395 to
/// 1404, 2016 to 2025; 1 Farvardin 1403 is 2024-03-20), but an arithmetic rule
/// can differ from the astronomical one by a day in some years far from the
/// present.
///
/// `1403-01-01` is the first day of the year 1403.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Persian {
    year: i32,
    month: u32,
    day: u32,
}

impl Persian {
    /// Builds a Persian date; `None` when the year is before 1, the day does not
    /// exist in that month, or the Gregorian equivalent is out of range.
    pub fn from_ymd(year: i32, month: u32, day: u32) -> Option<Persian> {
        let date = Persian { year, month, day };
        date.to_gregorian().map(|_| date)
    }

    /// The year.
    pub fn year(&self) -> i32 {
        self.year
    }

    /// The month, 1 (Farvardin) to 12 (Esfand).
    pub fn month(&self) -> u32 {
        self.month
    }

    /// The day of the month.
    pub fn day(&self) -> u32 {
        self.day
    }
}

impl Calendar for Persian {
    fn to_gregorian(&self) -> Option<Date> {
        if self.year < 1 || !(1..=12).contains(&self.month) || self.day < 1 {
            return None;
        }
        if self.day as i64 > persian_days_in_month(self.year as i64, self.month as i64) {
            return None;
        }
        let day_of_year = if self.month <= 7 {
            (self.month as i64 - 1) * 31
        } else {
            186 + (self.month as i64 - 7) * 30
        };
        let jdn = persian_start(self.year as i64) + day_of_year + self.day as i64 - 1;
        Date::from_days_since_epoch(jdn - JULIAN_DAY_OF_UNIX_EPOCH)
    }

    fn from_gregorian(date: Date) -> Option<Persian> {
        let jdn = date.days_since_epoch() + JULIAN_DAY_OF_UNIX_EPOCH;
        if jdn < PERSIAN_EPOCH_JDN {
            return None;
        }
        let mut year = (jdn - PERSIAN_EPOCH_JDN) * 33 / 12_053 + 1;
        while persian_start(year) > jdn {
            year -= 1;
        }
        while persian_start(year + 1) <= jdn {
            year += 1;
        }
        let offset = jdn - persian_start(year);
        let (month, day) = if offset < 186 {
            (offset / 31 + 1, offset % 31 + 1)
        } else {
            let rest = offset - 186;
            (rest / 30 + 7, rest % 30 + 1)
        };
        Some(Persian {
            year: i32::try_from(year).ok()?,
            month: month as u32,
            day: day as u32,
        })
    }
}

impl fmt::Display for Persian {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_year(f, self.year)?;
        write!(f, "-{:02}-{:02}", self.month, self.day)
    }
}

fn persian_leap(year: i64) -> bool {
    PERSIAN_LEAP_RESIDUES.contains(&year.rem_euclid(33))
}

/// Leap days in the years before `year`.
fn persian_leaps_before(year: i64) -> i64 {
    let years = year - 1;
    let cycles = years.div_euclid(33);
    let rest = years.rem_euclid(33);
    let extra = PERSIAN_LEAP_RESIDUES
        .iter()
        .filter(|&&residue| residue <= rest)
        .count() as i64;
    8 * cycles + extra
}

fn persian_start(year: i64) -> i64 {
    PERSIAN_EPOCH_JDN + 365 * (year - 1) + persian_leaps_before(year)
}

fn persian_days_in_month(year: i64, month: i64) -> i64 {
    match month {
        1..=6 => 31,
        7..=11 => 30,
        _ => {
            if persian_leap(year) {
                30
            } else {
                29
            }
        }
    }
}

/// A date in the Bikram Sambat (Nepali) calendar.
///
/// Months are solar and start at the sun's passage into a zodiac sign, so their
/// length varies from year to year between 29 and 32 days and cannot be
/// computed: this crate carries the published table for BS 1975 to 2100
/// (1918-04-13 to 2044-04-12), from the Nepal Panchanga Nirnayak Samiti values
/// as published by `nepali-datetime` (MIT). Outside that range the conversions
/// return `None`.
///
/// The year is the Bikram Sambat year and months run Baisakh (1) to Chaitra
/// (12): `2081-01-01` is `2024-04-13`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct BikramSambat {
    year: i32,
    month: u32,
    day: u32,
}

impl BikramSambat {
    /// The first BS year covered, 1975.
    pub const FIRST_YEAR: i32 = bikram_sambat_data::FIRST_YEAR;

    /// The last BS year covered, 2100.
    pub const LAST_YEAR: i32 = bikram_sambat_data::LAST_YEAR;

    /// Builds a BS date; `None` outside [`BikramSambat::FIRST_YEAR`] to
    /// [`BikramSambat::LAST_YEAR`] or when the day does not exist in that month.
    pub fn from_ymd(year: i32, month: u32, day: u32) -> Option<BikramSambat> {
        let date = BikramSambat { year, month, day };
        date.to_gregorian().map(|_| date)
    }

    /// The year.
    pub fn year(&self) -> i32 {
        self.year
    }

    /// The month, 1 (Baisakh) to 12 (Chaitra).
    pub fn month(&self) -> u32 {
        self.month
    }

    /// The day of the month.
    pub fn day(&self) -> u32 {
        self.day
    }

    /// The English month name.
    pub fn month_name(&self) -> &'static str {
        MONTH_NAMES[(self.month - 1) as usize]
    }

    /// The Nepali month name in Devanagari.
    pub fn month_name_nepali(&self) -> &'static str {
        MONTH_NAMES_NEPALI[(self.month - 1) as usize]
    }

    /// Parses a Bikram Sambat date.
    ///
    /// Accepts `2081-01-15`, `2081/1/15`, `2081.01.15`, `2081 01 15`,
    /// `2081 Baisakh 15`, `15 Baisakh 2081`, Devanagari digits
    /// (`२०८१-०१-१५`), Nepali month names (`१५ बैशाख २०८१`) and common
    /// spellings such as `Baishakh`, `Asoj` and `साउन`.
    ///
    /// ```
    /// use kaal::calendar::BikramSambat;
    ///
    /// let date: BikramSambat = "२०८१-०१-१५".parse().unwrap();
    /// assert_eq!((date.year(), date.month(), date.day()), (2081, 1, 15));
    /// assert_eq!("१५ बैशाख २०८१".parse::<BikramSambat>().unwrap(), date);
    /// ```
    pub fn parse(s: &str) -> Result<BikramSambat, ParseError> {
        parse_bikram_sambat(s)
    }
}

impl Calendar for BikramSambat {
    fn to_gregorian(&self) -> Option<Date> {
        let days = bikram_sambat_data::month_days(self.year)?;
        if !(1..=12).contains(&self.month) || self.day < 1 {
            return None;
        }
        if self.day > days[(self.month - 1) as usize] as u32 {
            return None;
        }
        let mut start = bikram_sambat_data::FIRST_DAY;
        for year in Self::FIRST_YEAR..self.year {
            start += bikram_sambat_data::year_len(year)? as i64;
        }
        for &days in &days[..(self.month - 1) as usize] {
            start += days as i64;
        }
        Date::from_days_since_epoch(start + self.day as i64 - 1)
    }

    fn from_gregorian(date: Date) -> Option<BikramSambat> {
        let days_since_epoch = date.days_since_epoch();
        let mut start = bikram_sambat_data::FIRST_DAY;
        if days_since_epoch < start {
            return None;
        }
        for year in Self::FIRST_YEAR..=Self::LAST_YEAR {
            let length = bikram_sambat_data::year_len(year)? as i64;
            if days_since_epoch < start + length {
                let mut offset = days_since_epoch - start;
                for (index, &days) in bikram_sambat_data::month_days(year)?.iter().enumerate() {
                    if offset < days as i64 {
                        return Some(BikramSambat {
                            year,
                            month: index as u32 + 1,
                            day: offset as u32 + 1,
                        });
                    }
                    offset -= days as i64;
                }
                return None;
            }
            start += length;
        }
        None
    }
}

impl fmt::Display for BikramSambat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_year(f, self.year)?;
        write!(f, "-{:02}-{:02}", self.month, self.day)
    }
}

impl FromStr for BikramSambat {
    type Err = ParseError;

    fn from_str(s: &str) -> Result<BikramSambat, ParseError> {
        parse_bikram_sambat(s)
    }
}

fn parse_bikram_sambat(s: &str) -> Result<BikramSambat, ParseError> {
    let mut tokens = s
        .split(|c: char| c.is_whitespace() || matches!(c, '-' | '/' | '.'))
        .filter(|token| !token.is_empty());
    let first = tokens.next().ok_or(ParseError::TOO_SHORT)?;
    let second = tokens.next().ok_or(ParseError::TOO_SHORT)?;
    let third = tokens.next().ok_or(ParseError::TOO_SHORT)?;
    if tokens.next().is_some() {
        return Err(ParseError::TOO_LONG);
    }

    // A four-digit field is the year, so both `2081 Baisakh 15` and
    // `15 Baisakh 2081` work.
    let (year, month, day) = match (number(first), number(third)) {
        (Some(year), _) if year >= 1000 => (year, second, third),
        (_, Some(year)) if year >= 1000 => (year, second, first),
        _ => return Err(ParseError::INVALID),
    };
    let month = match number(month) {
        Some(month @ 1..=12) => month,
        Some(_) => return Err(ParseError::OUT_OF_RANGE),
        None => month_from_name(month).ok_or(ParseError::INVALID)?,
    };
    let day = number(day).ok_or(ParseError::INVALID)?;
    let year = i32::try_from(year).map_err(|_| ParseError::OUT_OF_RANGE)?;
    BikramSambat::from_ymd(year, month, day).ok_or(ParseError::OUT_OF_RANGE)
}

/// ASCII or Devanagari digits.
fn number(token: &str) -> Option<u32> {
    if token.is_empty() {
        return None;
    }
    let mut value = 0u32;
    for c in token.chars() {
        let digit = match c {
            '0'..='9' => c as u32 - '0' as u32,
            '०'..='९' => c as u32 - '०' as u32,
            _ => return None,
        };
        value = value.checked_mul(10)?.checked_add(digit)?;
    }
    Some(value)
}

fn month_from_name(token: &str) -> Option<u32> {
    MONTH_NAMES
        .iter()
        .position(|name| name.eq_ignore_ascii_case(token))
        .or_else(|| MONTH_NAMES_NEPALI.iter().position(|name| *name == token))
        .or_else(|| {
            MONTH_ALIASES.iter().position(|aliases| {
                aliases
                    .iter()
                    .any(|alias| alias.eq_ignore_ascii_case(token))
            })
        })
        .map(|index| index as u32 + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(year: i32, month: u32, day: u32) -> Date {
        Date::from_ymd(year, month, day).unwrap()
    }

    #[test]
    fn julian_anchors() {
        // The Gregorian reform skipped 1582-10-05 to 1582-10-14.
        assert_eq!(
            Julian::from_ymd(1582, 10, 5).unwrap().to_gregorian(),
            Some(date(1582, 10, 15))
        );
        assert_eq!(
            Julian::from_gregorian(date(1582, 10, 15)),
            Julian::from_ymd(1582, 10, 5)
        );
        // 1900 is a Julian leap year but not a Gregorian one.
        assert_eq!(
            Julian::from_ymd(1900, 2, 17).unwrap().to_gregorian(),
            Some(date(1900, 3, 1))
        );
        assert_eq!(
            Julian::from_gregorian(date(1900, 3, 1)),
            Julian::from_ymd(1900, 2, 17)
        );
        assert_eq!(
            Julian::from_ymd(2000, 2, 17).unwrap().to_gregorian(),
            Some(date(2000, 3, 1))
        );
        assert_eq!(
            Julian::from_ymd(2024, 3, 31).unwrap().to_gregorian(),
            Some(date(2024, 4, 13))
        );
        assert_eq!(
            Julian::from_ymd(2024, 2, 29).unwrap().to_gregorian(),
            Some(date(2024, 3, 13))
        );
        // Julian 1900 is a leap year, unlike Gregorian 1900.
        assert_eq!(
            Julian::from_ymd(1900, 2, 29).unwrap().to_gregorian(),
            Some(date(1900, 3, 13))
        );
        assert_eq!(Julian::from_ymd(2023, 2, 29), None);
        assert_eq!(Julian::from_ymd(2024, 13, 1), None);
        assert_eq!(Julian::from_ymd(2024, 1, 0), None);
    }

    #[test]
    fn julian_roundtrips() {
        for days in (-80_000..80_000).step_by(97) {
            let gregorian = Date::from_days_since_epoch(days).unwrap();
            let julian = Julian::from_gregorian(gregorian).unwrap();
            assert_eq!(julian.to_gregorian(), Some(gregorian));
        }
    }

    #[test]
    fn buddhist_offsets() {
        assert_eq!(
            Buddhist::from_gregorian(date(2024, 4, 13)),
            Buddhist::from_ymd(2567, 4, 13)
        );
        assert_eq!(
            Buddhist::from_ymd(2567, 4, 13).unwrap().to_gregorian(),
            Some(date(2024, 4, 13))
        );
        assert_eq!(
            Buddhist::from_ymd(2567, 4, 13).unwrap().to_string(),
            "2567-04-13"
        );
        assert_eq!(Buddhist::from_ymd(2567, 2, 30), None);
        assert_eq!(Buddhist::from_ymd(2568, 2, 29), None);
        assert_eq!(
            Buddhist::from_ymd(2568, 2, 28).unwrap().to_gregorian(),
            Some(date(2025, 2, 28))
        );
    }

    #[test]
    fn minguo_offsets() {
        assert_eq!(
            Minguo::from_gregorian(date(1912, 1, 1)),
            Minguo::from_ymd(1, 1, 1)
        );
        assert_eq!(
            Minguo::from_gregorian(date(2024, 4, 13)),
            Minguo::from_ymd(113, 4, 13)
        );
        assert_eq!(Minguo::from_gregorian(date(1911, 12, 31)), None);
        assert_eq!(Minguo::from_ymd(0, 1, 1), None);
        assert_eq!(
            Minguo::from_ymd(113, 2, 29).unwrap().to_gregorian(),
            Some(date(2024, 2, 29))
        );
        assert_eq!(Minguo::from_ymd(113, 2, 30), None);
    }

    #[test]
    fn japanese_eras() {
        assert_eq!(
            JapaneseEra::from_gregorian(date(2019, 5, 1)),
            JapaneseEra::from_ymd(Era::Reiwa, 1, 5, 1)
        );
        assert_eq!(
            JapaneseEra::from_gregorian(date(2019, 4, 30)),
            JapaneseEra::from_ymd(Era::Heisei, 31, 4, 30)
        );
        assert_eq!(
            JapaneseEra::from_ymd(Era::Heisei, 31, 4, 30)
                .unwrap()
                .to_gregorian(),
            Some(date(2019, 4, 30))
        );
        assert_eq!(
            JapaneseEra::from_gregorian(date(1989, 1, 7)),
            JapaneseEra::from_ymd(Era::Showa, 64, 1, 7)
        );
        assert_eq!(
            JapaneseEra::from_gregorian(date(1989, 1, 8)),
            JapaneseEra::from_ymd(Era::Heisei, 1, 1, 8)
        );
        assert_eq!(
            JapaneseEra::from_gregorian(date(1926, 12, 25)),
            JapaneseEra::from_ymd(Era::Showa, 1, 12, 25)
        );
        assert_eq!(
            JapaneseEra::from_gregorian(date(1912, 7, 30)),
            JapaneseEra::from_ymd(Era::Taisho, 1, 7, 30)
        );
        assert_eq!(JapaneseEra::from_gregorian(date(1912, 7, 29)), None);
        // Year 1 cannot start before the era did, and a date past the next
        // era's start belongs to that era.
        assert_eq!(JapaneseEra::from_ymd(Era::Reiwa, 1, 4, 30), None);
        assert_eq!(JapaneseEra::from_ymd(Era::Heisei, 32, 1, 1), None);
        assert_eq!(JapaneseEra::from_ymd(Era::Reiwa, 0, 5, 1), None);
        assert_eq!(
            JapaneseEra::from_ymd(Era::Reiwa, 6, 4, 13)
                .unwrap()
                .to_string(),
            "Reiwa 6-04-13"
        );
    }

    #[test]
    fn bikram_sambat_anchors() {
        for (bs, gregorian) in [
            ((1975, 1, 1), (1918, 4, 13)),
            ((2000, 1, 1), (1943, 4, 14)),
            ((2080, 1, 1), (2023, 4, 14)),
            ((2081, 1, 1), (2024, 4, 13)),
            ((2082, 1, 1), (2025, 4, 14)),
            ((2083, 1, 1), (2026, 4, 14)),
            ((2084, 1, 1), (2027, 4, 14)),
        ] {
            let computed = BikramSambat::from_ymd(bs.0, bs.1, bs.2).unwrap();
            assert_eq!(
                computed.to_gregorian(),
                Some(date(gregorian.0, gregorian.1, gregorian.2))
            );
            assert_eq!(
                BikramSambat::from_gregorian(date(gregorian.0, gregorian.1, gregorian.2)),
                Some(computed)
            );
        }
        // Baisakh 2081 runs 31 days, and Chaitra 2083 starts on 2027-03-15.
        assert_eq!(
            BikramSambat::from_ymd(2081, 1, 31).unwrap().to_gregorian(),
            Some(date(2024, 5, 13))
        );
        assert_eq!(
            BikramSambat::from_ymd(2083, 12, 1).unwrap().to_gregorian(),
            Some(date(2027, 3, 15))
        );
        assert_eq!(
            BikramSambat::from_ymd(2081, 1, 1).unwrap().to_string(),
            "2081-01-01"
        );
        // The day before BS 2081 starts is the last day of BS 2080.
        assert_eq!(
            BikramSambat::from_gregorian(date(2024, 4, 12)),
            BikramSambat::from_ymd(2080, 12, 30)
        );
        assert_eq!(BikramSambat::from_gregorian(date(1918, 4, 12)), None);
        assert_eq!(BikramSambat::from_ymd(1974, 1, 1), None);
        assert_eq!(BikramSambat::from_ymd(2101, 1, 1), None);
        assert_eq!(BikramSambat::from_ymd(2081, 0, 1), None);
        assert_eq!(BikramSambat::from_ymd(2081, 13, 1), None);
        assert_eq!(BikramSambat::from_ymd(2081, 1, 0), None);
        assert_eq!(BikramSambat::from_ymd(2081, 1, 99), None);
    }

    #[test]
    fn bikram_sambat_roundtrips_every_day() {
        let mut days = bikram_sambat_data::FIRST_DAY;
        for year in BikramSambat::FIRST_YEAR..=BikramSambat::LAST_YEAR {
            for month in 1..=12u32 {
                let length = bikram_sambat_data::month_days(year).unwrap()[month as usize - 1];
                for day in 1..=length as u32 {
                    let bs = BikramSambat::from_ymd(year, month, day).unwrap();
                    let gregorian = bs.to_gregorian().unwrap();
                    assert_eq!(
                        BikramSambat::from_gregorian(gregorian),
                        Some(bs),
                        "{year}-{month}-{day}"
                    );
                    assert_eq!(gregorian.days_since_epoch(), days);
                    days += 1;
                }
            }
        }
        // The day after the table ends is the first one not covered.
        let after = Date::from_days_since_epoch(days).unwrap();
        assert_eq!(BikramSambat::from_gregorian(after), None);
    }

    #[test]
    fn bikram_sambat_month_names() {
        let baisakh = BikramSambat::from_ymd(2081, 1, 15).unwrap();
        assert_eq!(MONTH_NAMES.len(), 12);
        assert_eq!(MONTH_NAMES_NEPALI.len(), 12);
        assert_eq!(baisakh.month_name(), "Baisakh");
        assert_eq!(baisakh.month_name_nepali(), "बैशाख");
        assert_eq!(
            BikramSambat::from_ymd(2083, 12, 1).unwrap().month_name(),
            "Chaitra"
        );
        assert_eq!(
            BikramSambat::from_ymd(2081, 6, 1)
                .unwrap()
                .month_name_nepali(),
            "असोज"
        );
    }

    #[test]
    fn bikram_sambat_parsing() {
        let date = BikramSambat::from_ymd(2081, 1, 15).unwrap();
        for text in [
            "2081-01-15",
            "2081/1/15",
            "2081.01.15",
            "2081 01 15",
            "2081 Baisakh 15",
            "2081 Baishakh 15",
            "15 Baisakh 2081",
            "15 baisakh 2081",
            "२०८१-०१-१५",
            "२०८१/०१/१५",
            "१५ बैशाख २०८१",
            "2081 बैशाख 15",
        ] {
            assert_eq!(text.parse::<BikramSambat>().unwrap(), date, "{text}");
        }
        assert_eq!(
            BikramSambat::from_ymd(2081, 6, 1).unwrap().month_name(),
            "Ashwin"
        );
        assert_eq!(
            "1 Asoj 2081".parse::<BikramSambat>().unwrap(),
            BikramSambat::from_ymd(2081, 6, 1).unwrap()
        );
        assert_eq!(
            "१ साउन २०८१".parse::<BikramSambat>().unwrap(),
            BikramSambat::from_ymd(2081, 4, 1).unwrap()
        );
        assert_eq!(date.to_string().parse::<BikramSambat>().unwrap(), date);
        for bad in [
            "",
            "2081-01",
            "2081-01-01-01",
            "2081-13-01",
            "2081-00-01",
            "2081-01-00",
            "2081-01-99",
            "1974-01-01",
            "2101-01-01",
            "2081-Foo-01",
            "2081-01-x",
            "2081-01-01 extra",
        ] {
            assert!(bad.parse::<BikramSambat>().is_err(), "{bad}");
        }
    }

    #[test]
    fn islamic_epochs() {
        let civil = Islamic::from_ymd(1445, 9, 1).unwrap();
        assert_eq!(civil.to_gregorian(), Some(date(2024, 3, 11)));
        assert_eq!(civil.to_string(), "1445-09-01");
        let astro = IslamicAstronomical::from_ymd(1445, 9, 1).unwrap();
        assert_eq!(astro.to_gregorian(), Some(date(2024, 3, 10)));
        // Each type round-trips through Calendar with its own epoch.
        assert_eq!(
            Islamic::from_gregorian(date(2023, 7, 19)),
            Islamic::from_ymd(1445, 1, 1)
        );
        assert_eq!(
            IslamicAstronomical::from_gregorian(date(2024, 7, 7)),
            IslamicAstronomical::from_ymd(1446, 1, 1)
        );
        assert_eq!(
            IslamicAstronomical::from_gregorian(date(622, 7, 18)),
            IslamicAstronomical::from_ymd(1, 1, 1)
        );
        // The same Gregorian day is one day later in the astronomical epoch.
        assert_eq!(
            IslamicAstronomical::from_gregorian(date(2024, 3, 11))
                .unwrap()
                .day(),
            civil.day() + 1
        );
        // 1444 is common, 1445 is leap, so Dhu al-Hijjah has 30 days only in the
        // leap year.
        assert!(Islamic::from_ymd(1444, 12, 30).is_none());
        assert!(Islamic::from_ymd(1445, 12, 30).is_some());
        assert!(IslamicAstronomical::from_ymd(1445, 12, 30).is_some());
        assert!(Islamic::from_ymd(1445, 2, 30).is_none());
        assert!(Islamic::from_ymd(0, 1, 1).is_none());
        assert!(Islamic::from_ymd(1445, 13, 1).is_none());
        assert!(Islamic::from_gregorian(date(622, 7, 18)).is_none());
        assert!(IslamicAstronomical::from_gregorian(date(622, 7, 17)).is_none());
    }

    #[test]
    fn islamic_roundtrips() {
        for jdn in (2_460_000..2_470_000).step_by(11) {
            let gregorian = Date::from_days_since_epoch(jdn - JULIAN_DAY_OF_UNIX_EPOCH).unwrap();
            let islamic = Islamic::from_gregorian(gregorian).unwrap();
            assert_eq!(islamic.to_gregorian(), Some(gregorian));
            let astro = IslamicAstronomical::from_gregorian(gregorian).unwrap();
            assert_eq!(astro.to_gregorian(), Some(gregorian));
        }
    }

    #[test]
    fn islamic_cycle_boundaries() {
        let start = Islamic::from_ymd(1, 1, 1)
            .unwrap()
            .to_gregorian()
            .unwrap()
            .days_since_epoch();
        assert_eq!(
            Date::from_days_since_epoch(start).unwrap(),
            date(622, 7, 19)
        );
        // The 30-year civil cycle is 10631 days, and year 30 is common.
        assert_eq!(
            Islamic::from_gregorian(Date::from_days_since_epoch(start + 10_630).unwrap()),
            Islamic::from_ymd(30, 12, 29)
        );
        assert_eq!(
            Islamic::from_gregorian(Date::from_days_since_epoch(start + 10_631).unwrap()),
            Islamic::from_ymd(31, 1, 1)
        );
        for offset in 0..10_631 {
            let gregorian = Date::from_days_since_epoch(start + offset).unwrap();
            let islamic = Islamic::from_gregorian(gregorian).unwrap();
            assert_eq!(islamic.to_gregorian(), Some(gregorian));
            let astro = IslamicAstronomical::from_gregorian(gregorian).unwrap();
            assert_eq!(astro.to_gregorian(), Some(gregorian));
        }
    }

    #[test]
    fn bikram_sambat_extreme_years_are_none() {
        // `year - FIRST_YEAR` overflowed (a panic in debug builds) below about i32::MIN + 1975.
        for year in [i32::MIN, i32::MIN + 1, i32::MIN + 1974, i32::MAX] {
            assert!(BikramSambat::from_ymd(year, 1, 1).is_none(), "{year}");
        }
    }

    #[test]
    fn persian_arithmetic() {
        // The 33-year rule's epoch is 1 Farvardin 1 = 622-03-21 Gregorian.
        assert_eq!(
            Persian::from_ymd(1, 1, 1).unwrap().to_gregorian(),
            Some(date(622, 3, 21))
        );
        // The official 1 Farvardin (Nowruz) for 1395 to 1404.
        for (year, gregorian) in [
            (1395, date(2016, 3, 20)),
            (1396, date(2017, 3, 21)),
            (1397, date(2018, 3, 21)),
            (1398, date(2019, 3, 21)),
            (1399, date(2020, 3, 20)),
            (1400, date(2021, 3, 21)),
            (1401, date(2022, 3, 21)),
            (1402, date(2023, 3, 21)),
            (1403, date(2024, 3, 20)),
            (1404, date(2025, 3, 21)),
        ] {
            assert_eq!(
                Persian::from_ymd(year, 1, 1).unwrap().to_gregorian(),
                Some(gregorian),
                "1 Farvardin {year}"
            );
            assert_eq!(
                Persian::from_gregorian(gregorian),
                Persian::from_ymd(year, 1, 1)
            );
        }
        // 1403 is a leap year in the cycle; 1402 is not.
        assert!(Persian::from_ymd(1403, 12, 30).is_some());
        assert!(Persian::from_ymd(1402, 12, 30).is_none());
        assert!(Persian::from_ymd(1403, 6, 31).is_some());
        assert!(Persian::from_ymd(1403, 7, 31).is_none());
        assert!(Persian::from_ymd(0, 1, 1).is_none());
        assert!(Persian::from_ymd(1403, 13, 1).is_none());
        assert!(Persian::from_gregorian(date(622, 3, 20)).is_none());
        assert_eq!(
            Persian::from_ymd(1403, 1, 1).unwrap().to_string(),
            "1403-01-01"
        );
    }

    #[test]
    fn persian_roundtrips() {
        for jdn in (2_460_000..2_470_000).step_by(7) {
            let gregorian = Date::from_days_since_epoch(jdn - JULIAN_DAY_OF_UNIX_EPOCH).unwrap();
            let persian = Persian::from_gregorian(gregorian).unwrap();
            assert_eq!(persian.to_gregorian(), Some(gregorian));
        }
    }

    #[test]
    fn persian_cycle_boundaries() {
        let start = Persian::from_ymd(1, 1, 1)
            .unwrap()
            .to_gregorian()
            .unwrap()
            .days_since_epoch();
        assert_eq!(
            Date::from_days_since_epoch(start).unwrap(),
            date(622, 3, 21)
        );
        // The 33-year cycle is 12053 days, and year 33 is common.
        assert_eq!(
            Persian::from_gregorian(Date::from_days_since_epoch(start + 12_052).unwrap()),
            Persian::from_ymd(33, 12, 29)
        );
        assert_eq!(
            Persian::from_gregorian(Date::from_days_since_epoch(start + 12_053).unwrap()),
            Persian::from_ymd(34, 1, 1)
        );
        for offset in 0..12_053 {
            let gregorian = Date::from_days_since_epoch(start + offset).unwrap();
            let persian = Persian::from_gregorian(gregorian).unwrap();
            assert_eq!(persian.to_gregorian(), Some(gregorian));
        }
    }

    #[test]
    fn bikram_sambat_range() {
        assert_eq!(
            BikramSambat::from_gregorian(date(1918, 4, 13)),
            BikramSambat::from_ymd(1975, 1, 1)
        );
        assert_eq!(BikramSambat::from_gregorian(date(1918, 4, 12)), None);
        assert_eq!(
            BikramSambat::from_gregorian(date(2044, 4, 12)),
            BikramSambat::from_ymd(2100, 12, 30)
        );
        assert_eq!(BikramSambat::from_gregorian(date(2044, 4, 13)), None);
        assert_eq!(BikramSambat::from_ymd(1974, 12, 30), None);
        assert_eq!(BikramSambat::from_ymd(2101, 1, 1), None);
    }
}
