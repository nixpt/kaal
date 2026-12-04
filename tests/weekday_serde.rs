//! `Weekday` through serde: the three-letter names used by `Schedule`, with
//! exact spelling required on read.
#![cfg(feature = "serde")]

use kaal::Weekday;

#[test]
fn weekdays_round_trip_as_three_letter_names() {
    for weekday in [
        Weekday::Mon,
        Weekday::Tue,
        Weekday::Wed,
        Weekday::Thu,
        Weekday::Fri,
        Weekday::Sat,
        Weekday::Sun,
    ] {
        let json = serde_json::to_string(&weekday).unwrap();
        assert_eq!(json, format!("\"{weekday}\""));
        assert_eq!(serde_json::from_str::<Weekday>(&json).unwrap(), weekday);
    }
}

#[test]
fn weekday_names_are_not_case_insensitive() {
    for bad in ["\"mon\"", "\"MON\"", "\"Monday\"", "\"Tues\"", "\"\""] {
        assert!(
            serde_json::from_str::<Weekday>(bad).is_err(),
            "{bad} should not parse"
        );
    }
}
