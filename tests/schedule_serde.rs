//! `Schedule` through serde: one explicit cadence key, canonical weekday
//! order and validation instead of silently repaired input.
#![cfg(feature = "serde")]

use kaal::{Schedule, Span, Timestamp, Weekday};
use serde_json::json;

fn round_trip(schedule: Schedule) -> Schedule {
    let value = serde_json::to_value(schedule).unwrap();
    serde_json::from_value(value).unwrap()
}

fn occurrences(schedule: Schedule, start: &str, count: usize) -> Vec<String> {
    let start = Timestamp::parse_rfc3339(start).unwrap();
    schedule
        .starting_at(start)
        .take(count)
        .map(|at| at.to_string())
        .collect()
}

#[test]
fn cadences_have_explicit_shapes() {
    let every = Schedule::every(Span::minutes(30)).unwrap();
    assert_eq!(
        serde_json::to_value(every).unwrap(),
        json!({"every": [1800, 0]})
    );

    let monthly = Schedule::every_months(3).unwrap();
    assert_eq!(serde_json::to_value(monthly).unwrap(), json!({"months": 3}));

    let weekdays = Schedule::on_weekdays([Weekday::Fri, Weekday::Mon]).unwrap();
    assert_eq!(
        serde_json::to_value(weekdays).unwrap(),
        json!({"weekdays": ["Mon", "Fri"]})
    );

    let business_days = Schedule::every_weekday();
    assert_eq!(
        serde_json::to_value(business_days).unwrap(),
        json!({"weekdays": ["Mon", "Tue", "Wed", "Thu", "Fri"]})
    );

    for schedule in [every, monthly, weekdays, business_days] {
        assert_eq!(round_trip(schedule), schedule);
    }
}

#[test]
fn deserialized_schedules_keep_their_occurrences() {
    let every = Schedule::every(Span::hours(6)).unwrap();
    assert_eq!(
        occurrences(round_trip(every), "2024-06-01T12:00:00Z", 3),
        occurrences(every, "2024-06-01T12:00:00Z", 3)
    );

    let monthly = Schedule::every_months(1).unwrap();
    assert_eq!(
        occurrences(round_trip(monthly), "2024-01-31T09:00:00Z", 4),
        occurrences(monthly, "2024-01-31T09:00:00Z", 4)
    );

    let mon_wed = Schedule::on_weekdays([Weekday::Mon, Weekday::Wed]).unwrap();
    assert_eq!(
        occurrences(round_trip(mon_wed), "2024-01-03T08:30:00Z", 4),
        occurrences(mon_wed, "2024-01-03T08:30:00Z", 4)
    );
}

fn error(input: &str) -> String {
    serde_json::from_str::<Schedule>(input)
        .unwrap_err()
        .to_string()
}

#[test]
fn invalid_cadences_are_rejected() {
    assert!(error(r#"{"every": [0, 0]}"#).contains("at least one second"));
    assert!(error(r#"{"every": [-60, 0]}"#).contains("at least one second"));
    assert!(error(r#"{"every": [0, 1]}"#).contains("at least one second"));
    assert!(error(r#"{"every": [0, 999999999]}"#).contains("at least one second"));
    assert!(serde_json::from_str::<Schedule>(r#"{"every": [1, 0]}"#).is_ok());
    assert!(error(r#"{"every": [0, 1500000000]}"#).contains("Span out of bounds"));
    assert!(error(r#"{"months": 0}"#).contains("positive"));
    assert!(error(r#"{"months": -2}"#).contains("positive"));
}

#[test]
fn invalid_weekday_sets_are_rejected() {
    assert!(error(r#"{"weekdays": []}"#).contains("at least one weekday"));
    assert!(error(r#"{"weekdays": ["Funday"]}"#).contains("unknown weekday `Funday`"));
    assert!(error(r#"{"weekdays": ["Mon", "Mon"]}"#).contains("duplicate weekday `Mon`"));
}

#[test]
fn malformed_cadence_objects_are_rejected() {
    assert!(error(r#"{"daily": [3600, 0]}"#).contains("unknown variant"));
    for bad in [
        r#"{}"#,
        r#"[]"#,
        r#"{"months": 1, "every": [3600, 0]}"#,
        r#"{"every": [3600, 0], "every": [7200, 0]}"#,
    ] {
        assert!(
            serde_json::from_str::<Schedule>(bad).is_err(),
            "{bad} should not deserialize"
        );
    }
}

#[test]
fn cadences_round_trip_in_a_binary_format() {
    let schedules = [
        Schedule::every(Span::minutes(30)).unwrap(),
        Schedule::every_months(3).unwrap(),
        Schedule::on_weekdays([Weekday::Fri, Weekday::Mon]).unwrap(),
    ];
    for schedule in schedules {
        let bytes = bincode::serialize(&schedule).unwrap();
        assert_eq!(bincode::deserialize::<Schedule>(&bytes).unwrap(), schedule);
    }

    let unknown_variant = 3u32.to_le_bytes();
    assert!(bincode::deserialize::<Schedule>(&unknown_variant).is_err());
}
