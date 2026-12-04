# Changelog

All notable changes to `kaal` are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/). Releases before 0.5.0 predate this
file.

## [Unreleased]

### Changed

- `TimeZoneData::from_name` caches successful loads (at most 32 zones),
  about four times faster on repeated names. A cached zone is reloaded when
  `$TZDIR` changes, when its source file changes or disappears, or when a
  directory searched earlier gains the name. `tz::local()` is unchanged.

## [0.5.0] - 2026-12-03

### Added

- Optional `rand` feature (rand 0.9): `StandardUniform` for `Timestamp`, `Date`
  and `NaiveDateTime`, and `SampleUniform` for all three, so
  `rng.random_range(low..=high)` works with exclusive and inclusive bounds.
  Empty and reversed ranges are rejected.
- CI runs `cargo fmt --check`, a feature-combination matrix over `std`, `serde`
  and `rand` (also on a bare-metal target where `std` is off), and the MSRV
  build.
- `Interval`: half-open ranges over instants, `start..end`, with construction
  (`new`, `empty`, `from_start`, `from_end`), bounds and `duration`, set
  operations (`contains`, `contains_interval`, `intersects`, `intersection`,
  `merge`, `convex_hull`), shifting (`shift_by`), stepping (`iter_by`) and
  consecutive pieces (`chunks`).
- `Timeline`: canonical sets of instants stored as sorted, disjoint,
  non-touching intervals, with insertion and removal (merging overlapping or
  touching segments and splitting covered ones), `contains`,
  `contains_interval`, `start`/`end`, covered `duration`, interior `gaps`,
  `bounding_interval`, `union`/`intersection`/`difference`/
  `symmetric_difference`, `is_subset`/`is_superset`/`is_disjoint`/`intersects`,
  a bounded `complement`, shifting and iteration. Set operations merge the
  sorted segment lists in linear time; building from an iterator sorts and
  merges in `O(n log n)`.
- serde support for `Interval` (as `{start, end}`) and `Timeline` (as an array
  of those in canonical order); timeline deserialization rejects empty,
  unsorted, overlapping or touching segments.
- ISO 8601 week dates: `IsoWeek`, `Date::iso_week` and
  `Date::from_iso_week_date`, with `%G`/`%g`/`%V`/`%u`/`%w` in formatting and
  strptime parsing. Week-date parsing checks consistency with any calendar
  fields in the same format. A week date whose day is outside the supported
  range, or whose week the year does not have, is an error. At the range ends
  the ISO year can be one outside the supported calendar years
  (`+262142-12-31` is in `+262143-W01`).
- ISO 8601 duration parsing on `Span` through `Span::parse_iso8601` and
  `FromStr` (`P1DT2H`, `PT0.5S`, `-PT3S`), with `SpanParseError` and
  `is_out_of_range`. A day is exactly 24 hours and a week exactly 7 days;
  years and months are rejected because a span is a fixed length. Fraction
  digits are read to 18 places and the total is truncated toward zero to a
  whole nanosecond. A leading `+`/`-` sign and lowercase designators are
  accepted as extensions beyond ISO 8601.
- Fixed-span arithmetic on `NaiveDateTime` and `Zoned`: `+`, `-`, `+=`, `-=`,
  `checked_add`, `checked_sub` and `signed_duration_since`. A day is 86,400
  seconds and the offset is kept; daylight-saving rules are not consulted.
- `Zoned::checked_new` and `Zoned::checked_with_offset`, which return `None`
  where `Zoned::new` and `Zoned::with_offset` panic, and
  `Timestamp::to_naive_utc`.
- `Time` as a first-class civil type: `FromStr` (the form `Display` prints),
  `Time::format`, `Time::parse_from_str`, `Time::from_hms`,
  `Time::from_num_seconds_from_midnight`, `num_seconds_from_midnight`, serde
  as `HH:MM:SS[.fraction]` (the same JSON as chrono's `NaiveTime`), and span
  arithmetic that wraps at midnight (`+`, `-`, `overflowing_add`,
  `wrapping_add`, `signed_duration_since`). A leap second (`:60`) is an
  out-of-range error, since a `Time` holds no leap seconds.

- `Schedule`: recurrences that every fixed `Span` (at least one second), every
  N months, or on a set of weekdays, with strictly increasing `Occurrences`
  (`starting_at`, `until`) and `timeline`, which collects slots into a
  `Timeline` and returns `None` past `MAX_TIMELINE_OCCURRENCES` (100,000)
  rather than running without end.
- `ZoneSchedule` (`std`): a `Schedule` run in a `tz::TimeZoneData`, so wall-clock
  times keep their local time across daylight-saving changes. A repeated local
  time takes the earlier instant and a skipped one moves forward by the gap
  (RFC 5545 style, unlike the `None`/ambiguous results of `compat`). A local day
  that a zone skips entirely does not produce a duplicate occurrence.
- `clock` module (`std`): a `Clock` trait with `SystemClock` and a settable
  `MockClock`, `Stopwatch` and `Timer` over any clock, a monotonic `Instant`, and
  `sleep`/`sleep_until`. A clock that moves backwards is clamped, so `elapsed`
  is never negative and `remaining` never exceeds the duration; mock clock
  extremes saturate instead of panicking.
- serde for `Weekday` (`"Mon"`..`"Sun"`), `Schedule` (`{"every": [secs, nanos]}`,
  `{"months": n}`, `{"weekdays": [...]}`, rejecting steps under one second) and
  `ZoneSchedule` (`{schedule, zone}`). A zone is written and read only as an
  IANA name through `TimeZoneData::from_name`; paths and POSIX rules are not
  accepted in data, and a zone with no name fails to serialize.

### Changed

- A `Zoned` can no longer hold a local date outside the supported years.
  `Zoned::new(Timestamp::MAX, +14:00)` used to build a value whose local date
  was past the last year; it now panics, as do `Zoned::with_offset`,
  `Timestamp::to_zoned` and `compat::DateTime::with_timezone` for the same
  inputs. The `Option`-returning paths return `None`, and the RFC 3339 and
  RFC 2822 parsers return an out-of-range error (for example
  `+262142-12-31T23:59:60+14:00`).
