//! Differential tests: kaal against chrono, requiring byte-identical output
//! and identical parse results (rejections included).

mod common;

use chrono::{Datelike as _, Timelike as _};
use common::{Rng, cases, report};
use kaal::compat as k;
use kaal::compat::Datelike as _;
use std::fmt::Write as _;

const NANO_CHOICES: [u32; 10] = [
    0,
    0,
    1,
    999,
    1_000,
    123_000,
    1_000_000,
    500_000_000,
    999_999_999,
    120_000_000,
];

fn chrono_min_max() -> (i64, i64) {
    (
        chrono::DateTime::<chrono::Utc>::MIN_UTC.timestamp(),
        chrono::DateTime::<chrono::Utc>::MAX_UTC.timestamp(),
    )
}

fn civil_secs(y: i32, m: u32, d: u32, h: u32, mi: u32, s: u32) -> Option<i64> {
    Some(
        chrono::NaiveDate::from_ymd_opt(y, m, d)?
            .and_hms_opt(h, mi, s)?
            .and_utc()
            .timestamp(),
    )
}

/// An interesting instant, biased toward edges, leap days and year boundaries.
fn gen_instant(r: &mut Rng) -> (i64, u32) {
    let (min, max) = chrono_min_max();
    let nanos = if r.below(3) == 0 {
        r.below(1_000_000_000) as u32
    } else {
        *r.pick(&NANO_CHOICES)
    };
    let secs = match r.below(9) {
        0 => r.range(min - 2, max + 2),
        1 => r.range(-1_000_000_000, 1_000_000_000),
        2 => r.range(-2_208_988_800, 4_102_444_800),
        3 => {
            let y = r.range(1600, 2400) as i32;
            let (m, d) = *r.pick(&[(2, 28), (2, 29), (3, 1), (12, 31), (1, 1)]);
            civil_secs(
                y,
                m,
                d,
                r.below(24) as u32,
                r.below(60) as u32,
                r.below(60) as u32,
            )
            .unwrap_or_else(|| civil_secs(y, 2, 28, 0, 0, 0).unwrap())
        }
        4 => {
            let y = r.range(-262_143, 262_142) as i32;
            civil_secs(
                y,
                r.range(1, 12) as u32,
                r.range(1, 28) as u32,
                r.below(24) as u32,
                r.below(60) as u32,
                r.below(60) as u32,
            )
            .unwrap()
        }
        5 => min + r.range(-3, 100_000),
        6 => max - r.range(-3, 100_000),
        7 => {
            civil_secs(*r.pick(&[0, 9999, 1, 9998, 1969, 1970]), 12, 31, 23, 59, 59).unwrap()
                + r.range(-172_800, 172_800)
        }
        _ => {
            civil_secs(*r.pick(&[0, 9999, -1, 10_000]), 1, 1, 0, 0, 0).unwrap()
                + r.range(-172_800, 172_800)
        }
    };
    (secs, nanos)
}

fn gen_offset(r: &mut Rng) -> i32 {
    match r.below(6) {
        0 => 0,
        1 => (r.range(-23, 23) * 3600) as i32,
        2 => (r.range(-23, 23) * 3600 + r.range(0, 59) * 60) as i32,
        3 => r.range(-86_399, 86_399) as i32,
        4 => *r.pick(&[
            86_399, -86_399, 86_340, -86_340, 19_800, 20_700, -12_600, 45,
        ]),
        _ => (r.range(-14, 14) * 3600) as i32,
    }
}

const FORMATS: [(chrono::SecondsFormat, kaal::SecondsFormat); 5] = [
    (chrono::SecondsFormat::Secs, kaal::SecondsFormat::Secs),
    (chrono::SecondsFormat::Millis, kaal::SecondsFormat::Millis),
    (chrono::SecondsFormat::Micros, kaal::SecondsFormat::Micros),
    (chrono::SecondsFormat::Nanos, kaal::SecondsFormat::Nanos),
    (chrono::SecondsFormat::AutoSi, kaal::SecondsFormat::AutoSi),
];

#[test]
fn range_constants_match() {
    let (min, max) = chrono_min_max();
    assert_eq!(kaal::Timestamp::MIN.as_secs(), min);
    assert_eq!(kaal::Timestamp::MAX.as_secs(), max);
    assert_eq!(
        chrono::DateTime::<chrono::Utc>::MAX_UTC.timestamp_subsec_nanos(),
        kaal::Timestamp::MAX.subsec_nanos()
    );
    assert!(chrono::DateTime::<chrono::Utc>::from_timestamp(min - 1, 0).is_none());
    assert!(kaal::Timestamp::new(min - 1, 0).is_none());
    assert!(chrono::DateTime::<chrono::Utc>::from_timestamp(max + 1, 0).is_none());
    assert!(kaal::Timestamp::new(max + 1, 0).is_none());
    report("range_constants", 4);
}

#[test]
fn utc_instants_format_identically() {
    let mut r = Rng::new(1);
    let n = cases();
    for _ in 0..n {
        let (secs, nanos) = gen_instant(&mut r);
        let c = chrono::DateTime::<chrono::Utc>::from_timestamp(secs, nanos);
        let kd = k::DateTime::<k::Utc>::from_timestamp(secs, nanos);
        assert_eq!(
            c.is_some(),
            kd.is_some(),
            "range disagreement at {secs}.{nanos}"
        );
        let (Some(c), Some(kd)) = (c, kd) else {
            continue;
        };

        assert_eq!(c.to_rfc3339(), kd.to_rfc3339(), "to_rfc3339 {secs}.{nanos}");
        for (cf, kf) in FORMATS {
            for z in [false, true] {
                assert_eq!(
                    c.to_rfc3339_opts(cf, z),
                    kd.to_rfc3339_opts(kf, z),
                    "{cf:?} z={z} {secs}.{nanos}"
                );
            }
        }
        assert_eq!(c.to_string(), kd.to_string(), "Display {secs}.{nanos}");
        assert_eq!(format!("{c:?}"), format!("{kd:?}"), "Debug {secs}.{nanos}");
        assert_eq!(c.timestamp(), kd.timestamp());
        assert_eq!(c.timestamp_millis(), kd.timestamp_millis());
        assert_eq!(c.timestamp_micros(), kd.timestamp_micros());
        assert_eq!(c.timestamp_nanos_opt(), kd.timestamp_nanos_opt());
        assert_eq!(c.timestamp_subsec_nanos(), kd.timestamp_subsec_nanos());
        assert_eq!(c.timestamp_subsec_millis(), kd.timestamp_subsec_millis());
        assert_eq!(c.timestamp_subsec_micros(), kd.timestamp_subsec_micros());
        assert_eq!(
            (
                c.year(),
                c.month(),
                c.day(),
                c.ordinal(),
                c.weekday().to_string()
            ),
            (
                kd.year(),
                kd.month(),
                kd.day(),
                k::Datelike::ordinal(&kd),
                k::Datelike::weekday(&kd).to_string()
            )
        );
        assert_eq!(
            (c.hour(), c.minute(), c.second(), c.nanosecond()),
            (
                k::Timelike::hour(&kd),
                k::Timelike::minute(&kd),
                k::Timelike::second(&kd),
                k::Timelike::nanosecond(&kd)
            )
        );
        assert_eq!(c.date_naive().to_string(), kd.date_naive().to_string());
    }
    report("utc_instants_format", n);
}

