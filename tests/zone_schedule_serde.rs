//! `ZoneSchedule` through serde: the schedule plus the zone's IANA name. The
//! name is the only way to pick a zone, so data cannot point at a file or hand
//! over rules.
#![cfg(all(feature = "serde", feature = "std"))]

use kaal::tz::TimeZoneData;
use kaal::{Date, NaiveDateTime, Offset, Schedule, Span, Time, ZoneSchedule};
use serde_json::json;

fn local(hour: u32, minute: u32) -> NaiveDateTime {
    NaiveDateTime::new(
        Date::from_ymd(2024, 3, 29).unwrap(),
        Time::from_hms(hour, minute, 0).unwrap(),
    )
}

fn occurrences(schedule: &ZoneSchedule, start: NaiveDateTime, count: usize) -> Vec<String> {
    schedule
        .clone()
        .starting_at(start)
        .take(count)
        .map(|at| at.to_rfc3339())
        .collect()
}

/// A zone loaded by name, or `None` when this machine has no tz database.
fn named(name: &str) -> Option<ZoneSchedule> {
    let zone = TimeZoneData::from_name(name).ok()?;
    Some(Schedule::every_weekday().in_zone(zone))
}

#[test]
fn named_zone_schedule_round_trips() {
    let Some(schedule) = named("America/New_York") else {
        return;
    };
    let value = serde_json::to_value(&schedule).unwrap();
    assert_eq!(
        value,
        json!({
            "schedule": {"weekdays": ["Mon", "Tue", "Wed", "Thu", "Fri"]},
            "zone": "America/New_York"
        })
    );

    let back: ZoneSchedule = serde_json::from_value(value).unwrap();
    assert_eq!(
        occurrences(&back, local(9, 0), 4),
        occurrences(&schedule, local(9, 0), 4)
    );
    assert_eq!(back.zone(), schedule.zone());

    // Field order does not matter.
    let reversed: ZoneSchedule = serde_json::from_value(json!({
        "zone": "America/New_York",
        "schedule": {"every": [3600, 0]}
    }))
    .unwrap();
    assert_eq!(reversed.zone(), schedule.zone());
}

#[test]
fn named_zone_schedules_round_trip_in_a_binary_format() {
    let Some(schedule) = named("Europe/Berlin") else {
        return;
    };
    let bytes = bincode::serialize(&schedule).unwrap();
    let back: ZoneSchedule = bincode::deserialize(&bytes).unwrap();
    assert_eq!(
        occurrences(&back, local(9, 0), 3),
        occurrences(&schedule, local(9, 0), 3)
    );
}

fn error_for(zone: serde_json::Value) -> String {
    serde_json::from_value::<ZoneSchedule>(json!({
        "schedule": {"every": [3600, 0]},
        "zone": zone
    }))
    .unwrap_err()
    .to_string()
}

#[test]
fn path_and_posix_zones_are_not_accepted() {
    // The old tagged forms must not load a file or parse attacker rules.
    assert!(!error_for(json!({"path": "/etc/passwd"})).is_empty());
    assert!(!error_for(json!({"path": "zones/UTC"})).is_empty());
    assert!(!error_for(json!({"posix": "CET-1CEST,M3.5.0,M10.5.0/3"})).is_empty());
    assert!(!error_for(json!({"name": "UTC"})).is_empty());
    assert!(!error_for(json!({"fixed": 3600})).is_empty());
    assert!(!error_for(json!(3600)).is_empty());
}

#[test]
fn unsafe_zone_names_are_rejected() {
    for name in [
        "../../etc/passwd",
        "../etc/passwd",
        "America/../../etc/passwd",
        "..",
        "/etc/passwd",
        "/usr/share/zoneinfo/UTC",
        "",
    ] {
        let message = error_for(json!(name));
        assert!(
            message.contains("not a zone name"),
            "{name:?} gave {message:?}"
        );
    }
    assert!(error_for(json!("No/Such_Zone")).contains("zone not found"));
}

#[test]
fn missing_and_unknown_fields_are_rejected() {
    for value in [
        json!({"schedule": {"every": [3600, 0]}}),
        json!({"zone": "UTC"}),
        json!({"schedule": {"every": [3600, 0]}, "zone": "UTC", "extra": 1}),
    ] {
        assert!(serde_json::from_value::<ZoneSchedule>(value).is_err());
    }
}

#[test]
fn invalid_schedules_are_rejected_inside_a_zone_schedule() {
    let message = serde_json::from_value::<ZoneSchedule>(json!({
        "schedule": {"every": [0, 1]},
        "zone": "UTC"
    }))
    .unwrap_err()
    .to_string();
    assert!(message.contains("at least one second"), "{message}");
}

fn assert_has_no_name(zone: TimeZoneData) {
    let schedule = Schedule::every(Span::hours(1)).unwrap().in_zone(zone);
    let error = serde_json::to_string(&schedule).unwrap_err().to_string();
    assert!(error.contains("no IANA name"), "{error}");
    assert!(bincode::serialize(&schedule).is_err());
}

#[test]
fn zones_without_a_name_refuse_serialization() {
    assert_has_no_name(TimeZoneData::utc());
    assert_has_no_name(TimeZoneData::fixed(Offset::east(3600).unwrap()));
    assert_has_no_name(TimeZoneData::from_posix("CET-1CEST,M3.5.0,M10.5.0/3").unwrap());

    let mut data = Vec::new();
    data.extend_from_slice(b"TZif\0");
    data.extend_from_slice(&[0u8; 15]);
    for count in [0u32, 0, 0, 0, 1, 0] {
        data.extend_from_slice(&count.to_be_bytes());
    }
    data.extend_from_slice(&[0u8; 6]);
    assert_has_no_name(TimeZoneData::from_tzif(&data).unwrap());
}
