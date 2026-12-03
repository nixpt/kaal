//! `parse_from_str` against chrono: same values, same errors.

mod common;

use chrono::{Datelike, Timelike};
use common::{Rng, cases, report};
use kaal::compat as k;
use kaal::compat::Datelike as _;

const PIECES: &[&str] = &[
    "%Y", "%y", "%m", "%d", "%e", "%H", "%k", "%I", "%l", "%M", "%S", "%f", "%.f", "%.3f", "%.6f",
    "%.9f", "%3f", "%6f", "%9f", "%b", "%h", "%B", "%a", "%A", "%j", "%p", "%P", "%z", "%:z",
    "%::z", "%:::z", "%Z", "%n", "%t", "%%", "%D", "%F", "%R", "%T", "%X", "%c", "%x", "%r", "%v",
    "%s", "%-d", "%_H", "%0e", "%-m", "%0j", "%-I", "%_S", "-", "/", ":", " ", "T", "  ", "x", ".",
    ",",
];

/// Specifiers that must error in chrono's tokenizer, or that kaal does not support.
const ODD: &[&str] = &[
    "%Q", "%", "%:", "%.", "%3", "%-a", "%-F", "%_z", "%#m", "%#z", "%C", "%U", "%W", "%V", "%G",
    "%g", "%q", "%u", "%w", "%+", "%-C", "%0s", "%-s", "%_s", "%%%", "%.5f", "%.f3",
];

