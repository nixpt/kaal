//! The Chinese lunisolar calendar.
//!
//! Months start on the day of the astronomical new moon in China Standard
//! Time, and the year starts at the second new moon after the winter solstice
//! (the third when a leap 11th or 12th month falls between them, as in 2033).
//! A year has 12 or 13 months; the extra month is a leap month that carries the
//! number of the month it follows, so `Chinese::from_ymd_leap(2025, 6, 1)` is
//! the leap sixth month of 2025, not the sixth month.
//!
//! The table below follows the Hong Kong Observatory's Gregorian-Lunar
//! Calendar Conversion Tables for 1901 to 2100, so this calendar covers
//! 1901-02-19 through 2101-01-28 and is exact within that range. The
//! observatory's tables end on 2100-12-31; the final month of 2100 starts on
//! 2100-12-31 and its 29 days are the only value not read from those tables.

use super::Calendar;
use super::write_year;
use crate::Date;
use core::fmt;

/// First lunar year covered by the table.
const FIRST_YEAR: i32 = 1901;
/// Last lunar year covered by the table.
const LAST_YEAR: i32 = 2100;

/// Month lengths for [`FIRST_YEAR`] to [`LAST_YEAR`].
///
/// Bits 15 down to 3 describe months 1 to 13 of the year, with the leap month,
/// when present, counting as a month in that sequence; a set bit means 30 days
/// and a clear bit 29. Leap months are listed in [`LEAP_MONTHS`] and the first
/// day of the year in [`NEW_YEAR_DIFFERENCE`].
const BIG_MONTHS: [u16; 200] = [
    0x4AE0, 0xA570, 0x5268, 0xD260, 0xD950, 0x6AA8, 0x56A0, 0x9AD0, 0x4AE8, 0x4AE0, 0xA4D8, 0xA4D0,
    0xD250, 0xD528, 0xB540, 0xD6A0, 0x96D0, 0x95B0, 0x49B8, 0x4970, 0xA4B0, 0xB258, 0x6A50, 0x6D40,
    0xADA8, 0x2B60, 0x9570, 0x4978, 0x4970, 0x64B0, 0xD4A0, 0xEA50, 0x6D48, 0x5AD0, 0x2B60, 0x9370,
    0x92E0, 0xC968, 0xC950, 0xD4A0, 0xDA50, 0xB550, 0x56A0, 0xAAD8, 0x25D0, 0x92D0, 0xC958, 0xA950,
    0xB4A8, 0x6CA0, 0xB550, 0x55A8, 0x4DA0, 0xA5B0, 0x52B8, 0x52B0, 0xA950, 0xE950, 0x6AA0, 0xAD50,
    0xAB50, 0x4B60, 0xA570, 0xA570, 0x5260, 0xE930, 0xD950, 0x5AA8, 0x56A0, 0x96D0, 0x4AE8, 0x4AD0,
    0xA4D0, 0xD268, 0xD250, 0xD528, 0xB540, 0xB6A0, 0x96D0, 0x95B0, 0x49B0, 0xA4B8, 0xA4B0, 0xB258,
    0x6A50, 0x6D40, 0xADA0, 0xAB60, 0x9570, 0x4978, 0x4970, 0x64B0, 0x6A50, 0xEA50, 0x6B28, 0x5AC0,
    0xAB60, 0x9368, 0x92E0, 0xC960, 0xD4A8, 0xD4A0, 0xDA50, 0x5AA8, 0x56A0, 0xAAD8, 0x25D0, 0x92D0,
    0xC958, 0xA950, 0xB4A0, 0xB550, 0xAD50, 0x55A8, 0x4BA0, 0xA5B0, 0x52B8, 0x52B0, 0xA930, 0x74A8,
    0x6AA0, 0xAD50, 0x4DA8, 0x4B60, 0xA570, 0xA4E0, 0xD260, 0xE930, 0xD530, 0x5AA0, 0x6B50, 0x96D0,
    0x4AE8, 0x4AD0, 0xA4D0, 0xD258, 0xD250, 0xD520, 0xDAA0, 0xB5A0, 0x56D0, 0x4AD8, 0x49B0, 0xA4B8,
    0xA4B0, 0xAA50, 0xB528, 0x6D20, 0xADA0, 0x55B0, 0x9370, 0x4978, 0x4970, 0x64B0, 0x6A50, 0xEA50,
    0x6AA0, 0xAB60, 0xAAE0, 0x92E0, 0xC970, 0xC960, 0xD4A8, 0xD4A0, 0xDA50, 0x5AA8, 0x56A0, 0xA6D0,
    0x52E8, 0x52D0, 0xA958, 0xA950, 0xB4A0, 0xB550, 0xAD50, 0x55A0, 0xA5D0, 0xA5B0, 0x52B0, 0xA938,
    0x6930, 0x7298, 0x6AA0, 0xAD50, 0x4DA8, 0x4B60, 0xA570, 0x5270, 0xD160, 0xE930, 0xD520, 0xDAA0,
    0x6B50, 0x56D0, 0x4AE0, 0xA4E8, 0xA2D0, 0xD150, 0xD928, 0xD520,
];