#[test]
fn fixed_offset_instants_format_identically() {
    let mut r = Rng::new(2);
    let n = cases();
    let (min, max) = chrono_min_max();
    let mut ran = 0;
    for _ in 0..n {
        let (secs, nanos) = gen_instant(&mut r);
        // chrono panics when the local civil time leaves its own range.
        if secs < min + 200_000 || secs > max - 200_000 {
            continue;
        }
        let off = gen_offset(&mut r);
        let c = chrono::DateTime::<chrono::Utc>::from_timestamp(secs, nanos)
            .unwrap()
            .with_timezone(&chrono::FixedOffset::east_opt(off).unwrap());
        let kd = k::DateTime::<k::Utc>::from_timestamp(secs, nanos)
            .unwrap()
            .with_timezone(&k::FixedOffset::east_opt(off).unwrap());
        let tag = format!("{secs}.{nanos} off={off}");
        assert_eq!(c.to_rfc3339(), kd.to_rfc3339(), "{tag}");
        for (cf, kf) in FORMATS {
            for z in [false, true] {
                assert_eq!(
                    c.to_rfc3339_opts(cf, z),
                    kd.to_rfc3339_opts(kf, z),
                    "{cf:?} z={z} {tag}"
                );
            }
        }
        assert_eq!(c.to_string(), kd.to_string(), "Display {tag}");
        assert_eq!(format!("{c:?}"), format!("{kd:?}"), "Debug {tag}");
        assert_eq!(
            c.date_naive().to_string(),
            kd.date_naive().to_string(),
            "{tag}"
        );
        assert_eq!(
            c.weekday().to_string(),
            k::Datelike::weekday(&kd).to_string(),
            "{tag}"
        );
        assert_eq!(c.offset().to_string(), kd.offset().to_string(), "{tag}");
        ran += 1;
    }
    report("fixed_offset_instants_format", ran);
}

// ---------------------------------------------------------------- parsing

fn parse_case(s: &str) {
    let c = chrono::DateTime::parse_from_rfc3339(s);
    let kz = kaal::Zoned::parse_rfc3339(s);
    let kc = k::DateTime::<k::FixedOffset>::parse_from_rfc3339(s);
    match (&c, &kz) {
        (Ok(c), Ok(z)) => {
            let leap = c.timestamp_subsec_nanos() >= 1_000_000_000;
            let (esecs, enanos) = if leap {
                (
                    c.timestamp() + 1,
                    c.timestamp_subsec_nanos() - 1_000_000_000,
                )
            } else {
                (c.timestamp(), c.timestamp_subsec_nanos())
            };
            assert_eq!(
                (esecs, enanos, c.offset().local_minus_utc()),
                (
                    z.timestamp().as_secs(),
                    z.timestamp().subsec_nanos(),
                    z.offset().as_secs()
                ),
                "parsed values differ for {s:?}"
            );
            let kc = kc.unwrap();
            assert_eq!(kc.timestamp(), z.timestamp().as_secs());
        }
        (Err(ce), Err(ke)) => {
            assert_eq!(
                ce.to_string(),
                ke.to_string(),
                "error message differs for {s:?}"
            );
            assert!(kc.is_err());
        }
        _ => panic!("accept/reject mismatch for {s:?}: chrono={c:?} kaal={kz:?}"),
    }
}

const ALPHABET: &[char] = &[
    '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', '0', '1', '-', ':', 'T', 't', ' ', 'Z', 'z',
    '+', '.', '\u{2212}', 'x', '\u{e9}', '/', ',',
];

fn mutate(r: &mut Rng, base: &str) -> String {
    let mut chars: Vec<char> = base.chars().collect();
    for _ in 0..r.range(1, 3) {
        if chars.is_empty() {
            chars.push(*r.pick(ALPHABET));
            continue;
        }
        let i = r.below(chars.len() as u64) as usize;
        match r.below(7) {
            0 => chars[i] = *r.pick(ALPHABET),
            1 => {
                chars.remove(i);
            }
            2 => chars.insert(i, *r.pick(ALPHABET)),
            3 => chars.truncate(i),
            4 => {
                chars[i] = if chars[i].is_ascii_digit() {
                    *r.pick(&['0', '9', '6', '5', '2'])
                } else {
                    chars[i]
                }
            }
            5 => {
                let extra: String = (0..r.range(1, 12))
                    .map(|_| char::from(b'0' + r.below(10) as u8))
                    .collect();
                let at = chars
                    .iter()
                    .position(|&c| c == '.')
                    .map_or(chars.len(), |p| p + 1);
                for (j, e) in extra.chars().enumerate() {
                    chars.insert((at + j).min(chars.len()), e);
                }
            }
            _ => {
                let tail = *r.pick(&[
                    "Z",
                    "z",
                    "+09:00",
                    "-00:00",
                    "+0900",
                    "+09",
                    "+24:00",
                    "-23:59",
                    "+23:60",
                    "\u{2212}05:30",
                    " UTC",
                    "+99:00",
                ]);
                chars.truncate(19.min(chars.len()));
                chars.extend(tail.chars());
            }
        }
    }
    chars.into_iter().collect()
}

#[test]
fn rfc3339_parse_matches_chrono_on_valid_and_mutated_input() {
    let mut r = Rng::new(3);
    let n = cases();
    for _ in 0..n {
        let (secs, nanos) = loop {
            let (s, n) = gen_instant(&mut r);
            if (-62_135_596_800 + 200_000..253_402_300_799 - 200_000).contains(&s) {
                break (s, n);
            }
        };
        let off = gen_offset(&mut r);
        let c = chrono::DateTime::<chrono::Utc>::from_timestamp(secs, nanos)
            .unwrap()
            .with_timezone(&chrono::FixedOffset::east_opt(off).unwrap());
        let (cf, _) = *r.pick(&FORMATS);
        let base = c.to_rfc3339_opts(cf, r.below(2) == 0);
        parse_case(&base);
        for _ in 0..4 {
            parse_case(&mutate(&mut r, &base));
        }
    }
    report("rfc3339_parse_mutated", n * 5);
}

#[test]
fn rfc3339_parse_matches_chrono_on_garbage_and_edges() {
    let mut r = Rng::new(4);
    let n = cases();
    for _ in 0..n {
        let len = r.below(40) as usize;
        let s: String = (0..len).map(|_| *r.pick(ALPHABET)).collect();
        parse_case(&s);
        // Template with random digits: mostly-valid shape, wrong values.
        let t: String = "dddd-dd-ddTdd:dd:dd.dddZ"
            .chars()
            .map(|c| {
                if c == 'd' {
                    char::from(b'0' + r.below(10) as u8)
                } else {
                    c
                }
            })
            .collect();
        parse_case(&t);
        let t2: String = "dddd-dd-dd dd:dd:dd+dd:dd"
            .chars()
            .map(|c| {
                if c == 'd' {
                    char::from(b'0' + r.below(10) as u8)
                } else {
                    c
                }
            })
            .collect();
        parse_case(&t2);
    }
    for s in [
        "",
        "2020-01-01T00:00:00Z",
        "2020-01-01t00:00:00z",
        "2020-01-01 00:00:00Z",
        "2020-01-01T00:00:00.Z",
        "2020-01-01T00:00:00.1Z",
        "2020-01-01T00:00:00.123456789123Z",
        "2020-01-01T00:00:00+23:59",
        "2020-01-01T00:00:00-23:59",
        "2020-01-01T00:00:00+24:00",
        "2020-01-01T00:00:00+00:60",
        "2020-01-01T00:00:00+0000",
        "2020-01-01T00:00:00+00",
        "2020-01-01T00:00:00\u{2212}05:30",
        "2020-02-29T23:59:60Z",
        "2020-06-30T23:59:60.5Z",
        "2020-01-01T24:00:00Z",
        "2020-01-01T00:60:00Z",
        "2020-01-01T00:00:61Z",
        "2019-02-29T00:00:00Z",
        "0000-01-01T00:00:00Z",
        "0000-01-01T00:00:00+23:59",
        "9999-12-31T23:59:59.999999999Z",
        "9999-12-31T23:59:59-23:59",
        " 2020-01-01T00:00:00Z",
        "2020-01-01T00:00:00Z ",
        "2020-01-01T00:00:00Zjunk",
        "+2020-01-01T00:00:00Z",
        "2020-1-1T0:0:0Z",
        "2020-01-01T00:00:00 UTC",
        "2020-01-01T00:00:00\u{e9}",
        "20200101T000000Z",
    ] {
        parse_case(s);
    }
    report("rfc3339_parse_garbage_edges", n * 3 + 32);
}

