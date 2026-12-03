//! Local time against chrono's `Local`, with `TZ` set to named zones, POSIX
//! rules and the system default. One test function: it mutates the process
//! environment, which both libraries read.

#![cfg(feature = "std")]

mod common;

use chrono::TimeZone as _;
use common::{Rng, cases, report};
use kaal::compat as k;
use kaal::compat::TimeZone as _;

/// chrono re-reads `TZ` at most once a second, so give it time to notice a change.
fn set_tz(value: Option<&str>) {
    // SAFETY: edition 2024 makes environment mutation unsafe because another
    // thread could read it concurrently. This test binary holds a single
    // `#[test]`, and kaal reads `TZ` only from the calling thread, so nothing
    // else touches the environment while it is changed here.
    unsafe {
        match value {
            Some(v) => std::env::set_var("TZ", v),
            None => std::env::remove_var("TZ"),
        }
    }
    std::thread::sleep(std::time::Duration::from_millis(1150));
}

fn zoneinfo_has(name: &str) -> bool {
    std::path::Path::new("/usr/share/zoneinfo")
        .join(name)
        .exists()
}

fn compare_offsets(tag: &str, secs: i64, n: &mut u64) {
    let c = chrono::Local.timestamp_opt(secs, 0).unwrap();
    let kd = k::Local.timestamp_opt(secs, 0).unwrap();
    assert_eq!(
        c.offset().local_minus_utc(),
        kd.offset().local_minus_utc(),
        "{tag}: offset at {secs} ({})",
        chrono::Utc.timestamp_opt(secs, 0).unwrap()
    );
    *n += 1;
}

#[test]
fn local_matches_chrono_for_many_zones() {
    // Reads the system TZ database for a dozen zones and re-reads `TZ` with
    // 1.15 s sleeps between changes: about 23 s. Opt in with KAAL_SLOW_TESTS=1,
    // which CI does.
    if std::env::var_os("KAAL_SLOW_TESTS").is_none() {
        eprintln!("skipping: set KAAL_SLOW_TESTS=1 to run the TZ database comparison");
        return;
    }
    let named = [
        "UTC",
        "Europe/Berlin",
        "Europe/Dublin",
        "America/New_York",
        "America/Sao_Paulo",
        "America/St_Johns",
        "Asia/Kolkata",
        "Asia/Kathmandu",
        "Australia/Lord_Howe",
        "Pacific/Chatham",
        "Africa/Casablanca",
        "Antarctica/Troll",
        "America/Santiago",
    ];
    let mut zones: Vec<String> = named
        .iter()
        .filter(|z| zoneinfo_has(z))
        .map(|z| z.to_string())
        .collect();
    zones.extend(
        [
            "EST5EDT,M3.2.0,M11.1.0",
            "<+0530>-5:30",
            "AEST-10AEDT,M10.1.0,M4.1.0/3",
        ]
        .map(String::from),
    );
    assert!(
        zones.len() >= 5,
        "need a system zoneinfo directory for this test"
    );

    let mut r = Rng::new(31);
    let per_zone = (cases() / 4).max(500);
    let mut n = 0u64;
    for zone in &zones {
        set_tz(Some(zone));
        // Dense walk around the 2023 and 2024 changes, then random instants from 1970 to 2100.
        for year in [2023, 2024] {
            let base = chrono::NaiveDate::from_ymd_opt(year, 1, 1)
                .unwrap()
                .and_hms_opt(0, 0, 0)
                .unwrap()
                .and_utc()
                .timestamp();
            let mut t = base;
            while t < base + 366 * 86_400 {
                compare_offsets(zone, t, &mut n);
                t += 3 * 3600 + 17 * 60;
            }
        }
        for _ in 0..per_zone {
            compare_offsets(zone, r.range(0, 4_102_444_800), &mut n);
        }
        // Formatting of a local value, and local clock readings that fall in gaps or folds.
        for _ in 0..per_zone / 10 {
            let secs = r.range(0, 4_102_444_800);
            let (c, kd) = (
                chrono::Local.timestamp_opt(secs, 0).unwrap(),
                k::Local.timestamp_opt(secs, 0).unwrap(),
            );
            assert_eq!(c.to_rfc3339(), kd.to_rfc3339(), "{zone}");
            assert_eq!(c.to_string(), kd.to_string(), "{zone}");
            assert_eq!(
                c.format("%Y-%m-%d %H:%M:%S %z %:z %Z").to_string(),
                kd.format("%Y-%m-%d %H:%M:%S %z %:z %Z").to_string(),
                "{zone}"
            );
            n += 3;
            let (y, mo, d) = (
                r.range(1990, 2060) as i32,
                r.range(1, 12) as u32,
                r.range(1, 28) as u32,
            );
            let (h, mi, s) = (r.below(24) as u32, r.below(60) as u32, r.below(60) as u32);
            let cm = chrono::Local.with_ymd_and_hms(y, mo, d, h, mi, s);
            let km = k::Local.with_ymd_and_hms(y, mo, d, h, mi, s);
            let ts = |m: &chrono::MappedLocalTime<chrono::DateTime<chrono::Local>>| match m {
                chrono::MappedLocalTime::None => vec![],
                chrono::MappedLocalTime::Single(a) => vec![a.timestamp()],
                chrono::MappedLocalTime::Ambiguous(a, b) => vec![a.timestamp(), b.timestamp()],
            };
            let kts = match km {
                k::LocalResult::None => vec![],
                k::LocalResult::Single(a) => vec![a.timestamp()],
                k::LocalResult::Ambiguous(a, b) => vec![a.timestamp(), b.timestamp()],
            };
            assert_eq!(ts(&cm), kts, "{zone}: {y}-{mo}-{d} {h}:{mi}:{s}");
            n += 1;
        }
    }

    // Every gap and fold of one zone, hour by hour through 2024.
    if zoneinfo_has("America/New_York") {
        set_tz(Some("America/New_York"));
        for day in 0..366i64 {
            for hour in 0..24u32 {
                let date = chrono::NaiveDate::from_ymd_opt(2024, 1, 1).unwrap()
                    + chrono::Days::new(day as u64);
                let cm = chrono::Local.from_local_datetime(&date.and_hms_opt(hour, 30, 0).unwrap());
                let km = k::Local.with_ymd_and_hms(
                    chrono::Datelike::year(&date),
                    chrono::Datelike::month(&date),
                    chrono::Datelike::day(&date),
                    hour,
                    30,
                    0,
                );
                let a = match cm {
                    chrono::MappedLocalTime::None => 0,
                    chrono::MappedLocalTime::Single(_) => 1,
                    chrono::MappedLocalTime::Ambiguous(..) => 2,
                };
                let b = match km {
                    k::LocalResult::None => 0,
                    k::LocalResult::Single(_) => 1,
                    k::LocalResult::Ambiguous(..) => 2,
                };
                assert_eq!(a, b, "{date} {hour}:30");
                n += 1;
            }
        }
    }

    // TZ="" is UTC; an unknown name also falls back to UTC (chrono guesses a fixed offset there).
    for z in ["", ":UTC"] {
        set_tz(Some(z));
        for t in [0i64, 1_700_000_000, 4_000_000_000] {
            compare_offsets(&format!("TZ={z:?}"), t, &mut n);
        }
    }

    // TZ unset: both read /etc/localtime.
    set_tz(None);
    for _ in 0..per_zone {
        compare_offsets("TZ unset", r.range(0, 4_102_444_800), &mut n);
    }
    report("local_time", n);
}