const MONTHS: [&str; 12] = [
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
const DAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

struct Fields {
    y: i32,
    mo: u32,
    d: u32,
    h: u32,
    mi: u32,
    s: u32,
    ns: u32,
    ord: u32,
    wd: usize,
}

fn gen_fields(r: &mut Rng) -> Fields {
    let y = *r.pick(&[
        0, 1, 68, 69, 70, 99, 100, 1900, 1969, 1970, 1999, 2000, 2023, 2024, 2100, 9999, 10000,
        12345, -1, -5000,
    ]);
    let y = if r.below(5) == 0 {
        r.range(-300_000, 300_000) as i32
    } else {
        y
    };
    let mo = r.range(1, 12) as u32;
    let d = r.range(1, 31) as u32;
    let h = if r.below(8) == 0 {
        23
    } else {
        r.range(0, 23) as u32
    };
    let s = *r.pick(&[0, 1, 30, 58, 59, 60, 61]);
    let ns = *r.pick(&[0, 1, 5, 120, 123_456_789, 999_999_999, 500_000_000]);
    let mut f = Fields {
        y,
        mo,
        d,
        h,
        mi: r.range(0, 59) as u32,
        s: s as u32,
        ns: ns as u32,
        ord: r.range(1, 366) as u32,
        wd: r.below(7) as usize,
    };
    // Most of the time the fields describe a real date, so weekday and day of the year agree.
    if r.below(10) < 8 {
        let mut d = f.d.min(28);
        if r.below(3) == 0 {
            d = f.d;
        }
        if let Some(date) = chrono::NaiveDate::from_ymd_opt(f.y, f.mo, d) {
            f.d = d;
            f.ord = date.ordinal();
            f.wd = date.weekday().num_days_from_monday() as usize;
        }
    }
    f
}

/// A fragment of input that matches `piece` for the values in `f`, sometimes varied.
fn fragment(r: &mut Rng, piece: &str, f: &Fields) -> String {
    let flag = piece.len() == 3 && piece.as_bytes()[1] != b'.' && piece.as_bytes()[1] != b':';
    let spec = if flag { &piece[2..] } else { &piece[1..] };
    let num = |v: i64, w: usize, r: &mut Rng| match r.below(6) {
        0 => format!("{v}"),
        1 => format!("{v:0>w$} "),
        2 => format!(" {v:>w$}"),
        _ => format!("{v:0>w$}"),
    };
    match (piece, spec) {
        (_, "Y") if piece.len() == 2 || flag => {
            if f.y < 0 || f.y > 9999 {
                format!("{:+}", f.y)
            } else {
                num(f.y as i64, 4, r)
            }
        }
        (_, "y") => num(f.y.rem_euclid(100) as i64, 2, r),
        (_, "m") => num(f.mo as i64, 2, r),
        (_, "d") | (_, "e") => num(f.d as i64, 2, r),
        (_, "H") | (_, "k") => num(f.h as i64, 2, r),
        (_, "I") | (_, "l") => num(((f.h + 11) % 12 + 1) as i64, 2, r),
        (_, "M") => num(f.mi as i64, 2, r),
        (_, "S") => num(f.s as i64, 2, r),
        (_, "j") => num(f.ord as i64, 3, r),
        (_, "s") => match r.below(8) {
            0 => format!("{}", r.range(0, 4_000_000_000)),
            1 => format!("{}", r.range(0, 9_000_000_000_000_000)),
            2 => "9223372036854775807".to_string(),
            3 => "9223372036854775808".to_string(),
            4 => format!("{}", r.range(0, 8_300_000_000_000_000)),
            _ => {
                // Usually the timestamp of the fields, so that resolution succeeds.
                let day = chrono::NaiveDate::from_ymd_opt(f.y, f.mo, f.d.min(28)).map_or(0, |d| {
                    d.signed_duration_since(chrono::NaiveDate::from_ymd_opt(1970, 1, 1).unwrap())
                        .num_days()
                });
                let ts = day * 86_400
                    + (f.h * 3600 + f.mi * 60 + f.s.min(59)) as i64
                    + if f.s >= 60 { r.range(0, 1) } else { 0 };
                let ts = ts + if r.below(6) == 0 { r.range(-2, 2) } else { 0 };
                if ts < 0 {
                    format!("{}", -ts)
                } else {
                    format!("{ts}")
                }
            }
        },
        (_, "f") => format!("{:09}", f.ns),
        (".f", _) | (".3f", _) | (".6f", _) | (".9f", _) => {
            let n = match piece {
                ".f" => 9,
                ".3f" => 3,
                ".6f" => 6,
                _ => 9,
            };
            if r.below(6) == 0 {
                String::new()
            } else {
                format!(".{}", &format!("{:09}", f.ns)[..n])
            }
        }
        ("%3f", _) => format!("{:09}", f.ns)[..3].to_string(),
        ("%6f", _) => format!("{:09}", f.ns)[..6].to_string(),
        ("%9f", _) => format!("{:09}", f.ns),
        (_, "b") | (_, "h") => MONTHS[(f.mo - 1) as usize][..3].to_string(),
        (_, "B") => MONTHS[(f.mo - 1) as usize].to_string(),
        (_, "a") => DAYS[f.wd][..3].to_string(),
        (_, "A") => DAYS[f.wd].to_string(),
        (_, "p") | (_, "P") => (if f.h >= 12 { "PM" } else { "am" }).to_string(),
        ("%z", _) => r
            .pick(&["+0530", "-0800", "+00:00", "-09:30", "+0000", "Z", "+05"])
            .to_string(),
        ("%:z", _) | ("%::z", _) | ("%:::z", _) => r
            .pick(&["+05:30", "-08:00", "+0530", "-09 30", "+00:00"])
            .to_string(),
        (_, "Z") => r.pick(&["UTC", "EST", "", "x y"]).to_string(),
        (_, "n") | (_, "t") => r.pick(&[" ", "\t", "", "  \n"]).to_string(),
        (_, "%") => "%".to_string(),
        ("%D", _) | ("%x", _) => format!("{:02}/{:02}/{:02}", f.mo, f.d, f.y.rem_euclid(100)),
        ("%F", _) => format!("{:04}-{:02}-{:02}", f.y.clamp(0, 9999), f.mo, f.d),
        ("%R", _) => format!("{:02}:{:02}", f.h, f.mi),
        ("%T", _) | ("%X", _) => format!("{:02}:{:02}:{:02}", f.h, f.mi, f.s),
        ("%c", _) => format!(
            "{} {} {:>2} {:02}:{:02}:{:02} {:04}",
            &DAYS[f.wd][..3],
            &MONTHS[(f.mo - 1) as usize][..3],
            f.d,
            f.h,
            f.mi,
            f.s,
            f.y.clamp(0, 9999)
        ),
        ("%r", _) => format!(
            "{:02}:{:02}:{:02} {}",
            (f.h + 11) % 12 + 1,
            f.mi,
            f.s,
            if f.h >= 12 { "PM" } else { "AM" }
        ),
        ("%v", _) => format!(
            "{:>2}-{}-{:04}",
            f.d,
            &MONTHS[(f.mo - 1) as usize][..3],
            f.y.clamp(0, 9999)
        ),
        _ => piece.to_string(),
    }
}

const DATE_PARTS: &[&str] = &[
    "%Y-%m-%d",
    "%d/%m/%Y",
    "%F",
    "%y%m%d",
    "%Y-%j",
    "%b %e %Y",
    "%B %d, %Y",
    "%a %b %d %Y",
    "%D",
    "%x",
    "%v",
    "%Y%m%d",
    "%A %Y-%m-%d",
    "%-d.%-m.%Y",
    "%Y-%m-%d %a",
    "%Y-%b-%d",
];
const TIME_PARTS: &[&str] = &[
    "%H:%M:%S",
    "%T",
    "%H:%M",
    "%R",
    "%I:%M:%S %p",
    "%r",
    "%H%M%S",
    "%k:%M",
    "%l:%M %P",
    "%H:%M:%S%.f",
    "%H:%M:%S.%f",
    "%H:%M:%S%.3f",
    "%X",
    "%H:%M:%S%.6f",
    "%H:%M:%S%.9f",
    "%H:%M:%S.%3f",
    "%I:%M %p",
];

fn gen_format(r: &mut Rng) -> String {
    if r.below(10) < 6 {
        let (d, t) = (*r.pick(DATE_PARTS), *r.pick(TIME_PARTS));
        let sep = *r.pick(&[" ", "T", "", "  ", "-", " at ", "\t", ", "]);
        let mut s = if r.below(6) == 0 {
            format!("{t}{sep}{d}")
        } else {
            format!("{d}{sep}{t}")
        };
        match r.below(8) {
            0 => s.push_str(" %z"),
            1 => s.push_str("%:z"),
            2 => s.push_str(" %Z"),
            3 => s.push_str(r.pick_str(ODD)),
            4 => s.push_str(r.pick_str(PIECES)),
            _ => {}
        }
        return s;
    }
    let n = r.range(1, 7);
    let mut s = String::new();
    for _ in 0..n {
        if r.below(14) == 0 {
            s.push_str(r.pick_str(ODD));
        } else {
            s.push_str(r.pick_str(PIECES));
        }
    }
    s
}

fn mutate(r: &mut Rng, base: &str) -> String {
    let mut c: Vec<char> = base.chars().collect();
    for _ in 0..r.range(1, 3) {
        if c.is_empty() {
            c.push('1');
            continue;
        }
        let i = r.below(c.len() as u64) as usize;
        match r.below(6) {
            0 => {
                c[i] = *r.pick(&[
                    '0', '9', ' ', 'x', ':', '-', '+', '.', 'Z', 'p', '6', '\u{2212}',
                ])
            }
            1 => {
                c.remove(i);
            }
            2 => c.insert(i, *r.pick(&['0', '9', ' ', ':', '-', '5', 'a'])),
            3 => c.truncate(i),
            4 => c.extend("junk".chars()),
            _ => c.insert(0, ' '),
        }
    }
    c.into_iter().collect()
}

#[derive(Default)]
struct Tally {
    ok: u64,
    err: u64,
    unsupported: u64,
}

fn check(s: &str, fmt: &str, t: &mut Tally) {
    let c = chrono::NaiveDateTime::parse_from_str(s, fmt);
    let kz = k::NaiveDateTime::parse_from_str(s, fmt);
    let cd = chrono::NaiveDate::parse_from_str(s, fmt);
    let kd = k::NaiveDate::parse_from_str(s, fmt);
    let ctx = format!("{s:?} by {fmt:?}");
    match (&c, &kz) {
        (Ok(c), Ok(kz)) => {
            t.ok += 1;
            let leap = c.nanosecond() >= 1_000_000_000;
            let (secs, nanos) = if leap {
                (c.and_utc().timestamp() + 1, c.nanosecond() - 1_000_000_000)
            } else {
                (c.and_utc().timestamp(), c.nanosecond())
            };
            let ku = kz.and_utc();
            assert_eq!(
                (secs, nanos),
                (ku.timestamp(), ku.timestamp_subsec_nanos()),
                "{ctx}"
            );
            if !leap {
                let kdate = kz.date();
                assert_eq!(
                    (c.year(), c.month(), c.day()),
                    (kdate.year(), kdate.month(), kdate.day()),
                    "{ctx}"
                );
            }
        }
        (Err(ce), Err(ke)) if !ke.is_unsupported_specifier() => {
            t.err += 1;
            assert_eq!(ce.to_string(), ke.to_string(), "{ctx}");
        }
        (_, Err(ke)) if ke.is_unsupported_specifier() => t.unsupported += 1,
        // chrono's leap second on the last day of the range cannot carry.
        (Ok(c), Err(ke))
            if c.nanosecond() >= 1_000_000_000 && ke.to_string() == "input is out of range" => {}
        _ => panic!("accept/reject mismatch for {ctx}: chrono={c:?} kaal={kz:?}"),
    }
    match (&cd, &kd) {
        (Ok(c), Ok(kk)) => assert_eq!(
            (c.year(), c.month(), c.day()),
            (kk.year(), kk.month(), kk.day()),
            "date {ctx}"
        ),
        (Err(ce), Err(ke)) if !ke.is_unsupported_specifier() => {
            assert_eq!(ce.to_string(), ke.to_string(), "date {ctx}")
        }
        (_, Err(ke)) if ke.is_unsupported_specifier() => {}
        _ => panic!("date accept/reject mismatch for {ctx}: chrono={cd:?} kaal={kd:?}"),
    }
}

#[test]
fn parse_from_str_matches_chrono() {
    let mut r = Rng::new(21);
    let n = cases();
    let mut t = Tally::default();
    for _ in 0..n {
        let fmt = gen_format(&mut r);
        let f = gen_fields(&mut r);
        let mut s = String::new();
        let mut rest = fmt.as_str();
        // Walk the format and emit a matching fragment for each piece.
        'walk: while !rest.is_empty() {
            for p in PIECES
                .iter()
                .filter(|p| p.len() > 2)
                .chain(PIECES.iter().filter(|p| p.len() <= 2))
            {
                if let Some(tail) = rest.strip_prefix(p) {
                    s.push_str(&fragment(&mut r, p, &f));
                    rest = tail;
                    continue 'walk;
                }
            }
            let ch = rest.chars().next().unwrap();
            s.push(ch);
            rest = &rest[ch.len_utf8()..];
        }
        check(&s, &fmt, &mut t);
        for _ in 0..2 {
            check(&mutate(&mut r, &s), &fmt, &mut t);
        }
        let junk: String = (0..r.below(20))
            .map(|_| *r.pick(&['1', '2', '0', ':', '-', ' ', 'a', 'P', 'M', '.']))
            .collect();
        check(&junk, &fmt, &mut t);
    }
    assert!(
        t.ok > n / 10,
        "too few accepted parses to mean anything: {}",
        t.ok
    );
    assert!(t.err > n / 10, "too few rejections: {}", t.err);
    eprintln!(
        "strptime ok={} err={} unsupported={}",
        t.ok, t.err, t.unsupported
    );
    report("parse_from_str", n * 4);
}