fn relaxed_case(s: &str) {
    let c = s.parse::<chrono::DateTime<chrono::FixedOffset>>();
    let kz = s.parse::<kaal::Zoned>();
    let kc = s.parse::<k::DateTime<k::FixedOffset>>();
    let ku = s.parse::<k::DateTime<k::Utc>>();
    let kt = s.parse::<kaal::Timestamp>();
    match (&c, &kz) {
        (Ok(c), Ok(z)) => {
            let leap = c.timestamp_subsec_nanos() >= 1_000_000_000;
            let (esecs, enanos) = if leap {
                (
                    c.timestamp() + 1,
                    c.timestamp_subsec_nanos() - 1_000_000_000,
                )
            } else {
                (c.timestamp(), c.timestamp_subsec_nanos())
            };
            assert_eq!(
                (esecs, enanos, c.offset().local_minus_utc()),
                (
                    z.timestamp().as_secs(),
                    z.timestamp().subsec_nanos(),
                    z.offset().as_secs()
                ),
                "relaxed parse values differ for {s:?}"
            );
            assert_eq!(kc.unwrap().timestamp(), z.timestamp().as_secs());
            assert_eq!(ku.unwrap().timestamp(), z.timestamp().as_secs());
            assert_eq!(kt.unwrap(), z.timestamp());
        }
        (Err(ce), Err(ke)) => {
            assert_eq!(
                ce.to_string(),
                ke.to_string(),
                "relaxed error message differs for {s:?}"
            );
            assert!(kc.is_err() && ku.is_err() && kt.is_err());
        }
        _ => panic!("relaxed accept/reject mismatch for {s:?}: chrono={c:?} kaal={kz:?}"),
    }
}

fn sprinkle_space(r: &mut Rng, s: &str) -> String {
    let mut out = String::new();
    for ch in s.chars() {
        if r.below(9) == 0 {
            out.push_str(r.pick_str(&[" ", "  ", "\t", "\n", "\u{2003}"]));
        }
        out.push(ch);
    }
    out
}

#[test]
fn relaxed_from_str_matches_chrono() {
    let mut r = Rng::new(13);
    let n = cases();
    for _ in 0..n {
        let (secs, nanos) = gen_instant(&mut r);
        let off = gen_offset(&mut r);
        let (min, max) = chrono_min_max();
        if secs < min + 200_000 || secs > max - 200_000 {
            continue;
        }
        let c = chrono::DateTime::<chrono::Utc>::from_timestamp(secs, nanos)
            .unwrap()
            .with_timezone(&chrono::FixedOffset::east_opt(off).unwrap());
        let (cf, _) = *r.pick(&FORMATS);
        let base = c.to_rfc3339_opts(cf, r.below(2) == 0);
        relaxed_case(&base);
        relaxed_case(&c.to_string());
        relaxed_case(&format!("{c:?}"));
        for _ in 0..3 {
            relaxed_case(&mutate(&mut r, &base));
            relaxed_case(&sprinkle_space(&mut r, &base));
        }
        // unpadded fields, no-colon offsets, UTC, spaces after separators
        let y = r.range(-300_000, 300_000);
        let t = format!(
            "{}{}-{}-{}{}{}:{}:{}{}{}",
            if y < 0 {
                "-"
            } else if r.below(2) == 0 {
                "+"
            } else {
                ""
            },
            y.abs() % (if r.below(2) == 0 { 10_000 } else { 1_000_000 }),
            r.range(0, 13),
            r.range(0, 32),
            r.pick(&["T", " ", "t", "x"]),
            r.range(0, 25),
            r.range(0, 61),
            r.range(0, 62),
            r.pick(&["", ".5", ".123456789012", ".", ".x"]),
            r.pick(&[
                "Z",
                " UTC",
                "utc",
                "+0900",
                "+09 00",
                "-09:30",
                "+9",
                "\u{2212}0100",
                " +05:30"
            ])
        );
        relaxed_case(&t);
    }
    report("relaxed_from_str", n * 10);
}

#[test]
fn relaxed_from_str_garbage() {
    let mut r = Rng::new(14);
    let n = cases();
    for _ in 0..n {
        let len = r.below(36) as usize;
        let s: String = (0..len).map(|_| *r.pick(ALPHABET)).collect();
        relaxed_case(&s);
        let t: String = "dddd-dd-ddTdd:dd:dd.dddZ"
            .chars()
            .map(|c| {
                if c == 'd' {
                    char::from(b'0' + r.below(10) as u8)
                } else {
                    c
                }
            })
            .collect();
        relaxed_case(&sprinkle_space(&mut r, &t));
    }
    for s in [
        "2012-12-12 12:12:12+0000",
        "2012-12-12T12:12:12 UTC",
        "+10000-01-01T00:00:00Z",
        "-0001-12-31T23:59:59Z",
        "+262142-12-31T23:59:59.999999999Z",
        "-262143-01-01T00:00:00Z",
        "+262143-01-01T00:00:00Z",
        "2020-1-1 1:1:1Z",
        "  2020-01-01T00:00:00Z  ",
        "2020 - 01 - 01 T00:00:00Z",
    ] {
        relaxed_case(s);
    }
    report("relaxed_garbage", n * 2 + 10);
}

// ------------------------------------------------------------------ strftime

const SPECS: &[&str] = &[
    "Y", "C", "y", "m", "d", "e", "j", "H", "k", "I", "l", "M", "S", "f", "a", "A", "b", "B", "h",
    "p", "P", "u", "w", "z", ":z", "::z", ":::z", "Z", "s", "F", "T", "R", "D", "r", "c", "x", "X",
    "v", "%", ".f", ".3f", ".6f", ".9f", "3f", "6f", "9f", "n", "t", "U", "W", "G", "V", "q", "Q",
    ".4f", ":", "E", "", "+", "g", "L", "N",
];
const FLAGS: &[&str] = &["", "", "", "-", "0", "_", "#", "-", "_", "--"];

fn gen_pattern(r: &mut Rng, allow_c: bool) -> String {
    let mut p = String::new();
    for _ in 0..r.range(1, 4) {
        match r.below(5) {
            0 => p.push_str(r.pick_str(&["-", " ", ":", "/", "T", "abc", "é", "%%"])),
            _ => {
                let spec = loop {
                    let s = *r.pick(SPECS);
                    if allow_c || (s != "C") {
                        break s;
                    }
                };
                p.push('%');
                p.push_str(r.pick_str(FLAGS));
                p.push_str(spec);
            }
        }
    }
    p
}

fn chrono_fmt<Tz: chrono::TimeZone>(dt: &chrono::DateTime<Tz>, p: &str) -> Option<String>
where
    Tz::Offset: std::fmt::Display,
{
    let mut s = String::new();
    write!(s, "{}", dt.format(p)).ok().map(|_| s)
}

#[test]
fn strftime_matches_chrono() {
    let mut r = Rng::new(5);
    let n = cases();
    let mut compared = 0u64;
    for _ in 0..n {
        let (secs, nanos) = gen_instant(&mut r);
        // %C prints garbage in chrono outside years 0..=9999 (a u8 cast); kaal prints the
        // century. Keep %C inside the range where both agree.
        let in_c_range = (1..=9998).contains(&civil_year(secs));
        if secs.abs() > 8_000_000_000_000 {
            continue;
        }
        let p = gen_pattern(&mut r, in_c_range);
        let off = gen_offset(&mut r);
        let cu = chrono::DateTime::<chrono::Utc>::from_timestamp(secs, nanos).unwrap();
        let cf = cu.with_timezone(&chrono::FixedOffset::east_opt(off).unwrap());
        let ku = k::DateTime::<k::Utc>::from_timestamp(secs, nanos).unwrap();
        let kf = ku.with_timezone(&k::FixedOffset::east_opt(off).unwrap());
        let render = |dt: &dyn std::fmt::Display| {
            let mut s = String::new();
            write!(s, "{dt}").ok().map(|_| s)
        };
        assert_eq!(
            chrono_fmt(&cu, &p),
            render(&ku.format(&p)),
            "utc pattern {p:?} at {secs}.{nanos}"
        );
        assert_eq!(
            chrono_fmt(&cf, &p),
            render(&kf.format(&p)),
            "fixed pattern {p:?} at {secs}.{nanos} off {off}"
        );
        // The native API must agree with the compat one.
        let native = kaal::Timestamp::new(secs, nanos).unwrap().format(&p).ok();
        assert_eq!(chrono_fmt(&cu, &p), native, "native utc pattern {p:?}");
        compared += 3;
    }
    report("strftime", compared);
}

fn civil_year(secs: i64) -> i64 {
    chrono::DateTime::<chrono::Utc>::from_timestamp(secs, 0).map_or(0, |d| d.year() as i64)
}