/// Leap month for each pair of years, high nibble for the first year and low
/// nibble for the second; 0 means the year has no leap month.
const LEAP_MONTHS: [u8; 100] = [
    0x00, 0x50, 0x04, 0x00, 0x20, 0x60, 0x05, 0x00, 0x20, 0x70, 0x05, 0x00, 0x40, 0x02, 0x06, 0x00,
    0x50, 0x03, 0x07, 0x00, 0x60, 0x04, 0x00, 0x20, 0x70, 0x05, 0x00, 0x30, 0x80, 0x06, 0x00, 0x40,
    0x03, 0x07, 0x00, 0x50, 0x04, 0x08, 0x00, 0x60, 0x04, 0x0A, 0x00, 0x60, 0x05, 0x00, 0x30, 0x80,
    0x05, 0x00, 0x40, 0x02, 0x07, 0x00, 0x50, 0x04, 0x09, 0x00, 0x60, 0x04, 0x00, 0x20, 0x60, 0x05,
    0x00, 0x30, 0xB0, 0x06, 0x00, 0x50, 0x02, 0x07, 0x00, 0x50, 0x03, 0x08, 0x00, 0x60, 0x04, 0x00,
    0x30, 0x70, 0x05, 0x00, 0x40, 0x80, 0x06, 0x00, 0x40, 0x03, 0x07, 0x00, 0x50, 0x04, 0x08, 0x00,
    0x60, 0x04, 0x00, 0x20,
];

/// Days from 1 January to the lunar new year for [`FIRST_YEAR`] to
/// [`LAST_YEAR`].
const NEW_YEAR_DIFFERENCE: [u8; 200] = [
    0x31, 0x26, 0x1C, 0x2E, 0x22, 0x18, 0x2B, 0x20, 0x15, 0x28, 0x1D, 0x30, 0x24, 0x19, 0x2C, 0x21,
    0x16, 0x29, 0x1F, 0x32, 0x26, 0x1B, 0x2E, 0x23, 0x17, 0x2B, 0x20, 0x16, 0x28, 0x1D, 0x2F, 0x24,
    0x19, 0x2C, 0x22, 0x17, 0x29, 0x1E, 0x31, 0x26, 0x1A, 0x2D, 0x23, 0x18, 0x2B, 0x20, 0x15, 0x28,
    0x1C, 0x2F, 0x24, 0x1A, 0x2C, 0x21, 0x17, 0x2A, 0x1E, 0x30, 0x26, 0x1B, 0x2D, 0x23, 0x18, 0x2B,
    0x20, 0x14, 0x27, 0x1D, 0x2F, 0x24, 0x1A, 0x2D, 0x21, 0x16, 0x29, 0x1E, 0x30, 0x25, 0x1B, 0x2E,
    0x23, 0x18, 0x2B, 0x20, 0x32, 0x27, 0x1C, 0x2F, 0x24, 0x1A, 0x2D, 0x22, 0x16, 0x28, 0x1E, 0x31,
    0x25, 0x1B, 0x2E, 0x23, 0x17, 0x2A, 0x1F, 0x15, 0x27, 0x1C, 0x30, 0x25, 0x19, 0x2C, 0x21, 0x16,
    0x28, 0x1E, 0x31, 0x26, 0x1B, 0x2E, 0x23, 0x18, 0x2A, 0x1F, 0x15, 0x28, 0x1C, 0x2F, 0x24, 0x19,
    0x2B, 0x21, 0x16, 0x29, 0x1E, 0x31, 0x26, 0x1B, 0x2D, 0x22, 0x17, 0x2A, 0x1F, 0x15, 0x28, 0x1D,
    0x2F, 0x24, 0x19, 0x2C, 0x20, 0x16, 0x29, 0x1F, 0x31, 0x26, 0x1B, 0x2D, 0x22, 0x17, 0x2A, 0x20,
    0x14, 0x27, 0x1C, 0x2F, 0x23, 0x19, 0x2C, 0x21, 0x16, 0x29, 0x1E, 0x31, 0x25, 0x1A, 0x2D, 0x23,
    0x17, 0x2A, 0x20, 0x15, 0x27, 0x1C, 0x2F, 0x24, 0x19, 0x2C, 0x21, 0x17, 0x28, 0x1D, 0x30, 0x25,
    0x1A, 0x2D, 0x23, 0x18, 0x2A, 0x1F, 0x14, 0x27,
];

