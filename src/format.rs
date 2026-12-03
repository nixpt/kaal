//! A strftime subset with chrono's output rules.
//!
//! Supported: `%Y %C %y %G %g %m %d %e %j %U %W %V %q %H %k %I %l %M %S %f %.f
//! %.3f %.6f %.9f %3f %6f %9f %z %:z %::z %:::z %Z %a %A %b %B %h %p %P %u %w
//! %s %F %T %R %D %r %c %x %X %v %+ %n %t %%`. One padding flag (`-`, `0`, `_`)
//! is allowed on the numeric specifiers only. Anything else is an error, as it
//! is in chrono.

use crate::Offset;
use crate::date::{Date, Time};
use crate::heap::*;
use core::fmt::{self, Write};

#[derive(Default)]
pub(crate) struct Fields {
    pub(crate) date: Option<Date>,
    pub(crate) time: Option<Time>,
    pub(crate) off: Option<Offset>,
    pub(crate) name: Option<String>,
    pub(crate) unix: Option<i64>,
}

#[derive(Clone, Copy, PartialEq)]
enum Pad {
    Default,
    None,
    Zero,
    Space,
}

const SHORT_MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const LONG_MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const SHORT_DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const LONG_DAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

fn num_n(
    w: &mut dyn Write,
    n: usize,
    v: i64,
    pad: Pad,
    default: Pad,
    always_sign: bool,
) -> fmt::Result {
    let pad = if pad == Pad::Default { default } else { pad };
    if always_sign {
        match pad {
            Pad::None => write!(w, "{v:+}"),
            Pad::Zero | Pad::Default => write!(w, "{:+01$}", v, n + 1),
            Pad::Space => write!(w, "{:+1$}", v, n + 1),
        }
    } else {
        match pad {
            Pad::None => write!(w, "{v}"),
            Pad::Zero | Pad::Default => write!(w, "{v:0n$}"),
            Pad::Space => write!(w, "{v:n$}"),
        }
    }
}

fn two(w: &mut dyn Write, v: i64, pad: Pad, default: Pad) -> fmt::Result {
    let pad = if pad == Pad::Default { default } else { pad };
    let (tens, ones) = (v / 10, v % 10);
    if tens == 0 {
        match pad {
            Pad::None => {}
            Pad::Space => w.write_char(' ')?,
            _ => w.write_char('0')?,
        }
    } else {
        write!(w, "{tens}")?;
    }
    write!(w, "{ones}")
}

fn year(w: &mut dyn Write, y: i64, pad: Pad) -> fmt::Result {
    if (1000..=9999).contains(&y) {
        write!(w, "{y}")
    } else {
        num_n(w, 4, y, pad, Pad::Zero, !(0..10_000).contains(&y))
    }
}

