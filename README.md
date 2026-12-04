# kaal

काल: a time library for Rust, built as a drop-in for the parts of chrono that
most programs use, with a `no_std` mode for the rest.

- `Timestamp`, `Span`, `Date`, `Offset`, `Zoned`, plus `Interval` and `Timeline`
- other calendar systems through `calendar`: Julian, Thai Buddhist, Minguo,
Japanese eras, Bikram Sambat (BS 1975-2100, month names and Devanagari parsing),
tabular Islamic with separate civil (`Islamic`) and astronomical
(`IslamicAstronomical`) epochs, Persian Solar Hijri under the 33-year arithmetic
rule, and the Chinese lunisolar calendar (1901-2100, with leap months)
- RFC 3339 formatting and parsing with chrono's exact output and rejection rules
- RFC 2822 formatting and parsing (`to_rfc2822`, `parse_rfc2822`), obsolete
zones and comments included
- a strftime subset with the `-`, `0` and `_` flags, and `parse_from_str` for dates and date-times
- ISO 8601 week dates (`IsoWeek`, `Date::iso_week`, `Date::from_iso_week_date`) with `%G %g %V %u %w`
- `Time` as a first-class time of day: `FromStr`/`Display`, `format`, `parse_from_str`, serde as `HH:MM:SS[.fraction]`, and span arithmetic that wraps at midnight
- ISO 8601 duration parsing on `Span` (`P1DT2H`, `PT0.5S`, `-PT3S`) through
`parse_iso8601` and `FromStr`, round-tripping with its `Display` output; a day is
exactly 24 hours, and years and months are rejected
- month arithmetic on `Date`, `NaiveDateTime`, `Timestamp` and `Zoned`, clamping
the day to the end of the target month as chrono does
- rounding of spans, instants and civil values to a unit (`duration_round`,
`duration_trunc`), measured from the Unix epoch, plus calendar-boundary
rounding to a weekday or month start (the time of day is preserved), with
zone-aware `_in_zone` variants that use TZ rules and refuse DST gaps and folds
- half-open `Interval` ranges over instants: containment, intersection, merge,
convex hull, shifting, stepping (`iter_by`) and fixed-size pieces (`chunks`)
- `Timeline`: canonical sets of instants as sorted, disjoint intervals, with
insertion/removal that merges or splits segments, coverage queries, covered
length, interior gaps, union/intersection/difference, symmetric difference,
subset/superset tests, a bounded complement and a bounding interval; set
operations are linear merges of the sorted segments
- `Schedule`: recurrences (every fixed step of at least one second, every N
  months, on a set of weekdays) with strictly increasing occurrences and a
  capped `timeline`; `ZoneSchedule` runs one in a time zone and resolves
  daylight-saving gaps and folds
- `kaal::clock` (`std`): `Clock`, `SystemClock`, `MockClock`, `Stopwatch` and
  `Timer`, so time-dependent code tests without sleeping
- local offsets from `TZ` or `/etc/localtime` (TZif v1 to v4 and POSIX rules); no bundled tz database
- optional `serde` feature, wire-compatible with chrono, including `ts_seconds`
  and `ts_milliseconds`; `Interval` serializes as `{start, end}` and `Timeline`
  as a canonical array of these; `Weekday` and `Schedule` have readable forms,
  and `ZoneSchedule` stores its zone by IANA name only
- optional `rand` feature (rand 0.9): a `StandardUniform` distribution for
  `Timestamp`, `Date` and `NaiveDateTime` (`rng.random()`), plus bounded
  `rng.random_range(low..=high)` for all three
- `kaal::compat`: chrono-shaped names (`Utc`, `DateTime`, `Duration`,
  `SecondsFormat`, `NaiveDate`, `Months`, `Local`) so a migration mostly changes a
  `use` line

Builds as `no_std` with `alloc`: the default `std` feature adds local time from
`TZ`/`/etc/localtime`, `now`, the `SystemTime`/`Duration` conversions,
`compat::Local`, the `clock` module and `ZoneSchedule`, and turning it off removes every clock, environment and file
access. No `unsafe`. MSRV 1.85. Dual-licensed MIT OR Apache-2.0.

Coming from chrono? [MIGRATING.md](MIGRATING.md) maps the types, calls and
feature flags across.

## Tests

The suite compares kaal with chrono (a dev-dependency only) over random and
edge-case inputs and requires byte-identical output and identical errors:

    cargo test --all-features
    KAAL_SLOW_TESTS=1 cargo test --all-features   # TZ database comparison, ~25 s
    KAAL_DIFF_CASES=1000000 cargo test --release --all-features --test differential

See the crate docs for the documented differences.