#[test]
fn strftime_every_supported_spec_on_fixed_samples() {
    let samples = [
        (0i64, 0u32),
        (1_700_000_000, 26_490_000),
        (-1, 999_999_999),
        (951_782_400, 0),
        (253_402_300_799, 1),
        (-62_167_219_200, 0),
    ];
    let mut count = 0;
    for (secs, nanos) in samples {
        for off in [0, 19_800, -12_600, 3601, -86_399] {
            let cf = chrono::DateTime::<chrono::Utc>::from_timestamp(secs, nanos)
                .unwrap()
                .with_timezone(&chrono::FixedOffset::east_opt(off).unwrap());
            let kf = k::DateTime::<k::Utc>::from_timestamp(secs, nanos)
                .unwrap()
                .with_timezone(&k::FixedOffset::east_opt(off).unwrap());
            for spec in SPECS {
                if *spec == "C" && !(1..=9998).contains(&civil_year(secs)) {
                    continue;
                }
                for flag in ["", "-", "0", "_", "^", "#"] {
                    let p = format!("[%{flag}{spec}]");
                    let mut s = String::new();
                    let ours = write!(s, "{}", kf.format(&p)).ok().map(|_| s);
                    assert_eq!(
                        chrono_fmt(&cf, &p),
                        ours,
                        "pattern {p} at {secs}.{nanos} off {off}"
                    );
                    count += 1;
                }
            }
        }
    }
    report("strftime_specs_x_flags", count);
}

// ----------------------------------------------------------------- Duration

fn gen_i64(r: &mut Rng) -> i64 {
    match r.below(6) {
        0 => r.range(-1000, 1000),
        1 => r.range(-10_000_000_000, 10_000_000_000),
        2 => r.next() as i64,
        3 => *r.pick(&[
            i64::MAX,
            i64::MIN,
            i64::MAX / 1000,
            i64::MIN / 1000,
            i64::MAX / 1000 + 1,
            9_223_372_036_854_775,
            -9_223_372_036_854_775,
            i64::MAX / 3600,
            i64::MAX / 86_400,
            i64::MAX / 604_800,
        ]),
        4 => r.range(-1_000_000_000_000_000, 1_000_000_000_000_000),
        _ => r.range(-100_000, 100_000) * 1_000_000,
    }
}

fn same_span(c: chrono::TimeDelta, s: kaal::Span, tag: &str) {
    assert_eq!(c.num_seconds(), s.num_seconds(), "{tag}");
    assert_eq!(c.num_milliseconds(), s.num_milliseconds(), "{tag}");
    assert_eq!(c.num_microseconds(), s.num_microseconds(), "{tag}");
    assert_eq!(c.num_nanoseconds(), s.num_nanoseconds(), "{tag}");
    assert_eq!(c.num_minutes(), s.num_minutes(), "{tag}");
    assert_eq!(c.num_hours(), s.num_hours(), "{tag}");
    assert_eq!(c.num_days(), s.num_days(), "{tag}");
    assert_eq!(c.num_weeks(), s.num_weeks(), "{tag}");
    assert_eq!(c.subsec_nanos(), s.subsec_nanos(), "{tag}");
    assert_eq!(c.to_string(), s.to_string(), "Display {tag}");
    assert_eq!(c.is_zero(), s.is_zero(), "{tag}");
    assert_eq!(c < chrono::TimeDelta::zero(), s.is_negative(), "{tag}");
    assert_eq!(c.abs().to_string(), s.abs().to_string(), "{tag}");
    #[cfg(feature = "std")]
    assert_eq!(c.to_std().ok(), s.to_std().ok(), "to_std {tag}");
}

#[test]
fn span_constructors_and_accessors_match() {
    let mut r = Rng::new(6);
    let n = cases();
    for _ in 0..n {
        let v = gen_i64(&mut r);
        let tag = format!("v={v}");
        macro_rules! both {
            ($try:ident) => {{
                let c = chrono::TimeDelta::$try(v);
                let s = kaal::Span::$try(v);
                assert_eq!(c.is_some(), s.is_some(), "{} {}", stringify!($try), tag);
                if let (Some(c), Some(s)) = (c, s) {
                    same_span(c, s, &format!("{} {}", stringify!($try), tag));
                }
            }};
        }
        both!(try_weeks);
        both!(try_days);
        both!(try_hours);
        both!(try_minutes);
        both!(try_seconds);
        both!(try_milliseconds);
        same_span(
            chrono::TimeDelta::microseconds(v),
            kaal::Span::microseconds(v),
            &format!("us {tag}"),
        );
        same_span(
            chrono::TimeDelta::nanoseconds(v),
            kaal::Span::nanoseconds(v),
            &format!("ns {tag}"),
        );
    }
    report("span_constructors", n * 8);
}

#[test]
fn span_arithmetic_and_conversions_match() {
    let mut r = Rng::new(7);
    let n = cases();
    for _ in 0..n {
        let (a, b) = (gen_i64(&mut r), gen_i64(&mut r));
        let Some(ca) = chrono::TimeDelta::try_milliseconds(a) else {
            assert!(kaal::Span::try_milliseconds(a).is_none());
            continue;
        };
        let cb = chrono::TimeDelta::microseconds(b);
        let ka = kaal::Span::milliseconds(a);
        let kb = kaal::Span::microseconds(b);
        let tag = format!("a={a} b={b}");
        assert_eq!(
            ca.checked_add(&cb).is_some(),
            ka.checked_add(kb).is_some(),
            "add {tag}"
        );
        if let (Some(c), Some(s)) = (ca.checked_add(&cb), ka.checked_add(kb)) {
            same_span(c, s, &format!("add {tag}"));
        }
        assert_eq!(
            ca.checked_sub(&cb).is_some(),
            ka.checked_sub(kb).is_some(),
            "sub {tag}"
        );
        if let (Some(c), Some(s)) = (ca.checked_sub(&cb), ka.checked_sub(kb)) {
            same_span(c, s, &format!("sub {tag}"));
        }
        same_span(-ca, -ka, &format!("neg {tag}"));
        assert_eq!(ca.cmp(&cb), ka.cmp(&kb), "cmp {tag}");
        // Mul/Div by small factors on spans that cannot overflow.
        let f = r.range(-1000, 1000) as i32;
        let small_c = chrono::TimeDelta::try_milliseconds(a % 1_000_000_000).unwrap();
        let small_k = kaal::Span::milliseconds(a % 1_000_000_000);
        same_span(small_c * f, small_k * f, &format!("mul {f} {tag}"));
        if f != 0 {
            same_span(small_c / f, small_k / f, &format!("div {f} {tag}"));
        }
        // std conversions
        #[cfg(feature = "std")]
        {
            let std =
                std::time::Duration::new(r.next() >> r.below(60), r.below(1_000_000_000) as u32);
            let cs = chrono::TimeDelta::from_std(std).ok();
            let ks = kaal::Span::from_std(std).ok();
            assert_eq!(cs.is_some(), ks.is_some(), "from_std {std:?}");
            if let (Some(c), Some(s)) = (cs, ks) {
                same_span(c, s, &format!("from_std {std:?}"));
            }
        }
    }
    report("span_arithmetic", n * 9);
}

