# Changelog

All notable changes to `kaal` are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/). Releases before the first entry
below predate this file.

## [Unreleased]

### Added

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
  `wrapping_add`, `signed_duration_since`). A leap second (`:60`) carries into
  the next second, so `12:00:60` is `12:01:00`; `23:59:60` has no date to carry
  into and is an out-of-range error.

### Changed

- A `Zoned` can no longer hold a local date outside the supported years.
  `Zoned::new(Timestamp::MAX, +14:00)` used to build a value whose local date
  was past the last year; it now panics, as do `Zoned::with_offset`,
  `Timestamp::to_zoned` and `compat::DateTime::with_timezone` for the same
  inputs. The `Option`-returning paths return `None`, and the RFC 3339 and
  RFC 2822 parsers return an out-of-range error (for example
  `+262142-12-31T23:59:60+14:00`).
