# Migrating from chrono

chrono is unmaintained (RUSTSEC-2026-0543), and kaal covers the parts of it most
programs use: UTC instants, civil dates and times, fixed offsets, spans, RFC 3339
and RFC 2822, a strftime subset, local time from the system TZ database, serde,
and calendar arithmetic. The compat layer keeps chrono's names, so most
migrations are a dependency swap plus a `use` line.

## The swap

```diff
 [dependencies]
- chrono = { version = "0.4", features = ["serde"] }
+ kaal = { version = "0.3", features = ["serde"] }
```

Then rename the import. The `compat` module mirrors chrono's names, so this is
often enough to compile:

```rust
use kaal::compat as chrono;
```

For code that should not depend on a std environment:

```toml
kaal = { version = "0.3", default-features = false }

# with serde on an alloc-only target:
kaal = { version = "0.3", default-features = false, features = ["serde"] }
```

## Features

| Feature | Default | What it adds |
|---|---|---|
| `std` | yes | `kaal::tz` (TZif/POSIX local zones), `compat::Local`, `Timestamp::now`, `From<SystemTime>`/`Span::from_std`/`to_std`, and the `Local` serde impl |
| `serde` | no | `Serialize`/`Deserialize` for `Timestamp`, `Zoned`, `Date`, `Span` and the compat types, wire-compatible with chrono's, plus `ts_seconds`, `ts_milliseconds`, `ts_microseconds`, `ts_nanoseconds` and their `_option` variants, under the same names as chrono |

With `default-features = false` the crate is `#![no_std]` and needs only `alloc`.
Nothing then reads the clock, the environment or the filesystem: build the
instant from a platform counter with `Timestamp::from_millis`,
`Timestamp::from_micros` or `Timestamp::from_nanos`, or from civil fields with
`Zoned::from_civil`, instead of calling `now()`.

## Types

| chrono | kaal | Notes |
|---|---|---|
| `DateTime<Utc>` | `Timestamp` | An instant only; no zone tag |
| `DateTime<FixedOffset>` | `Zoned` | Instant plus the offset it is displayed in |
| `DateTime<Local>` | `Zoned` from `tz::local_offset` | Or `compat::Local` / `compat::DateTime<Local>` with `std` |
| `NaiveDateTime` | `NaiveDateTime` | Date plus time of day, no zone |
| `NaiveDate` | `Date` | |
| `NaiveTime` | `Time` | |
| `TimeDelta` / `Duration` | `Span` | Same ±`i64::MAX` millisecond range |
| `Months` | `Months` | For `checked_add_months` |
| `FixedOffset` | `Offset` | Whole-second precision, as chrono's |
| `SecondsFormat` | `SecondsFormat` | Same variants |
| `chrono::Utc`, `chrono::Local` | `compat::Utc`, `compat::Local` | `std` for `Local` |

`kaal::Timestamp` and `kaal::Date` are the native API. The compat types are thin
wrappers (`compat::NaiveDate::into_date`, `compat::DateTime::into_timestamp`)
for code that already speaks chrono.

## Calls