#[test]
fn datetime_plus_minus_duration_matches() {
    let mut r = Rng::new(8);
    let n = cases();
    for _ in 0..n {
        let (secs, nanos) = gen_instant(&mut r);
        let v = gen_i64(&mut r);
        let c = chrono::DateTime::<chrono::Utc>::from_timestamp(secs, nanos);
        let kd = k::DateTime::<k::Utc>::from_timestamp(secs, nanos);
        assert_eq!(c.is_some(), kd.is_some(), "from_timestamp({secs}, {nanos})");
        let (Some(c), Some(kd)) = (c, kd) else {
            continue;
        };
        let (Some(cd), Some(kd2)) = (
            chrono::TimeDelta::try_seconds(v),
            kaal::Span::try_seconds(v),
        ) else {
            continue;
        };
        let tag = format!("{secs}.{nanos} +{v}s");
        let (ca, ka) = (c.checked_add_signed(cd), kd.checked_add_signed(kd2));
        assert_eq!(ca.is_some(), ka.is_some(), "add {tag}");
        if let (Some(x), Some(y)) = (ca, ka) {
            assert_eq!(
                x.to_rfc3339_opts(chrono::SecondsFormat::Nanos, true),
                y.to_rfc3339_opts(kaal::SecondsFormat::Nanos, true),
                "{tag}"
            );
        }
        let (cs, ks) = (c.checked_sub_signed(cd), kd.checked_sub_signed(kd2));
        assert_eq!(cs.is_some(), ks.is_some(), "sub {tag}");
        if let (Some(x), Some(y)) = (cs, ks) {
            assert_eq!(x.timestamp(), y.timestamp(), "{tag}");
        }
        // difference of two instants
        let (s2, n2) = gen_instant(&mut r);
        let c2 = chrono::DateTime::<chrono::Utc>::from_timestamp(s2, n2);
        let k2 = k::DateTime::<k::Utc>::from_timestamp(s2, n2);
        assert_eq!(c2.is_some(), k2.is_some(), "from_timestamp({s2}, {n2})");
        let (Some(c2), Some(k2)) = (c2, k2) else {
            continue;
        };
        // chrono panics when the difference overflows its TimeDelta; compare only when it fits.
        if let Some(d) = c
            .signed_duration_since(c2)
            .checked_add(&chrono::TimeDelta::zero())
        {
            if (s2 - secs).abs() < 9_000_000_000_000 {
                same_span(
                    d,
                    kd.signed_duration_since(k2),
                    &format!("diff {secs} {s2}"),
                );
            }
        }
    }
    report("datetime_add_sub", n * 3);
}

// --------------------------------------------------------------------- Dates

#[test]
fn naive_date_matches() {
    let mut r = Rng::new(9);
    let n = cases();
    for _ in 0..n {
        let y = match r.below(4) {
            0 => r.range(-262_150, 262_150),
            1 => r.range(1900, 2100),
            2 => *r.pick(&[-262_143, 262_142, -262_144, 262_143, 0, 9999, 10_000, -1]),
            _ => r.range(-10_000, 20_000),
        } as i32;
        let (m, d) = (r.range(0, 13) as u32, r.range(0, 32) as u32);
        let c = chrono::NaiveDate::from_ymd_opt(y, m, d);
        let kd = k::NaiveDate::from_ymd_opt(y, m, d);
        assert_eq!(c.is_some(), kd.is_some(), "{y}-{m}-{d}");
        let (Some(c), Some(kd)) = (c, kd) else {
            continue;
        };
        assert_eq!(c.to_string(), kd.to_string());
        assert_eq!(format!("{c:?}"), format!("{kd:?}"));
        assert_eq!(
            c.weekday().to_string(),
            k::Datelike::weekday(&kd).to_string()
        );
        assert_eq!(c.ordinal(), k::Datelike::ordinal(&kd));
        assert_eq!(
            c.succ_opt().map(|d| d.to_string()),
            kd.succ_opt().map(|d| d.to_string())
        );
        assert_eq!(
            c.pred_opt().map(|d| d.to_string()),
            kd.pred_opt().map(|d| d.to_string())
        );
        // Operators with a duration: only whole days count, out of range is a panic in both.
        let secs = match r.below(3) {
            0 => r.range(-100_000_000_000, 100_000_000_000),
            1 => r.range(-40_000, 40_000) * 86_400 + r.range(-86_399, 86_399),
            _ => r.range(-20_000_000, 20_000_000),
        };
        if let (Some(cdur), Some(kdur)) = (
            chrono::TimeDelta::try_seconds(secs),
            kaal::Span::try_seconds(secs),
        ) {
            assert_eq!(
                c.checked_add_signed(cdur).map(|d| d.to_string()),
                kd.checked_add_signed(kdur).map(|d| d.to_string()),
                "{c} + {secs}s"
            );
            if let Some(sum) = c.checked_add_signed(cdur) {
                assert_eq!((kd + kdur).to_string(), sum.to_string());
            }
            if let Some(diff) = c.checked_sub_signed(cdur) {
                assert_eq!((kd - kdur).to_string(), diff.to_string());
                let mut ka = kd;
                ka -= kdur;
                assert_eq!(ka.to_string(), diff.to_string());
            }
        }
        if let Some(other) = chrono::NaiveDate::from_ymd_opt(y.rem_euclid(5000), 6, 15) {
            let kother = k::NaiveDate::from_ymd(y.rem_euclid(5000), 6, 15);
            let (cd, kdd) = (c - other, kd - kother);
            assert_eq!(
                (cd.num_days(), cd.num_seconds()),
                (kdd.num_days(), kdd.num_seconds())
            );
        }
        let s = c.to_string();
        assert_eq!(
            s.parse::<chrono::NaiveDate>().unwrap().to_string(),
            s.parse::<k::NaiveDate>().unwrap().to_string()
        );
        let p = gen_pattern(&mut r, false);
        let mut cs = String::new();
        let cr = write!(cs, "{}", c.format(&p)).ok().map(|_| cs);
        let mut ks = String::new();
        let kr = write!(ks, "{}", kd.format(&p)).ok().map(|_| ks);
        assert_eq!(cr, kr, "naive date pattern {p:?} on {c}");
        let delta = r.range(-1_000_000, 1_000_000);
        let other = chrono::NaiveDate::from_ymd_opt(y.clamp(-200_000, 200_000), 6, 15).unwrap();
        let kother = k::NaiveDate::from_ymd(y.clamp(-200_000, 200_000), 6, 15);
        assert_eq!(
            c.signed_duration_since(other).num_days(),
            kd.signed_duration_since(kother).num_days()
        );
        let cd = chrono::TimeDelta::try_days(delta).unwrap();
        assert_eq!(
            c.checked_add_signed(cd).map(|d| d.to_string()),
            kd.checked_add_signed(kaal::Span::days(delta))
                .map(|d| d.to_string()),
            "add days {delta} to {c}"
        );
    }
    report("naive_date", n);
}

#[test]
fn invalid_date_strings_rejected_like_chrono() {
    for s in [
        "2020-02-30",
        "2020-13-01",
        "2020-00-10",
        "2020-01-00",
        "20200101",
        "2020-01-01x",
        "",
        "abcd-ef-gh",
        "-0001-01-01",
        "+12345-06-07",
        "0000-01-01",
    ] {
        let c = s.parse::<chrono::NaiveDate>();
        let kd = s.parse::<k::NaiveDate>();
        assert_eq!(c.is_ok(), kd.is_ok(), "{s:?}: chrono={c:?} kaal={kd:?}");
        if let (Ok(c), Ok(kd)) = (c, kd) {
            assert_eq!(c.to_string(), kd.to_string(), "{s:?}");
        }
    }
    report("naive_date_strings", 11);
}

/// Month arithmetic against chrono: identical clamping, identical range edges.
#[test]
fn months_match_chrono() {
    let n = cases();
    let mut r = Rng::new(0x6d6f_6e74_6873);
    let fixed = k::FixedOffset::east_opt(3600).unwrap();
    let cfixed = chrono::FixedOffset::east_opt(3600).unwrap();
    for _ in 0..n {
        let (y, m, d) = match r.below(6) {
            0 => (
                r.range(-262_143, 262_142) as i32,
                r.range(1, 12) as u32,
                r.range(1, 31) as u32,
            ),
            1 => (
                r.range(1900, 2100) as i32,
                *r.pick(&[1u32, 2, 3, 5, 8, 12]),
                *r.pick(&[28u32, 29, 30, 31]),
            ),
            2 => (r.range(-10_000, 10_000) as i32, 1, 31),
            3 => (2024, 2, 29),
            4 => (
                r.range(-262_143, -262_000) as i32,
                r.range(1, 12) as u32,
                r.range(1, 31) as u32,
            ),
            _ => (
                r.range(262_000, 262_142) as i32,
                r.range(1, 12) as u32,
                r.range(1, 31) as u32,
            ),
        };
        let (Some(cd), Some(kd)) = (
            chrono::NaiveDate::from_ymd_opt(y, m, d),
            k::NaiveDate::from_ymd_opt(y, m, d),
        ) else {
            continue;
        };
        let months = r.range(0, 2400) as u32;
        let cm = chrono::Months::new(months);
        let km = kaal::Months::new(months);

        assert_eq!(
            cd.checked_add_months(cm).map(|d| d.to_string()),
            kd.checked_add_months(km).map(|d| d.into_date().to_string()),
            "add {months} months to {cd}"
        );
        assert_eq!(
            cd.checked_sub_months(cm).map(|d| d.to_string()),
            kd.checked_sub_months(km).map(|d| d.into_date().to_string()),
            "sub {months} months from {cd}"
        );

        let cdt = cd.and_hms_opt(12, 34, 56).unwrap().and_utc();
        let kts = kaal::Timestamp::from_secs(cdt.timestamp()).unwrap();
        assert_eq!(
            cdt.checked_add_months(cm).map(|d| d.to_rfc3339()),
            kts.checked_add_months(months as i64)
                .map(|t| t.to_rfc3339()),
            "utc add {months} months to {cd}"
        );

        if (1600..=2400).contains(&y) {
            let c = <chrono::FixedOffset as chrono::TimeZone>::with_ymd_and_hms(
                &cfixed, y, m, d, 23, 30, 0,
            )
            .single();
            let kz = <k::FixedOffset as k::TimeZone>::with_ymd_and_hms(&fixed, y, m, d, 23, 30, 0)
                .single();
            assert_eq!(c.is_some(), kz.is_some(), "fixed offset construct {cd}");
            if let (Some(c), Some(kz)) = (c, kz) {
                assert_eq!(
                    c.checked_add_months(cm).map(|d| d.to_rfc3339()),
                    kz.checked_add_months(km).map(|d| d.to_rfc3339()),
                    "fixed offset add {months} months to {cd}"
                );
            }
        }
    }
    report("months", n);
}

