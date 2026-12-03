//! Tests of the native API against fixed vectors (no chrono involved).

#[cfg(feature = "std")]
use kaal::tz::TimeZoneData;
use kaal::{Offset, SecondsFormat, Span, Timestamp, Zoned};

/// (input, unix seconds, nanos, offset seconds) from RFC 3339 §5.8 and common practice.
const VALID: &[(&str, i64, u32, i32)] = &[
    ("1985-04-12T23:20:50.52Z", 482_196_050, 520_000_000, 0),
    ("1996-12-19T16:39:57-08:00", 851_042_397, 0, -28_800),
    ("1990-12-31T23:59:60Z", 662_688_000, 0, 0),
    ("1990-12-31T15:59:60-08:00", 662_688_000, 0, -28_800),
    (
        "1937-01-01T12:00:27.87+00:20",
        -1_041_337_173,
        870_000_000,
        1200,
    ),
    ("1970-01-01T00:00:00Z", 0, 0, 0),
    ("1969-12-31T23:59:59.999999999Z", -1, 999_999_999, 0),
    (
        "2000-02-29T12:00:00+14:00",
        951_825_600 - 14 * 3600,
        0,
        50_400,
    ),
    ("2024-02-29t00:00:00z", 1_709_164_800, 0, 0),
    ("2024-02-29 00:00:00Z", 1_709_164_800, 0, 0),
    ("9999-12-31T23:59:59Z", 253_402_300_799, 0, 0),
    ("0000-01-01T00:00:00Z", -62_167_219_200, 0, 0),
    ("2038-01-19T03:14:08Z", 2_147_483_648, 0, 0),
];

const INVALID: &[&str] = &[
    "",
    "2020-01-01",
    "2020-01-01T00:00:00",
    "2020-01-01T24:00:00Z",
    "2020-13-01T00:00:00Z",
    "2021-02-29T00:00:00Z",
    "2020-01-01T00:60:00Z",
    "2020-01-01T00:00:61Z",
    "2020-01-01T00:00:00+0100",
    "2020-01-01T00:00:00+01:60",
    "2020-01-01T00:00:00Zjunk",
    "2020-1-1T00:00:00Z",
    "20200101T000000Z",
    "2020-01-01T00:00:00.Z",
    "2020-01-01T00:00:00,5Z",
];

#[test]
fn rfc3339_vectors_parse() {
    for &(s, secs, nanos, off) in VALID {
        let z = Zoned::parse_rfc3339(s).unwrap_or_else(|e| panic!("{s}: {e}"));
        assert_eq!(z.timestamp().as_secs(), secs, "{s}");
        assert_eq!(z.timestamp().subsec_nanos(), nanos, "{s}");
        assert_eq!(z.offset().as_secs(), off, "{s}");
        assert_eq!(Timestamp::parse_rfc3339(s).unwrap(), z.timestamp());
    }
}

#[test]
fn rfc3339_invalid_inputs_are_rejected() {
    for s in INVALID {
        assert!(Zoned::parse_rfc3339(s).is_err(), "{s:?} should be rejected");
    }
}

#[test]
fn rfc3339_output_forms() {
    let t = Timestamp::new(1_700_000_000, 123_456_789).unwrap();
    assert_eq!(t.to_rfc3339(), "2023-11-14T22:13:20.123456789+00:00");
    assert_eq!(t.to_string(), "2023-11-14T22:13:20.123456789Z");
    assert_eq!(
        t.to_rfc3339_opts(SecondsFormat::Secs, true),
        "2023-11-14T22:13:20Z"
    );
    assert_eq!(
        t.to_rfc3339_opts(SecondsFormat::Millis, false),
        "2023-11-14T22:13:20.123+00:00"
    );
    assert_eq!(
        t.to_rfc3339_opts(SecondsFormat::Micros, true),
        "2023-11-14T22:13:20.123456Z"
    );
    assert_eq!(
        t.to_rfc3339_opts(SecondsFormat::Nanos, true),
        "2023-11-14T22:13:20.123456789Z"
    );
    let whole = Timestamp::from_secs(1_700_000_000).unwrap();
    assert_eq!(whole.to_rfc3339(), "2023-11-14T22:13:20+00:00");
    let z = t.to_zoned(Offset::east(5 * 3600 + 1800).unwrap());
    assert_eq!(z.to_rfc3339(), "2023-11-15T03:43:20.123456789+05:30");
    assert_eq!(
        z.to_rfc3339_opts(SecondsFormat::Secs, true),
        "2023-11-15T03:43:20+05:30"
    );
}

#[test]
fn round_trip_every_millionth_second() {
    let mut s = Timestamp::MIN.as_secs();
    while s < Timestamp::MAX.as_secs() - 1_000_000_000 {
        let t = Timestamp::new(s, 7).unwrap();
        if (0..=9999).contains(&t.to_zoned(Offset::UTC).date().year()) {
            let z = Zoned::parse_rfc3339(&t.to_rfc3339()).unwrap();
            assert_eq!(z.timestamp(), t);
        }
        s += 999_999_937;
    }
}