| chrono | kaal |
|---|---|
| `Utc::now()` | `Timestamp::now()` (`std`), or `compat::Utc::now()` |
| `Local::now()` | `compat::Local::now()` (`std`) |
| `DateTime::parse_from_rfc3339(s)` | `Zoned::parse_rfc3339(s)` (strict), `s.parse::<Zoned>()` (chrono's relaxed grammar) |
| `dt.to_rfc3339()` | `Zoned::to_rfc3339()`, `Timestamp::to_rfc3339()` |
| `dt.to_rfc3339_opts(fmt, z)` | `to_rfc3339_opts(SecondsFormat, use_z)` |
| `DateTime::parse_from_rfc2822(s)` | `Zoned::parse_rfc2822(s)` |
| `dt.to_rfc2822()` | `Zoned::to_rfc2822()`, `Timestamp::to_rfc2822()` |
| `dt.format("%Y-%m-%d")` | `Zoned::format(pattern) -> Result<String, FormatError>` |
| `dt.timestamp()`, `timestamp_millis()` | The same names on `compat::DateTime`; on `Timestamp` use `as_secs`, `as_millis`, `as_micros` or `as_nanos_opt`, and `Zoned::timestamp()` returns a `Timestamp` |
| `dt.with_timezone(&tz)` | `Timestamp::to_zoned(offset)`; `compat::DateTime::with_timezone` |
| `dt.signed_duration_since(other)` | `Timestamp::signed_duration_since` (or `-` between instants) |
| `dt + TimeDelta` | `t + Span`, `t - Span`; the checked forms are `checked_add`/`checked_sub` |
| `dt.checked_add_signed(d)` | `Timestamp::checked_add(span)` / `checked_sub(span)`; also on `Zoned` and `NaiveDateTime` (fixed spans, no DST) |
| `dt.duration_round(unit)`, `dt.duration_trunc(unit)` | The same methods with a `Span` unit on `Timestamp`, `Zoned`, `NaiveDateTime`, `Date` and `compat::DateTime` |
| `date.checked_add_months(Months::new(n))` | `Date::checked_add_months(n as i64)`; compat takes `Months` |
| `NaiveDateTime::parse_from_str(s, fmt)` | The same name; specifiers below |
| `date.format(...)` | `Date::format(pattern)` (date specifiers only) |
| `date.iso_week()`, `NaiveDate::from_iso_week_date(...)` | `Date::iso_week() -> IsoWeek`, `Date::from_iso_week_date(...)`; `IsoWeek` has `year()`, `week()` and `weekday()` |

## What kaal does not cover

* **Round-tripping leap seconds.** `:60` parses as the first instant of the next
  second (RFC 3339, RFC 2822 and strptime); chrono keeps a nanosecond field
  above 10⁹. A leap second therefore prints as `:00` of the next second.
* **A bundled time-zone database.** Local zones come from `TZ` or
  `/etc/localtime`. A `TZ` name that cannot be found means UTC, as in glibc.
* **Zone-aware calendar arithmetic.** `Zoned` holds a fixed offset, so month
  arithmetic never crosses a DST transition and never has to reject an ambiguous
  local time. `compat::DateTime<Tz>` does resolve through the zone and returns
  `None` at a gap or fold, as chrono does.
* **Chrono's `TimeZone` implementations for named zones.** There is no
  `chrono_tz` equivalent; use `tz::TimeZoneData` (TZif or POSIX rules) with
  `Offset` yourself.
* **`%#z`** is rejected by `format`/`validate_format`, because chrono tokenizes
  it but fails when writing it (`to_string` panics). `%C` prints the true century for every year.
* **Round-tripping chrono's formatter quirks** in `strptime`: the supported
  specifiers are listed in the crate docs; the rest fail with
  `ParseError::is_unsupported_specifier()`.

## Behaviour to check when porting

* `format`, `parse_from_str` and the RFC parsers return `Result`. chrono's
  `format` defers the error to `Display`; `compat::DateTime::format` keeps that
  behaviour, the native API does not.
* `to_rfc2822` panics outside years 0 to 9999, as chrono's does. There is no
  non-panicking form.
* Rounding (`duration_round`, `duration_trunc`) is measured from the Unix epoch,
  halves away from zero and truncates toward the epoch. chrono's `DurationRound`
  returns a `Result` and errors on a zero or negative duration; kaal returns an
  `Option`, gives `None` for a zero unit and uses a negative unit as its
  magnitude.
* serde output is byte-identical to chrono's for the supported formats; the
  `ts_*` modules read and write integers, not strings.

## Extras beyond chrono

`Date` rounds to calendar boundaries as well as to fixed spans, which chrono has
no equivalent for: `round_to_weekday`, `trunc_to_weekday`, `round_to_month` and
`trunc_to_month`. Weekday rounding is always unique within a seven-day week;
month rounding sends the midpoint (the 15th of a 28-day February, the 16th of a
30-day month) to the later month. `NaiveDateTime` and `Zoned` have the same four
methods: they move only the date, keeping the time of day, and a `Zoned` keeps
its fixed offset too. With `std`, `Zoned` also has `_in_zone` variants that take a
`tz::TimeZoneData`, follow that zone's offset for the new date, and return `None`
when the rounded wall time lands in a DST gap or a repeated hour.

## Verifying a port

The suite compares kaal against chrono over random and edge-case inputs and
requires identical output and identical errors:

    cargo test --all-features

`tests/differential.rs` is the place to extend when you find a case kaal and your
old code disagree on.