/// RFC 2822 against chrono: identical output, identical accept/reject decisions.
#[test]
fn rfc2822_matches_chrono() {
    use chrono::TimeZone as _;

    let mut r = Rng::new(0x2822_2822);
    let offsets = [
        0,
        3600,
        -5 * 3600,
        5 * 3600 + 1800,
        -3 * 3600 - 1800,
        14 * 3600,
        -12 * 3600,
    ];
    let mut compared = 0u64;
    for _ in 0..cases() {
        let y = r.range(1, 9999) as i32;
        let m = r.range(1, 12) as u32;
        let d = r.range(1, 31) as u32;
        let Some(nd) = chrono::NaiveDate::from_ymd_opt(y, m, d) else {
            continue;
        };
        let naive = nd
            .and_hms_opt(r.below(24) as u32, r.below(60) as u32, r.below(60) as u32)
            .unwrap();
        let off_secs = *r.pick(&offsets);
        let off = chrono::FixedOffset::east_opt(off_secs).unwrap();
        let dt = off.from_local_datetime(&naive).unwrap();
        let kz = kaal::Zoned::parse_rfc3339(&dt.to_rfc3339()).unwrap();

        // Formatting, and chrono reading kaal's output and the other way round.
        let formatted = dt.to_rfc2822();
        assert_eq!(formatted, kz.to_rfc2822(), "format {dt:?}");
        assert_eq!(
            chrono::DateTime::parse_from_rfc2822(&kz.to_rfc2822())
                .map(|d| d.to_rfc3339())
                .map_err(|e| e.to_string()),
            kaal::Zoned::parse_rfc2822(&formatted)
                .map(|z| z.to_rfc3339())
                .map_err(|e| e.to_string()),
            "parse {formatted:?}"
        );

        // Variants chrono also accepts: no weekday, 2-digit year, obsolete zone
        // name, extra whitespace, seconds omitted.
        let mut variants = vec![formatted.clone()];
        variants.push(
            formatted
                .split_once(", ")
                .map_or(formatted.clone(), |(_, rest)| rest.to_string()),
        );
        if (1950..=2049).contains(&y) {
            let short = format!("{:02}", y % 100);
            let long = format!("{y:04}");
            variants.push(formatted.replacen(&long, &short, 1));
        }
        let name = if off_secs == 0 {
            Some("GMT")
        } else if off_secs == -5 * 3600 {
            Some("EST")
        } else if off_secs == -4 * 3600 {
            Some("EDT")
        } else if off_secs == -6 * 3600 {
            Some("CST")
        } else if off_secs == -7 * 3600 {
            Some("MST")
        } else if off_secs == -8 * 3600 {
            Some("PST")
        } else {
            None
        };
        if let Some(name) = name {
            let numeric = format!(
                "{}{:02}{:02}",
                if off_secs < 0 { '-' } else { '+' },
                off_secs.abs() / 3600,
                off_secs.abs() / 60 % 60
            );
            variants.push(formatted.replacen(&numeric, name, 1));
        }
        variants.push(formatted.replacen(":00 ", " ", 1));
        variants.push(formatted.replacen(", ", ",  ", 1));

        for v in variants {
            let c = chrono::DateTime::parse_from_rfc2822(&v)
                .map(|d| d.to_rfc3339())
                .map_err(|e| e.to_string());
            let k = kaal::Zoned::parse_rfc2822(&v)
                .map(|z| z.to_rfc3339())
                .map_err(|e| e.to_string());
            assert_eq!(c, k, "variant {v:?}");
            compared += 1;
        }
    }

    // The grammar corners and rejections observed in chrono.
    for v in [
        "Tue, 14 Nov 2023 22:13:20 +0000",
        "14 Nov 2023 22:13:20 +0000",
        "Tue, 14 Nov 23 22:13:20 +0000",
        "Tue, 14 Nov 49 22:13:20 +0000",
        "Tue, 14 Nov 50 22:13:20 +0000",
        "14 Nov 099 22:13:20 +0000",
        "14 Nov 999 22:13:20 +0000",
        "14 Nov 0000 22:13:20 +0000",
        "14 Nov 9999 22:13:20 +0000",
        "14 Nov 10000 22:13:20 +0000",
        "14 Nov 123456 22:13:20 +0000",
        "TUE, 14 NOV 2023 22:13:20 GMT",
        "tue,14 nov 2023 22:13:20 ut",
        "Tue, 14 Nov 2023 22:13:20 Z",
        "Tue, 14 Nov 2023 22:13:20 A",
        "Tue, 14 Nov 2023 22:13:20 N",
        "Tue, 14 Nov 2023 22:13:20 EST",
        "Tue, 14 Nov 2023 22:13:20 PDT",
        "Tue, 14 Nov 2023 22:13:20 -0000",
        "Tue, 14 Nov 2023 22:13:20 -1230",
        "Tue, 14 Nov 2023 22:13 +0000",
        "Tue, 14 Nov 2023 22:13:20 +0000 (UTC)",
        "Tue, 14 Nov 2023 22:13:20 +0000(x) (y)",
        "Tue, 14 Nov 2023 22:13:20 +0000 (unclosed",
        "Tue, 14 Nov 2023 22:13:20 +0000 ",
        "Tue, 14 Nov 2023 22:13:20 +0000\t",
        " Tue, 14 Nov 2023 22:13:20 +0000",
        "Tue, 14 Nov 2023 22:13:20",
        "Tue, 14 Nov 2023 22:13:20 +00:00",
        "Tue, 14 Nov 2023 22:13:20 +00",
        "Tue, 14 Nov 2023 22:13:20 +2400",
        "Tue, 14 Nov 2023 22:13:20 +0599",
        "Tue, 14 Nov 2023 22:13:20 +9999",
        "Tue, 14 Nov 2023 24:13:20 +0000",
        "Tue, 14 Nov 2023 22:60:20 +0000",
        "Tue, 14 Nov 2023 22:3:20 +0000",
        "Tue, 14 Nov 2023 2:13:20 +0000",
        "Tue, 14 Nov 2023 22:13:2 +0000",
        "Tue, 14 Nov 2023 22:13:20.5 +0000",
        "Tue, 31 Feb 2023 22:13:20 +0000",
        "Tue, 0 Nov 2023 22:13:20 +0000",
        "Tue, 32 Nov 2023 22:13:20 +0000",
        "Tue, 14 Foo 2023 22:13:20 +0000",
        "Wed, 14 Nov 2023 22:13:20 +0000",
        "Tue , 14 Nov 2023 22:13:20 +0000",
        ", 14 Nov 2023 22:13:20 +0000",
        "Tue, 14 Nov 2023 22:13:20 J",
        "Tue, 14 Nov 2023 22:13:20 GMT+1",
        "Tue, 14 Nov 2023 22:13:20 +0000,",
        "",
        "Tue, 14 Nov 2023 22:13:20 +0000 extra",
    ] {
        let c = chrono::DateTime::parse_from_rfc2822(v)
            .map(|d| d.to_rfc3339())
            .map_err(|e| e.to_string());
        let k = kaal::Zoned::parse_rfc2822(v)
            .map(|z| z.to_rfc3339())
            .map_err(|e| e.to_string());
        assert_eq!(c, k, "corpus {v:?}");
        compared += 1;
    }
    report("rfc2822", compared);
}