/// Leap month of a year, or 0 when it has none.
fn leap_month(year: i32) -> u32 {
    let index = (year - FIRST_YEAR) as usize;
    let packed = LEAP_MONTHS[index / 2];
    if index % 2 == 0 {
        (packed >> 4) as u32
    } else {
        (packed & 0x0f) as u32
    }
}

/// Whether month `index` (1 to 13, leap months counted in sequence) has 30 days.
fn big_month(year: i32, index: u32) -> bool {
    BIG_MONTHS[(year - FIRST_YEAR) as usize] & (1 << (16 - index)) != 0
}

/// Length of a lunar month in days.
fn month_length(year: i32, month: u32, leap: bool) -> u32 {
    let leap_month = leap_month(year);
    let index = if leap {
        leap_month + 1
    } else if leap_month != 0 && month > leap_month {
        month + 1
    } else {
        month
    };
    if big_month(year, index) { 30 } else { 29 }
}

fn year_length(year: i32) -> i64 {
    let mut days: i64 = (1..=12)
        .map(|month| month_length(year, month, false) as i64)
        .sum();
    let leap = leap_month(year);
    if leap != 0 {
        days += month_length(year, leap, true) as i64;
    }
    days
}

/// Days from 1970-01-01 to 1 January of a Gregorian year.
fn civil_year_start(year: i32) -> i64 {
    let years = year as i64 - 1;
    365 * years + years.div_euclid(4) - years.div_euclid(100) + years.div_euclid(400) - 719_162
}

/// Days from 1970-01-01 to the first day of a lunar year.
fn year_start(year: i32) -> i64 {
    civil_year_start(year) + NEW_YEAR_DIFFERENCE[(year - FIRST_YEAR) as usize] as i64
}

/// A date in the Chinese lunisolar calendar.
///
/// Months are numbered 1 to 12, and `leap` marks a leap month that repeats the
/// number of the month before it. The calendar covers 1901-02-19 through
/// 2101-01-28; dates outside that range return `None`, as do days that do not
/// exist in their month.
///
/// [`Display`](fmt::Display) writes `2024-01-01`, or `2023-L02-01` for the leap
/// second month.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Chinese {
    year: i32,
    month: u32,
    day: u32,
    leap: bool,
}

impl Chinese {
    /// Builds a Chinese date in a regular (non-leap) month.
    pub fn from_ymd(year: i32, month: u32, day: u32) -> Option<Chinese> {
        Chinese::from_ymd_with_leap(year, month, day, false)
    }

    /// Builds a Chinese date in a leap month, which must exist in that year.
    pub fn from_ymd_leap(year: i32, month: u32, day: u32) -> Option<Chinese> {
        Chinese::from_ymd_with_leap(year, month, day, true)
    }

    fn from_ymd_with_leap(year: i32, month: u32, day: u32, leap: bool) -> Option<Chinese> {
        let date = Chinese {
            year,
            month,
            day,
            leap,
        };
        date.to_gregorian().map(|_| date)
    }

    /// The lunar year.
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

    /// Whether this date is in a leap month.
    pub fn is_leap_month(&self) -> bool {
        self.leap
    }
}

impl Calendar for Chinese {
    fn to_gregorian(&self) -> Option<Date> {
        if !(FIRST_YEAR..=LAST_YEAR).contains(&self.year)
            || !(1..=12).contains(&self.month)
            || self.day < 1
        {
            return None;
        }
        let leap_month = leap_month(self.year);
        if self.leap && leap_month != self.month {
            return None;
        }
        if self.day > month_length(self.year, self.month, self.leap) {
            return None;
        }
        let mut offset = 0i64;
        for month in 1..self.month {
            offset += month_length(self.year, month, false) as i64;
            if leap_month == month {
                offset += month_length(self.year, month, true) as i64;
            }
        }
        if self.leap {
            offset += month_length(self.year, self.month, false) as i64;
        }
        offset += self.day as i64 - 1;
        Date::from_days_since_epoch(year_start(self.year) + offset)
    }

    fn from_gregorian(date: Date) -> Option<Chinese> {
        let days = date.days_since_epoch();
        if days < year_start(FIRST_YEAR) || days >= year_start(LAST_YEAR) + year_length(LAST_YEAR) {
            return None;
        }
        let mut year = FIRST_YEAR;
        while year < LAST_YEAR && days >= year_start(year + 1) {
            year += 1;
        }
        let mut offset = days - year_start(year);
        let leap_month = leap_month(year);
        for month in 1..=12 {
            let length = month_length(year, month, false) as i64;
            if offset < length {
                return Some(Chinese {
                    year,
                    month,
                    day: (offset + 1) as u32,
                    leap: false,
                });
            }
            offset -= length;
            if leap_month == month {
                let length = month_length(year, month, true) as i64;
                if offset < length {
                    return Some(Chinese {
                        year,
                        month,
                        day: (offset + 1) as u32,
                        leap: true,
                    });
                }
                offset -= length;
            }
        }
        None
    }
}

