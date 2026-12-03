//! `Interval` and `Timeline` through serde: canonical arrays round-trip and
//! non-canonical timeline input is rejected instead of silently repaired.
#![cfg(feature = "serde")]

use kaal::{Interval, Span, Timeline, Timestamp};
use serde_json::json;

fn at(secs: i64) -> Timestamp {
    Timestamp::from_secs(secs).unwrap()
}

fn interval(start: i64, end: i64) -> Interval {
    Interval::new(at(start), at(end)).unwrap()
}

#[test]
fn empty_timeline_is_an_empty_array() {
    let timeline = Timeline::new();
    assert_eq!(serde_json::to_value(&timeline).unwrap(), json!([]));
    let back: Timeline = serde_json::from_str("[]").unwrap();
    assert_eq!(back, timeline);
}

#[test]
fn timeline_round_trips_in_canonical_shape() {
    let timeline: Timeline = [interval(0, 3_600), interval(7_200, 10_800)]
        .into_iter()
        .collect();
    let expected = json!([
        {
            "start": "1970-01-01T00:00:00Z",
            "end": "1970-01-01T01:00:00Z"
        },
        {
            "start": "1970-01-01T02:00:00Z",
            "end": "1970-01-01T03:00:00Z"
        }
    ]);
    let value = serde_json::to_value(&timeline).unwrap();
    assert_eq!(value, expected);

    let back: Timeline = serde_json::from_value(value).unwrap();
    assert_eq!(back, timeline);
    assert_eq!(back.segment_count(), 2);
}

#[test]
fn interval_round_trips_with_both_representations() {
    let value = interval(1, 4);
    let json = serde_json::to_value(value).unwrap();
    assert_eq!(
        json,
        json!({
            "start": "1970-01-01T00:00:01Z",
            "end": "1970-01-01T00:00:04Z"
        })
    );
    assert_eq!(serde_json::from_value::<Interval>(json).unwrap(), value);
    assert_eq!(
        serde_json::from_str::<Interval>(r#"["1970-01-01T00:00:01Z", "1970-01-01T00:00:04Z"]"#)
            .unwrap(),
        value
    );

    let with_nanos = Interval::new(
        Timestamp::new(1, 500_000_000).unwrap(),
        Timestamp::new(2, 250_000_000).unwrap(),
    )
    .unwrap();
    let json = serde_json::to_value(with_nanos).unwrap();
    assert_eq!(
        serde_json::from_value::<Interval>(json).unwrap(),
        with_nanos
    );
}

#[test]
fn interval_allows_empty_but_rejects_reversed_bounds() {
    let empty = json!({
        "start": "1970-01-01T00:00:01Z",
        "end": "1970-01-01T00:00:01Z"
    });
    assert!(
        serde_json::from_value::<Interval>(empty)
            .unwrap()
            .is_empty()
    );

    let error = serde_json::from_str::<Interval>(
        r#"{"start": "1970-01-01T00:00:02Z", "end": "1970-01-01T00:00:01Z"}"#,
    )
    .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("interval start must not be after end"),
        "{error}"
    );

    let error =
        serde_json::from_str::<Interval>(r#"{"start": "1970-01-01T00:00:01Z"}"#).unwrap_err();
    assert!(error.to_string().contains("missing field `end`"), "{error}");
}

#[test]
fn timeline_rejects_non_canonical_input() {
    let cases = [
        // Overlapping.
        json!([
            {"start": "1970-01-01T00:00:00Z", "end": "1970-01-01T00:00:03Z"},
            {"start": "1970-01-01T00:00:02Z", "end": "1970-01-01T00:00:04Z"}
        ]),
        // Touching: canonical timelines merge these.
        json!([
            {"start": "1970-01-01T00:00:00Z", "end": "1970-01-01T00:00:01Z"},
            {"start": "1970-01-01T00:00:01Z", "end": "1970-01-01T00:00:02Z"}
        ]),
        // Out of order.
        json!([
            {"start": "1970-01-01T00:00:05Z", "end": "1970-01-01T00:00:06Z"},
            {"start": "1970-01-01T00:00:00Z", "end": "1970-01-01T00:00:01Z"}
        ]),
        // Empty segment.
        json!([
            {"start": "1970-01-01T00:00:01Z", "end": "1970-01-01T00:00:01Z"}
        ]),
    ];

    for case in cases {
        let error = serde_json::from_value::<Timeline>(case.clone()).unwrap_err();
        assert!(
            error.to_string().contains("must be sorted")
                || error.to_string().contains("must not be empty"),
            "{case}: {error}"
        );
    }
}

#[test]
fn timeline_serde_does_not_change_coverage() {
    let timeline: Timeline = [interval(0, 10), interval(20, 30)].into_iter().collect();
    let json = serde_json::to_string(&timeline).unwrap();
    let back: Timeline = serde_json::from_str(&json).unwrap();
    assert_eq!(back.duration(), Span::seconds(20));
    assert_eq!(back.gaps().collect::<Vec<_>>(), [interval(10, 20)]);
    for secs in 0..35 {
        assert_eq!(back.contains(at(secs)), timeline.contains(at(secs)));
    }
}

#[test]
fn full_range_round_trips() {
    let timeline = Timeline::from_intervals([
        Interval::new(Timestamp::MIN, at(0)).unwrap(),
        Interval::new(Timestamp::new(0, 1).unwrap(), Timestamp::MAX).unwrap(),
    ]);
    let json = serde_json::to_string(&timeline).unwrap();
    assert_eq!(serde_json::from_str::<Timeline>(&json).unwrap(), timeline);
}

#[test]
fn interval_rejects_unknown_and_duplicate_fields() {
    let error = serde_json::from_str::<Interval>(
        r#"{"start": "1970-01-01T00:00:01Z", "end": "1970-01-01T00:00:02Z", "x": 1}"#,
    )
    .unwrap_err();
    assert!(error.to_string().contains("unknown field"), "{error}");

    let error = serde_json::from_str::<Interval>(
        r#"{"start": "1970-01-01T00:00:01Z", "start": "1970-01-01T00:00:01Z", "end": "1970-01-01T00:00:02Z"}"#,
    )
    .unwrap_err();
    assert!(error.to_string().contains("duplicate field"), "{error}");

    assert!(serde_json::from_str::<Interval>(r#"["1970-01-01T00:00:01Z"]"#).is_err());
}