/// What a parse produced, with the error kind (its message is one per kind).
fn rfc2822_outcome_chrono(s: &str) -> Result<String, String> {
    chrono::DateTime::parse_from_rfc2822(s)
        .map(|d| format!("{} {}", d.to_rfc3339(), d.timestamp()))
        .map_err(|e| e.to_string())
}

fn rfc2822_outcome_kaal(s: &str) -> Result<String, String> {
    kaal::Zoned::parse_rfc2822(s)
        .map(|z| format!("{} {}", z.to_rfc3339(), z.timestamp().as_secs()))
        .map_err(|e| e.to_string())
}

fn assert_rfc2822_same(s: &str) {
    assert_eq!(
        rfc2822_outcome_chrono(s),
        rfc2822_outcome_kaal(s),
        "parse {s:?}"
    );
}

/// Every grammar corner that was once different from chrono: whitespace around
/// colons, the weekday comma, zone-name runs, comment nesting and escapes, and
/// the error kind of each rejection.
#[test]
fn rfc2822_grammar_corners_match_chrono() {
    let mut n = 0u64;
    let head = "Tue, 14 Nov 2023 22:13:20 ";

    // Whitespace around the colons.
    for t in [
        "22 :13:20",
        "22: 13:20",
        "22 : 13:20",
        "22:13 :20",
        "22:13: 20",
        "22:13 : 20",
        "22 :13 :20",
        "22\t:\u{a0}13\u{2003}:20",
        "22:13 ",
        "22:13  :20",
        "22 13:20",
        "22;13:20",
        "22:13;20",
        "22:",
        "22 ",
        "22",
        "22:13:",
        "22:13: ",
        "22:13:2",
    ] {
        for zone in ["+0000", "EST", ""] {
            assert_rfc2822_same(&format!("Tue, 14 Nov 2023 {t} {zone}"));
            assert_rfc2822_same(&format!("Tue, 14 Nov 2023 {t}{zone}"));
            n += 2;
        }
    }

    // A weekday name needs its comma straight after it.
    for w in [
        "Tue,", "Tue", "Tue ,", "Tue;", "Tue, ", "tue,", "TUE,", "Tuesday,", "Tue.", "Tu,", "Foo,",
        "Wed,", ",", "", " ", "Tüe,", "é,",
    ] {
        for rest in ["14 Nov 2023 22:13:20 +0000", " 14 Nov 2023 22:13:20 +0000"] {
            assert_rfc2822_same(&format!("{w} {rest}"));
            assert_rfc2822_same(&format!("{w}{rest}"));
            n += 2;
        }
    }
    for s in [
        "Tue",
        "Tue,",
        "Tu",
        "T",
        "Tue ",
        "Tue,14",
        "Mon, 14 Nov 2023 22:13:20 +0000",
    ] {
        assert_rfc2822_same(s);
        n += 1;
    }

    // A zone is one whole alphabetic run: the eleven names, one letter but J,
    // and nothing else (`UTC` included).
    let mut names: Vec<String> = [
        "gmt", "ut", "z", "edt", "est", "cdt", "cst", "mdt", "mst", "pdt", "pst", "utc", "ESTX",
        "GMTx", "Zx", "Ab", "ZZ", "ES", "EDTT", "UTx", "Uts", "GMTT", "PSTA", "Zé", "ESTé", "é",
        "A1", "EST5", "GMT+1", "J", "j", "ABCDEFGH", "UTC+1",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    for c in ('a'..='z').chain('A'..='Z') {
        names.push(c.to_string());
    }
    let base = names.clone();
    for name in base {
        names.push(name.to_uppercase());
        names.push(name.to_lowercase());
    }
    for name in &names {
        for tail in ["", " (c)", "(c)", ",", " x", "+0000", "1", "\u{a0}"] {
            assert_rfc2822_same(&format!("{head}{name}{tail}"));
            n += 1;
        }
    }
    // Names are read for their offset: EDT/CDT/MDT/PDT are -4/-5/-6/-7 hours.
    for (name, off) in [
        ("GMT", "+00:00"),
        ("UT", "+00:00"),
        ("Z", "+00:00"),
        ("EDT", "-04:00"),
        ("EST", "-05:00"),
        ("CDT", "-05:00"),
        ("CST", "-06:00"),
        ("MDT", "-06:00"),
        ("MST", "-07:00"),
        ("PDT", "-07:00"),
        ("PST", "-08:00"),
        ("A", "+00:00"),
    ] {
        let s = format!("{head}{name}");
        let got = kaal::Zoned::parse_rfc2822(&s).unwrap();
        assert!(got.to_rfc3339().ends_with(off), "{s:?} -> {got:?}");
        assert_rfc2822_same(&s);
        n += 1;
    }
    for off in [
        "-0400",
        "-0500",
        "-0600",
        "-0700",
        "-0800",
        "+0000",
        "-0000",
        "+2359",
        "-2359",
        "+2400",
        "-2400",
        "+9959",
        "+0060",
        "+0099",
        "+0100",
        "+00",
        "+000",
        "+0",
        "+",
        "-",
        "+é",
        "+1é",
        "+12é",
        "+123é",
        "+００００",
        "−0500",
        "+ 0000",
        "+00:00",
        "0000",
        "+0a00",
        "+a000",
        "+00a0",
        "+000a",
    ] {
        assert_rfc2822_same(&format!("{head}{off}"));
        assert_rfc2822_same(&format!("{head}{off} (x)"));
        n += 2;
    }

    // Comments nest, and a backslash escapes the next byte.
    for c in [
        "(a)",
        "(a(b)c)",
        "(a(b(c)d)e)",
        "(a\\)b)",
        "(a\\(b)",
        "(a\\\\)",
        "(a\\\\\\)",
        "(a\\",
        "(a",
        "(a(b)",
        "(a)b)",
        "((a)",
        "()",
        "(",
        ")",
        "(é)",
        "(日本語)",
        "(a\\é)",
        "(\\(",
        "((((",
        "(a)(b)",
        "(a) (b)",
        " (a) x",
        "(a) x",
        "(a)\u{a0}",
        "(a)\t(b(c))",
        "(a\\)",
        "(a(b\\)c)",
        "(a(b\\)c))",
        "x(a)",
        "\\(a)",
        "(\\)",
    ] {
        for sep in ["", " ", "  ", "\t"] {
            assert_rfc2822_same(&format!("{head}+0000{sep}{c}"));
            assert_rfc2822_same(&format!("{head}EST{sep}{c}{sep}{c}"));
            n += 2;
        }
    }

    // Rejections come in chrono's order: the first failing step names the kind.
    for s in [
        "Tue, 32 Nov 2023 22:13:20",
        "Tue, 0 Nov 2023 22:13:20",
        "Tue, 14 Foo 2023 22:13:20",
        "Tue, 32 Foo 2023 22:13:20",
        "Tue, 14 Nov 2023 24:13:20",
        "Tue, 14 Nov 2023 24:13",
        "Tue, 14 Nov 2023 22:60:20",
        "Tue, 14 Nov 2023 22:13:61 +0000",
        "Tue, 14 Nov 2023 22:13:61 ESTX",
        "Tue, 14 Nov 2023 25:13:20 ESTX",
        "Wed, 14 Nov 2023 22:13:20 ESTX",
        "Wed, 14 Nov 2023 22:13:20 +0000 x",
        "Wed, 14 Nov 2023 22:13:20 +2400",
        "Tue, 14 Nov 2023 22:13:20 +2400 x",
        "Tue, 31 Feb 2023 22:13:20 +0000",
        "Tue, 14 Nov 99999999999999999999 22:13:20 +0000",
        "Tue, 14 Nov 2147483648 22:13:20 +0000",
        "Tue, 14 Nov 262143 22:13:20 +0000",
        "Tue, 14 Nov 2023 22:13:20 +0000 \u{a0}",
        "Tue, 14 Nov 2023 22:13:20 +é",
        "Tue, 14 Nov 2023 22:13:20 \u{a0}",
        "Tue, 14 Nov 2023 22:13:20  +0000",
        "Tue,14 Nov 2023 22:13:20 +0000",
        "Tue, 14Nov 2023 22:13:20 +0000",
        "Tue, 14 Nov2023 22:13:20 +0000",
        "Tue, 14 Nov 2023 22:13:20+0000",
        "Tue, 14 Nov 2023  22:13:20 +0000",
        "\u{a0}Tue, 14 Nov 2023 22:13:20 +0000",
        "Tue, 14 Nov 2023 22:13:20 +0000\u{a0}",
        "Tue, 14 Nov 2023 22:13:20 \u{a0}+0000",
        "Tue, 14 Nov 2023 22:13:20 +0000 (",
        "T",
        "Tue, 1",
        "Tue, 14 Nov",
        "Tue, 14 Nov ",
        "Tue, 14 Nov 2",
        "Tue, 14 Nov 2023",
        "Tue, 14 Nov 2023 ",
        "Tue, 14 Nov 2023 2",
        "Tue, 14 Nov 2023 22",
    ] {
        assert_rfc2822_same(s);
        n += 1;
    }
    report("rfc2822-corners", n);
}

/// Sub-minute offsets are rounded to the nearest minute when formatting,
/// halves away from zero, and offsets down to -5 h and -4 h round-trip.
#[test]
fn rfc2822_offset_rounding_matches_chrono() {
    use chrono::TimeZone as _;

    let mut r = Rng::new(0x2822_0FF5);
    let mut offsets: Vec<i32> = vec![
        0,
        1,
        29,
        30,
        31,
        59,
        60,
        61,
        89,
        90,
        91,
        29669,
        29670,
        29671,
        29687,
        -1,
        -29,
        -30,
        -31,
        -59,
        -60,
        -89,
        -90,
        -91,
        -29669,
        -29670,
        -29671,
        -29687,
        86399,
        -86399,
        86370,
        86369,
        -86370,
        -86369,
        3600 * 4,
        -3600 * 4,
        -3600 * 5,
        -3600 * 6,
        -3600 * 7,
        -3600 * 8,
        3600 * 23 + 59 * 60 + 29,
        3600 * 23 + 59 * 60 + 30,
    ];
    for _ in 0..2_000 {
        offsets.push(r.range(-86_399, 86_399) as i32);
    }
    let mut n = 0u64;
    for off in offsets {
        let fixed = chrono::FixedOffset::east_opt(off).unwrap();
        let naive = chrono::NaiveDate::from_ymd_opt(2023, 11, 14)
            .unwrap()
            .and_hms_opt(22, 13, 20)
            .unwrap();
        let dt = fixed.from_local_datetime(&naive).unwrap();
        let kz = kaal::Zoned::new(
            kaal::Timestamp::from_secs(dt.timestamp()).unwrap(),
            kaal::Offset::east(off).unwrap(),
        );
        assert_eq!(dt.to_rfc2822(), kz.to_rfc2822(), "offset {off}");
        n += 1;
    }
    assert_eq!(
        kaal::Zoned::new(
            kaal::Timestamp::from_secs(0).unwrap(),
            kaal::Offset::east(29_687).unwrap()
        )
        .to_rfc2822(),
        "Thu, 1 Jan 1970 08:14:47 +0815"
    );
    // The named zones that need -4 h to -7 h survive a format and parse.
    for hours in [4, 5, 6, 7, 8] {
        let s = format!("Tue, 14 Nov 2023 22:13:20 -{hours:02}00");
        let z = kaal::Zoned::parse_rfc2822(&s).unwrap();
        assert_eq!(z.to_rfc2822(), s);
        assert_eq!(rfc2822_outcome_chrono(&s), rfc2822_outcome_kaal(&s));
    }
    report("rfc2822-offsets", n);
}

/// Random strings built from valid and broken pieces, parsed by both.
#[test]
fn rfc2822_random_strings_match_chrono() {
    const WS: &[&str] = &["", " ", " ", " ", "  ", "\t", "\u{a0}", "\u{2003}", "\n"];
    const WS1: &[&str] = &[" ", " ", " ", "  ", "\t", "\u{a0}", "", "x"];
    const WD: &[&str] = &[
        "Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun", "tue", "SUN", "Tu", "Tuesday", "Foo", "é",
        "",
    ];
    const COMMA: &[&str] = &[",", ",", ",", "", " ,", ";"];
    const DAY: &[&str] = &[
        "1", "9", "14", "28", "29", "30", "31", "0", "32", "x", "", "é",
    ];
    const MON: &[&str] = &[
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec", "nov",
        "Foo", "No", "", "Nøv",
    ];
    const YEAR: &[&str] = &[
        "2023",
        "1999",
        "2000",
        "23",
        "49",
        "50",
        "99",
        "099",
        "999",
        "12345",
        "262142",
        "262143",
        "0000",
        "9999",
        "10000",
        "x",
        "",
        "99999999999",
        "99999999999999999999",
        "2147483648",
    ];
    const NUM: &[&str] = &[
        "00", "01", "10", "12", "20", "23", "24", "30", "59", "60", "61", "5", "", "x", "é", "123",
    ];
    const ZONE: &[&str] = &[
        "+0000", "-0000", "+0530", "-0800", "+1400", "-0400", "-0500", "-0600", "-0700", "+2359",
        "+2400", "+9959", "+0060", "+00", "+", "-", "+é", "GMT", "UT", "UTC", "Z", "EST", "EDT",
        "CST", "CDT", "MST", "MDT", "PST", "PDT", "A", "J", "y", "ESTX", "GMTx", "Zx", "Ab", "é",
        "",
    ];
    const COM: &[&str] = &[
        "",
        "",
        "",
        "(UTC)",
        " (UTC)",
        "(a(b)c)",
        "(a\\)b)",
        "(a\\",
        "(unclosed",
        "(a(b)",
        "(a)b)",
        "()",
        "(",
        ")",
        "(é)",
        " (a) (b)",
        "(a)(b)",
        " x",
        " ",
        "\u{a0}",
        "(a)\u{a0}",
    ];

    let mut r = Rng::new(0x2822_5EED);
    let mut accepted = 0u64;
    let total = cases() * 2;
    for _ in 0..total {
        let clean = r.below(10) < 7;
        let pick = |r: &mut Rng, v: &[&'static str], good: usize| -> &'static str {
            if clean && r.below(10) != 0 {
                v[r.below(good.min(v.len()) as u64) as usize]
            } else {
                v[r.below(v.len() as u64) as usize]
            }
        };
        let mut s = String::new();
        s += pick(&mut r, WS, 2);
        if r.below(5) != 0 {
            s += pick(&mut r, WD, 7);
            s += pick(&mut r, COMMA, 3);
            s += pick(&mut r, WS, 2);
        }
        s += pick(&mut r, DAY, 7);
        s += pick(&mut r, WS1, 4);
        s += pick(&mut r, MON, 13);
        s += pick(&mut r, WS1, 4);
        s += pick(&mut r, YEAR, 9);
        s += pick(&mut r, WS1, 4);
        s += pick(&mut r, NUM, 6);
        s += pick(&mut r, WS, 5);
        s += ":";
        s += pick(&mut r, WS, 5);
        s += pick(&mut r, NUM, 9);
        if r.below(2) == 0 {
            s += pick(&mut r, WS, 5);
            s += ":";
            s += pick(&mut r, NUM, 9);
        }
        s += pick(&mut r, WS1, 4);
        s += pick(&mut r, ZONE, 30);
        s += pick(&mut r, COM, 12);
        let c = rfc2822_outcome_chrono(&s);
        let k = rfc2822_outcome_kaal(&s);
        // A leap second is the one documented difference: chrono keeps `:60`
        // as a fraction of the 59th second, kaal as the next second's start.
        if s.contains(":60") && c.is_ok() && k.is_ok() {
            continue;
        }
        assert_eq!(c, k, "parse {s:?}");
        accepted += u64::from(c.is_ok());
    }
    assert!(accepted > total / 50, "only {accepted} of {total} accepted");
    report("rfc2822-random", total);
}