impl fmt::Display for Chinese {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_year(f, self.year)?;
        if self.leap {
            write!(f, "-L{:02}-{:02}", self.month, self.day)
        } else {
            write!(f, "-{:02}-{:02}", self.month, self.day)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(year: i32, month: u32, day: u32) -> Date {
        Date::from_ymd(year, month, day).unwrap()
    }

    #[test]
    fn chinese_new_year_anchors() {
        let anchors = [
            (1901, date(1901, 2, 19)),
            (1949, date(1949, 1, 29)),
            (1984, date(1984, 2, 2)),
            (2000, date(2000, 2, 5)),
            (2020, date(2020, 1, 25)),
            (2021, date(2021, 2, 12)),
            (2022, date(2022, 2, 1)),
            (2023, date(2023, 1, 22)),
            (2024, date(2024, 2, 10)),
            (2025, date(2025, 1, 29)),
            (2026, date(2026, 2, 17)),
            (2027, date(2027, 2, 6)),
            (2028, date(2028, 1, 26)),
            (2033, date(2033, 1, 31)),
        ];
        for (year, gregorian) in anchors {
            let chinese = Chinese::from_ymd(year, 1, 1).unwrap();
            assert_eq!(chinese.to_gregorian(), Some(gregorian), "{year}");
            assert_eq!(Chinese::from_gregorian(gregorian), Some(chinese), "{year}");
        }
        assert_eq!(Chinese::from_ymd(1900, 1, 1), None);
        assert_eq!(Chinese::from_gregorian(date(1901, 2, 18)), None);
        assert_eq!(Chinese::from_gregorian(date(2101, 1, 29)), None);
    }

    #[test]
    fn chinese_leap_months() {
        // 2025 has a leap sixth month starting 2025-07-25.
        let leap = Chinese::from_ymd_leap(2025, 6, 1).unwrap();
        assert!(leap.is_leap_month());
        assert_eq!(leap.to_gregorian(), Some(date(2025, 7, 25)));
        assert_eq!(Chinese::from_gregorian(date(2025, 7, 25)), Some(leap));
        assert_eq!(
            Chinese::from_ymd(2025, 6, 1).unwrap().to_gregorian(),
            Some(date(2025, 6, 25))
        );
        // 2023 has a leap second month starting 2023-03-22.
        assert_eq!(
            Chinese::from_ymd_leap(2023, 2, 1).unwrap().to_gregorian(),
            Some(date(2023, 3, 22))
        );
        // Years without a leap month, or with a leap month elsewhere, reject the
        // leap flag.
        assert_eq!(Chinese::from_ymd_leap(2024, 2, 1), None);
        assert_eq!(Chinese::from_ymd_leap(2025, 5, 1), None);
    }

    #[test]
    fn chinese_month_lengths() {
        // Lantern Festival and Mid-Autumn Festival in 2024.
        assert_eq!(
            Chinese::from_ymd(2024, 1, 15).unwrap().to_gregorian(),
            Some(date(2024, 2, 24))
        );
        assert_eq!(
            Chinese::from_ymd(2024, 8, 15).unwrap().to_gregorian(),
            Some(date(2024, 9, 17))
        );
        assert_eq!(Chinese::from_ymd(2024, 1, 30), None);
        // The observatory's 2057 table gives the eighth month 29 days, so the
        // seventh month has 30.
        assert_eq!(Chinese::from_ymd(2057, 8, 30), None);
        assert_eq!(
            Chinese::from_ymd(2057, 8, 29).unwrap().to_gregorian(),
            Some(date(2057, 9, 27))
        );
        assert_eq!(
            Chinese::from_ymd(2057, 9, 1).unwrap().to_gregorian(),
            Some(date(2057, 9, 28))
        );
    }

    #[test]
    fn chinese_roundtrips() {
        let mut day = Chinese::from_ymd(1901, 1, 1)
            .unwrap()
            .to_gregorian()
            .unwrap();
        let mut count = 0;
        while let Some(chinese) = Chinese::from_gregorian(day) {
            assert_eq!(chinese.to_gregorian(), Some(day));
            day = Date::from_days_since_epoch(day.days_since_epoch() + 1).unwrap();
            count += 1;
        }
        assert!(count > 73_000, "{count}");
    }

    #[test]
    fn chinese_display() {
        assert_eq!(
            Chinese::from_ymd(2024, 1, 1).unwrap().to_string(),
            "2024-01-01"
        );
        assert_eq!(
            Chinese::from_ymd_leap(2023, 2, 1).unwrap().to_string(),
            "2023-L02-01"
        );
    }
}