pub(crate) fn write(w: &mut dyn Write, f: &Fields, pattern: &str) -> fmt::Result {
    let mut it = pattern.chars().peekable();
    while let Some(c) = it.next() {
        if c != '%' {
            w.write_char(c)?;
            continue;
        }
        let mut pad = Pad::Default;
        let mut flagged = false;
        match it.peek() {
            Some('-') => pad = Pad::None,
            Some('_') => pad = Pad::Space,
            Some('0') => pad = Pad::Zero,
            _ => {}
        }
        if pad != Pad::Default {
            flagged = true;
            it.next();
        }
        let spec = it.next().ok_or(fmt::Error)?;
        if flagged && !"CGHIMSUVWYdefgjklmqsuwy".contains(spec) {
            return Err(fmt::Error);
        }
        let date = f.date;
        let time = f.time;
        let need_date = || date.ok_or(fmt::Error);
        let need_time = || time.ok_or(fmt::Error);
        let need_off = || f.off.ok_or(fmt::Error);
        match spec {
            '%' => w.write_char('%')?,
            'n' => w.write_char('\n')?,
            't' => w.write_char('\t')?,
            'Y' => year(w, need_date()?.year() as i64, pad)?,
            'C' => two(
                w,
                (need_date()?.year() as i64).div_euclid(100),
                pad,
                Pad::Zero,
            )?,
            'y' => two(
                w,
                (need_date()?.year() as i64).rem_euclid(100),
                pad,
                Pad::Zero,
            )?,
            'm' => two(w, need_date()?.month() as i64, pad, Pad::Zero)?,
            'd' => two(w, need_date()?.day() as i64, pad, Pad::Zero)?,
            'e' => two(w, need_date()?.day() as i64, pad, Pad::Space)?,
            'j' => num_n(w, 3, need_date()?.ordinal() as i64, pad, Pad::Zero, false)?,
            'G' => year(w, need_date()?.iso_week().year() as i64, pad)?,
            'g' => two(
                w,
                (need_date()?.iso_week().year() as i64).rem_euclid(100),
                pad,
                Pad::Zero,
            )?,
            'V' => two(w, need_date()?.iso_week().week() as i64, pad, Pad::Zero)?,
            'U' => two(w, need_date()?.weeks_from(false), pad, Pad::Zero)?,
            'W' => two(w, need_date()?.weeks_from(true), pad, Pad::Zero)?,
            'q' => write!(w, "{}", (need_date()?.month() - 1) / 3 + 1)?,
            '+' => {
                let (date, time, off) = (need_date()?, need_time()?, need_off()?);
                crate::rfc3339::write_parts(
                    w,
                    date,
                    time,
                    off,
                    crate::SecondsFormat::AutoSi,
                    false,
                )?
            }
            'u' => write!(w, "{}", need_date()?.weekday().number_from_monday())?,
            'w' => write!(w, "{}", need_date()?.weekday().num_days_from_sunday())?,
            'H' => two(w, need_time()?.hour() as i64, pad, Pad::Zero)?,
            'k' => two(w, need_time()?.hour() as i64, pad, Pad::Space)?,
            'I' => two(w, hour12(need_time()?), pad, Pad::Zero)?,
            'l' => two(w, hour12(need_time()?), pad, Pad::Space)?,
            'M' => two(w, need_time()?.minute() as i64, pad, Pad::Zero)?,
            'S' => two(w, need_time()?.second() as i64, pad, Pad::Zero)?,
            'f' => num_n(
                w,
                9,
                need_time()?.nanosecond() as i64,
                pad,
                Pad::Zero,
                false,
            )?,
            's' => {
                need_date()?;
                need_time()?;
                num_n(w, 9, f.unix.ok_or(fmt::Error)?, pad, Pad::None, false)?
            }
            'a' => {
                w.write_str(SHORT_DAYS[need_date()?.weekday().num_days_from_sunday() as usize])?
            }
            'A' => {
                w.write_str(LONG_DAYS[need_date()?.weekday().num_days_from_sunday() as usize])?
            }
            'b' | 'h' => w.write_str(SHORT_MONTHS[need_date()?.month() as usize - 1])?,
            'B' => w.write_str(LONG_MONTHS[need_date()?.month() as usize - 1])?,
            'p' => w.write_str(if need_time()?.hour() >= 12 {
                "PM"
            } else {
                "AM"
            })?,
            'P' => w.write_str(if need_time()?.hour() >= 12 {
                "pm"
            } else {
                "am"
            })?,
            'z' => need_off()?.write_hhmm(w, false, false)?,
            'Z' => w.write_str(f.name.as_deref().ok_or(fmt::Error)?)?,
            'F' => write(w, f, "%Y-%m-%d")?,
            'T' | 'X' => write(w, f, "%H:%M:%S")?,
            'R' => write(w, f, "%H:%M")?,
            'D' | 'x' => write(w, f, "%m/%d/%y")?,
            'r' => write(w, f, "%I:%M:%S %p")?,
            'c' => write(w, f, "%a %b %e %H:%M:%S %Y")?,
            'v' => write(w, f, "%e-%b-%Y")?,
            ':' => {
                let mut colons = 1;
                while it.peek() == Some(&':') {
                    it.next();
                    colons += 1;
                }
                if it.next() != Some('z') {
                    return Err(fmt::Error);
                }
                let off = need_off()?;
                match colons {
                    1 => off.write_hhmm(w, true, false)?,
                    2 => off.write_hhmmss(w)?,
                    3 => {
                        let secs = off.as_secs();
                        write!(
                            w,
                            "{}{:02}",
                            if secs < 0 { '-' } else { '+' },
                            secs.abs() / 3600
                        )?
                    }
                    _ => return Err(fmt::Error),
                }
            }
            '.' | '3' | '6' | '9' => {
                let dot = spec == '.';
                let digits = if dot {
                    match it.peek() {
                        Some(&d @ ('3' | '6' | '9')) => {
                            it.next();
                            Some(d)
                        }
                        _ => None,
                    }
                } else {
                    Some(spec)
                };
                if it.next() != Some('f') {
                    return Err(fmt::Error);
                }
                let nano = need_time()?.nanosecond();
                match digits {
                    None => crate::rfc3339::write_auto_fraction(w, nano)?,
                    Some(d) => {
                        if dot {
                            w.write_char('.')?;
                        }
                        match d {
                            '3' => write!(w, "{:03}", nano / 1_000_000)?,
                            '6' => write!(w, "{:06}", nano / 1000)?,
                            _ => write!(w, "{nano:09}")?,
                        }
                    }
                }
            }
            _ => return Err(fmt::Error),
        }
    }
    Ok(())
}

fn hour12(t: Time) -> i64 {
    let h = t.hour() % 12;
    if h == 0 { 12 } else { h as i64 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Offset, Timestamp, Zoned};

    fn z() -> Zoned {
        Timestamp::new(1_700_000_000, 26_490_000)
            .unwrap()
            .to_zoned(Offset::east(19_800).unwrap())
    }

    #[test]
    fn common_patterns() {
        let z = z();
        assert_eq!(
            z.format("%Y-%m-%d %H:%M:%S").unwrap(),
            "2023-11-15 03:43:20"
        );
        assert_eq!(
            z.format("%a %A %b %B %j %%").unwrap(),
            "Wed Wednesday Nov November 319 %"
        );
        assert_eq!(
            z.format("%z %:z %::z %:::z %Z").unwrap(),
            "+0530 +05:30 +05:30:00 +05 +05:30"
        );
        assert_eq!(
            z.format("%f|%.f|%.3f|%.6f|%.9f|%3f").unwrap(),
            "026490000|.026490|.026|.026490|.026490000|026"
        );
        assert_eq!(z.format("%s").unwrap(), "1700000000");
    }

    #[test]
    fn padding_flags() {
        let z = Timestamp::new(0, 0).unwrap().to_zoned(Offset::UTC);
        assert_eq!(z.format("%-d/%-m %_H %0e %e").unwrap(), "1/1  0 01  1");
        assert_eq!(z.format("%I %-I %p %P").unwrap(), "12 12 AM am");
        assert!(z.format("%-a").is_err());
        assert!(z.format("%^a").is_err());
        assert!(z.format("%--d").is_err());
    }

    #[test]
    fn errors() {
        let z = z();
        assert!(z.format("%Q").is_err());
        assert!(z.format("%").is_err());
        assert!(z.format("%.4f").is_err());
        assert!(Date::from_ymd(2020, 1, 1).unwrap().format("%H").is_err());
        assert_eq!(
            Date::from_ymd(2020, 1, 2)
                .unwrap()
                .format("%Y%m%d")
                .unwrap(),
            "20200102"
        );
    }
}