#[test]
fn parse_from_str_fixed_vectors() {
    let cases: &[(&str, &str)] = &[
        ("2026-09-25 12:34:56", "%Y-%m-%d %H:%M:%S"),
        ("2026-09-25 12:34", "%Y-%m-%d %H:%M"),
        ("2026-01-01", "%Y-%m-%d"),
        ("25/12/2023 11:59 PM", "%d/%m/%Y %I:%M %p"),
        ("2023-12-31T23:59:60", "%FT%T"),
        ("2023-360 10:00:00", "%Y-%j %H:%M:%S"),
        ("Tue Nov 14 22:13:20 2023", "%c"),
        ("Mon Nov 14 22:13:20 2023", "%c"),
        ("2023-11-14 22:13:20.5", "%Y-%m-%d %H:%M:%S%.f"),
        ("2023-11-14 22:13:20 +0530", "%Y-%m-%d %H:%M:%S %z"),
        ("yesterday", "%Y-%m-%d %H:%M"),
        ("2023-02-30 00:00:00", "%Y-%m-%d %H:%M:%S"),
        ("23-11-14 01:02:03", "%y-%m-%d %H:%M:%S"),
        ("70-01-01 00:00:00", "%y-%m-%d %H:%M:%S"),
        ("2023-11-14 22:13:20 trailing", "%Y-%m-%d %H:%M:%S"),
        ("2023-11-14 22:13:20", "%Y-%m-%d %H:%M:%S %Q"),
        // %s: alone, with fields that agree or conflict, leap seconds, range and sign.
        ("1700000000", "%s"),
        ("  1700000000", "%s"),
        ("0", "%s"),
        ("-5", "%s"),
        ("+5", "%s"),
        ("1700000000 x", "%s"),
        ("9223372036854775807", "%s"),
        ("9223372036854775808", "%s"),
        ("8300000000000000", "%s"),
        ("1700000000.123456789", "%s.%f"),
        ("1700000000.5", "%s%.f"),
        ("1700000000 22:13:20", "%s %H:%M:%S"),
        ("1700000000 22:13:21", "%s %H:%M:%S"),
        ("2023-11-14 22:13:20 1700000000", "%Y-%m-%d %H:%M:%S %s"),
        ("2023-11-14 22:13:20 1700000001", "%Y-%m-%d %H:%M:%S %s"),
        ("1700000000 2023-11-14", "%s %Y-%m-%d"),
        ("1700000000 2023-11-14", "%s %Y-%j"),
        ("1700000000 14", "%s %d"),
        ("1700000000 22:13", "%s %H:%M"),
        ("1700000000 :13", "%s :%M"),
        ("1700000000 20", "%s %S"),
        ("1700000000 21", "%s %S"),
        ("1700000000 60", "%s %S"),
        ("1483228799 2016-12-31 23:59:60", "%s %Y-%m-%d %H:%M:%S"),
        ("1483228800 2016-12-31 23:59:60", "%s %Y-%m-%d %H:%M:%S"),
        ("1483228801 2016-12-31 23:59:60", "%s %Y-%m-%d %H:%M:%S"),
        ("1483228799 59 60", "%s %M %S"),
        ("1483228800 60", "%s %S"),
        ("1483228801 60", "%s %S"),
        ("1700000000 1 2", "%s %s %s"),
        ("1700000000 1700000000", "%s %s"),
        ("1700000000 1700000001", "%s %s"),
        ("1700000000 PM", "%s %p"),
        ("1700000000 10 PM", "%s %I %p"),
        ("1700000000 2023", "%s %Y"),
        ("1700000000 24", "%s %y"),
        ("1700000000 Tue", "%s %a"),
        ("1700000000 Wed", "%s %a"),
        ("1700000000 +0100", "%s %z"),
        ("1700000000 +01:00", "%s %:z"),
        ("-1", "%-s"),
        ("1700000000", "%-s"),
        ("1700000000", "%0s"),
        ("1700000000", "%_s"),
        ("7258118400", "%s"),
        ("8210298412799", "%s"),
        ("8210298412800", "%s"),
        ("12345678901234", "%s"),
    ];
    let mut t = Tally::default();
    for (s, f) in cases {
        check(s, f, &mut t);
    }
    assert!(t.ok >= 8 && t.err >= 5, "{} ok, {} err", t.ok, t.err);
}

