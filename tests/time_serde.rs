//! `Time` through serde: the display form round-trips and invalid strings fail.
#![cfg(feature = "serde")]

use chrono::Timelike;
use kaal::Time;

#[test]
fn time_round_trips_as_a_string() {
    let t = Time::from_hms_nano(13, 4, 5, 123_456_789).unwrap();
    let json = serde_json::to_string(&t).unwrap();
    assert_eq!(json, "\"13:04:05.123456789\"");
    assert_eq!(serde_json::from_str::<Time>(&json).unwrap(), t);

    let whole = Time::from_hms(0, 0, 0).unwrap();
    assert_eq!(serde_json::to_string(&whole).unwrap(), "\"00:00:00\"");
    assert_eq!(serde_json::from_str::<Time>("\"00:00:00\"").unwrap(), whole);
}

#[test]
fn time_json_matches_chrono() {
    for (h, m, s, n) in [
        (0, 0, 0, 0),
        (13, 4, 5, 123_000_000),
        (23, 59, 59, 999_999_999),
        (12, 0, 0, 1),
    ] {
        let ours = Time::from_hms_nano(h, m, s, n).unwrap();
        let chrono = chrono::NaiveTime::from_hms_nano_opt(h, m, s, n).unwrap();
        let our_json = serde_json::to_string(&ours).unwrap();
        assert_eq!(our_json, serde_json::to_string(&chrono).unwrap());
        assert_eq!(serde_json::from_str::<Time>(&our_json).unwrap(), ours);
        let back: chrono::NaiveTime = serde_json::from_str(&our_json).unwrap();
        assert_eq!(
            (back.hour(), back.minute(), back.second(), back.nanosecond()),
            (h, m, s, n)
        );
    }
}

#[test]
fn time_serde_rejects_invalid_strings() {
    for bad in [
        "\"25:00:00\"",
        "\"24:00:00\"",
        "\"12:60:00\"",
        "\"12:00:61\"",
        "\"12:34\"",
        "\"\"",
        "\"noon\"",
        "\"12:00:00Z\"",
        "\"12:00:00 \"",
        "\"2020-01-01T12:00:00\"",
        "\"23:59:60\"",
        "\"23:59:60.5\"",
        "12",
        "null",
        "[12,0,0]",
    ] {
        assert!(
            serde_json::from_str::<Time>(bad).is_err(),
            "{bad} should not parse"
        );
    }
}

#[test]
fn time_serde_leap_second_follows_from_str() {
    // :60 carries into the next second when that stays in the day.
    assert_eq!(
        serde_json::from_str::<Time>("\"12:00:60\"").unwrap(),
        Time::from_hms(12, 1, 0).unwrap()
    );
}