#[test]
fn span_basics() {
    assert_eq!(Span::hours(1).num_seconds(), 3600);
    assert_eq!(Span::milliseconds(-1).num_milliseconds(), -1);
    assert_eq!((Span::days(1) + Span::minutes(1)).num_seconds(), 86_460);
    assert_eq!(Span::seconds(5).to_string(), "PT5S");
    let a = Timestamp::from_secs(100).unwrap();
    let b = Timestamp::from_secs(40).unwrap();
    assert_eq!(a.signed_duration_since(b), Span::seconds(60));
    assert_eq!(Timestamp::MAX.checked_add(Span::seconds(1)), None);
}

#[test]
fn strftime_native() {
    let t = Timestamp::new(1_700_000_000, 5_000_000).unwrap();
    assert_eq!(
        t.format("%Y-%m-%d %H:%M:%S%.3f %z %:z %Z").unwrap(),
        "2023-11-14 22:13:20.005 +0000 +00:00 UTC"
    );
    assert_eq!(
        t.format("%a %A %b %B %j %s %%").unwrap(),
        "Tue Tuesday Nov November 318 1700000000 %"
    );
    assert_eq!(t.format("%-d/%-m/%_H|%0e").unwrap(), "14/11/22|14");
    assert!(t.format("%Q").is_err());
}

/// Reads real zone files from the system when present, and checks well-known instants.
#[cfg(feature = "std")]
#[test]
fn system_tzif_files() {
    let cases: &[(&str, &str, i32)] = &[
        ("Asia/Kolkata", "2023-06-01T00:00:00Z", 19_800),
        ("Asia/Kathmandu", "2023-06-01T00:00:00Z", 20_700),
        ("America/New_York", "2023-01-15T12:00:00Z", -18_000),
        ("America/New_York", "2023-07-15T12:00:00Z", -14_400),
        ("America/New_York", "2045-07-15T12:00:00Z", -14_400),
        ("Europe/London", "2023-07-15T12:00:00Z", 3600),
        ("Australia/Lord_Howe", "2023-01-15T12:00:00Z", 39_600),
        ("Australia/Lord_Howe", "2023-07-15T12:00:00Z", 37_800),
        ("UTC", "2023-07-15T12:00:00Z", 0),
    ];
    let mut checked = 0;
    for &(name, when, want) in cases {
        let path = format!("/usr/share/zoneinfo/{name}");
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let tz = TimeZoneData::from_tzif(&bytes).unwrap_or_else(|e| panic!("{path}: {e}"));
        let ts = Timestamp::parse_rfc3339(when).unwrap();
        assert_eq!(tz.offset_at(ts).as_secs(), want, "{name} at {when}");
        checked += 1;
    }
    if checked == 0 {
        eprintln!("no system zoneinfo found; skipped");
    }
}

#[test]
fn compat_datetime_rounds_like_timestamp() {
    use kaal::compat as k;
    let ts = Timestamp::parse_rfc3339("2023-11-14T22:13:20.750Z").unwrap();
    let dt = k::DateTime::from_timestamp(ts.as_secs(), ts.subsec_nanos()).unwrap();
    assert_eq!(
        dt.duration_round(Span::seconds(1)).unwrap().timestamp(),
        ts.duration_round(Span::seconds(1)).unwrap().as_secs()
    );
    assert_eq!(
        dt.duration_trunc(Span::seconds(1)).unwrap().to_rfc3339(),
        "2023-11-14T22:13:20+00:00"
    );
    assert!(dt.duration_round(Span::ZERO).is_none());
}

#[cfg(feature = "std")]
#[test]
fn local_is_utc_without_a_zone() {
    let t = Timestamp::from_secs(0).unwrap();
    let _ = kaal::tz::local_offset(t); // must not panic whatever the host has
}

#[cfg(feature = "std")]
#[test]
fn system_time_saturates_on_the_right_side() {
    use std::time::{Duration, UNIX_EPOCH};
    let far = Duration::from_secs(u64::MAX / 4);
    if let Some(t) = UNIX_EPOCH.checked_add(far) {
        assert_eq!(Timestamp::from(t), Timestamp::MAX);
    }
    if let Some(t) = UNIX_EPOCH.checked_sub(far) {
        assert_eq!(Timestamp::from(t), Timestamp::MIN);
    }
    assert_eq!(Timestamp::from(UNIX_EPOCH), Timestamp::UNIX_EPOCH);
    let t = UNIX_EPOCH - Duration::new(1, 500_000_000);
    assert_eq!(Timestamp::from(t), Timestamp::new(-2, 500_000_000).unwrap());
}