#[test]
fn unsupported_specifiers_are_reported_as_such() {
    for f in ["%U", "%C", "%+", "%G", "%q", "%w"] {
        let e = k::NaiveDateTime::parse_from_str("1", f).unwrap_err();
        assert!(e.is_unsupported_specifier(), "{f}: {e}");
    }
    // Before the unsupported item, an earlier failure wins, as it does in chrono.
    let e = k::NaiveDateTime::parse_from_str("x", "%Y %U").unwrap_err();
    assert!(!e.is_unsupported_specifier());
}

#[test]
fn validate_format_matches_chrono_item_check() {
    let mut r = Rng::new(22);
    let n = cases();
    let mut bad = 0u64;
    for _ in 0..n {
        let len = r.range(1, 6);
        let mut p = String::new();
        for _ in 0..len {
            p.push_str(match r.below(4) {
                0 => r.pick_str(ODD),
                1 => r.pick_str(&["a", " ", "é", "-", "%e", "%-d"]),
                _ => r.pick_str(PIECES),
            });
        }
        // chrono accepts `%#z` as an item but fails (and `to_string` panics) when writing it.
        let items: Vec<_> = chrono::format::StrftimeItems::new(&p).collect();
        let chrono_ok = !items
            .iter()
            .any(|i| matches!(i, chrono::format::Item::Error))
            && {
                use std::fmt::Write;
                let dt = chrono::DateTime::from_timestamp(0, 0).unwrap();
                write!(String::new(), "{}", dt.format_with_items(items.into_iter())).is_ok()
            };
        let kaal_ok = kaal::validate_format(&p).is_ok();
        assert_eq!(chrono_ok, kaal_ok, "pattern {p:?}");
        bad += (!chrono_ok) as u64;
    }
    assert!(bad > n / 20, "too few invalid patterns: {bad}");
    report("validate_format", n);
}

#[test]
fn naive_date_time_range_edges() {
    // The last second of the last supported day, with and without a leap second.
    let last = k::NaiveDateTime::parse_from_str("262142-12-31 23:59:59", "%Y-%m-%d %H:%M:%S");
    assert!(last.is_err(), "%Y takes four digits unless signed");
    let last =
        k::NaiveDateTime::parse_from_str("+262142-12-31 23:59:59", "%Y-%m-%d %H:%M:%S").unwrap();
    assert_eq!(
        last.and_utc().timestamp(),
        chrono::NaiveDateTime::MAX.and_utc().timestamp()
    );
    let first =
        k::NaiveDateTime::parse_from_str("-262143-01-01 00:00:00", "%Y-%m-%d %H:%M:%S").unwrap();
    assert_eq!(
        first.and_utc().timestamp(),
        chrono::NaiveDateTime::MIN.and_utc().timestamp()
    );
    assert!(
        chrono::NaiveDateTime::parse_from_str("+262143-01-01 00:00:00", "%Y-%m-%d %H:%M:%S")
            .is_err()
    );
    assert!(
        k::NaiveDateTime::parse_from_str("+262143-01-01 00:00:00", "%Y-%m-%d %H:%M:%S").is_err()
    );
}
