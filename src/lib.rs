//! # kaal
//!
//! A time library: UTC instants, signed spans, intervals, timelines, civil dates, fixed offsets,
//! RFC 3339, RFC 2822, a strftime subset and local time read from the system
//! TZif database. No `unsafe`, no bundled time-zone data.
//!
//! The crate builds as `no_std` with `alloc`. The `std` feature, on by default,
//! adds the `tz` and `clock` modules and `compat::Local`, `Timestamp::now`, the
//! `std::time::SystemTime` and `std::time::Duration` conversions, and the
//! `Local` serde impl. With `default-features = false` nothing reads the clock,
//! the environment or the filesystem. The `rand` feature implements
//! `rand::distr::Distribution` for [`Timestamp`], [`Date`] and
//! [`NaiveDateTime`], so `rng.random()` yields values in their supported ranges
//! and `rng.random_range(..)` samples bounded `Timestamp`s, `Date`s and
//! `NaiveDateTime`s; see the `random` module.
//!
//! The output and parsing rules follow chrono 0.4 byte for byte, so values
//! written by chrono read back identically and the other way round. The
//! [`compat`] module offers chrono-shaped names to ease a migration.
//!
//! ```
//! use kaal::{Offset, Span, Timestamp};
//!
//! let t = Timestamp::parse_rfc3339("2023-11-14T22:13:20.5Z").unwrap();
//! assert_eq!(t.as_secs(), 1_700_000_000);
//! let later = t + Span::hours(2);
//! assert_eq!(later.to_string(), "2023-11-15T00:13:20.500Z");
//! let tokyo = later.to_zoned(Offset::east(9 * 3600).unwrap());
//! assert_eq!(tokyo.format("%Y-%m-%d %H:%M").unwrap(), "2023-11-15 09:13");
//! ```
//!
//! ## Rounding
//!
//! `duration_round` and `duration_trunc` take a [`Span`] as the unit and count
//! whole multiples from the Unix epoch: rounding picks the nearest multiple,
//! halves away from zero, and truncation moves toward the epoch.
//!
//! ```
//! use kaal::{Date, NaiveDateTime, Span, Timestamp, Time};
//!
//! assert_eq!(
//!     Span::seconds(90).duration_round(Span::minutes(1)).unwrap(),
//!     Span::minutes(2)
//! );
//! assert_eq!(
//!     Span::seconds(90).duration_trunc(Span::minutes(1)).unwrap(),
//!     Span::minutes(1)
//! );
//!
//! let t = Timestamp::parse_rfc3339("2023-11-14T22:13:20.750Z").unwrap();
//! assert_eq!(
//!     t.duration_round(Span::seconds(1)).unwrap().to_string(),
//!     "2023-11-14T22:13:21Z"
//! );
//! assert_eq!(
//!     t.duration_trunc(Span::seconds(1)).unwrap().to_string(),
//!     "2023-11-14T22:13:20Z"
//! );
//!
//! // Civil values are read as UTC.
//! let dt = NaiveDateTime::new(
//!     Date::from_ymd(2024, 1, 1).unwrap(),
//!     Time::from_hms_nano(22, 13, 20, 500_000_000).unwrap(),
//! );
//! assert_eq!(dt.duration_round(Span::minutes(1)).unwrap().time().to_string(), "22:13:00");
//! assert_eq!(
//!     Date::from_ymd(2024, 1, 1).unwrap().duration_trunc(Span::days(7)).unwrap().to_string(),
//!     "2023-12-28"
//! );
//! ```
//!
//! Calendar boundaries do not need a span: a [`Date`] rounds to the nearest day
//! of the week or to the nearest month start.
//!
//! ```
//! use kaal::{Date, Weekday};
//!
//! let monday = Date::from_ymd(2024, 1, 1).unwrap();
//! assert_eq!(monday.round_to_weekday(Weekday::Thu).unwrap().to_string(), "2024-01-04");
//! assert_eq!(monday.trunc_to_month().to_string(), "2024-01-01");
//! ```
//!
//! [`NaiveDateTime`] and [`Zoned`] offer the same four boundaries and keep the
//! time of day; a `Zoned` also keeps its fixed offset, so no gap or fold has to
//! be resolved. With the `std` feature, the `_in_zone` variants take a
//! `tz::TimeZoneData` and use its real rules instead: the offset follows the
//! zone, and a rounded wall time that falls in a DST gap or a repeated hour
//! returns `None` rather than a guess.
//!
//! ## Intervals and timelines
//!
//! An [`Interval`] is a half-open range of instants, `start..end`: it contains
//! its start and not its end, so consecutive intervals neither overlap nor
//! leave gaps. It carries set operations (`contains`, `intersects`,
//! `intersection`, `merge`, `convex_hull`) and two ways to walk it: `iter_by`
//! yields instants at a step and `chunks` cuts it into consecutive pieces.
//!
//! ```
//! use kaal::{Interval, Span, Timestamp};
//!
//! let start = Timestamp::parse_rfc3339("2024-01-01T00:00:00Z").unwrap();
//! let day = Interval::from_start(start, Span::days(1)).unwrap();
//! let first_half = Interval::from_start(start, Span::hours(12)).unwrap();
//! assert!(day.contains_interval(first_half));
//! assert_eq!(day.intersection(first_half), Some(first_half));
//! assert_eq!(day.chunks(Span::hours(9)).count(), 3);
//! ```
//!
//! A [`Timeline`] is a canonical set of instants: sorted, disjoint intervals that
//! merge when they overlap or touch. It answers coverage questions, reports the
//! total covered length and the interior gaps, and supports union, intersection,
//! difference, symmetric difference, insertion, removal and shifting.
//!
//! ```
//! use kaal::{Interval, Span, Timeline, Timestamp};
//!
//! let start = Timestamp::from_secs(0).unwrap();
//! let mut timeline = Timeline::from(Interval::from_start(start, Span::hours(2)).unwrap());
//! timeline.insert(Interval::from_start(start + Span::hours(1), Span::hours(2)).unwrap());
//! assert_eq!(timeline.duration(), Span::hours(3));
//! timeline.remove(Interval::from_start(start + Span::minutes(30), Span::minutes(30)).unwrap());
//! assert_eq!(timeline.segment_count(), 2);
//! assert_eq!(timeline.gaps().count(), 1);
//! ```
//!
//! ## Schedules and clocks
//!
//! A [`Schedule`] is a recurrence: every fixed [`Span`], every N months, or on a
//! set of weekdays. Its occurrences are strictly increasing instants, and
//! `timeline` collects a window of them into a [`Timeline`], up to
//! [`MAX_TIMELINE_OCCURRENCES`]. The smallest step is one second. With the `std`
//! feature, a `ZoneSchedule` runs a schedule in a `tz::TimeZoneData` and
//! resolves daylight-saving gaps and folds; the `schedule` module documents the
//! policy. The `clock` module (`std`) has a `Clock` trait, a real `SystemClock`,
//! a settable `MockClock`, and `Stopwatch` and `Timer` over any clock, so
//! tests need not sleep.
//!
//! ```
//! use kaal::{Schedule, Span, Timestamp};
//!
//! let start = Timestamp::from_secs(0).unwrap();
//! let every_hour = Schedule::every(Span::hours(1)).unwrap();
//! let times: Vec<_> = every_hour.starting_at(start).take(3).collect();
//! assert_eq!(times[2].as_secs(), 7200);
//! ```
//!
//! ## Differences from chrono
//!
//! * RFC 3339 and RFC 2822 `:60` (a leap second) parse, as the first instant of
//!   the next second; chrono keeps a nanosecond field above 10⁹ instead.
//! * `strftime`: `%C` prints the true century for every year; chrono prints
//!   garbage outside 0..=9999.
//! * `FromStr` (and serde `Deserialize`) accept chrono's relaxed grammar:
//!   unpadded fields, spaces between components, `UTC`, offsets without a
//!   colon and signed years outside 0..=9999. `parse_rfc3339` is the strict
//!   form, as chrono's `parse_from_rfc3339`.
//! * Month arithmetic ([`Months`], `checked_add_months` on [`Date`],
//!   [`NaiveDateTime`], [`Timestamp`] and [`Zoned`]) clamps the day to the last
//!   day of the target month, as chrono does.
//! * Rounding ([`Span`], [`Timestamp`], [`Zoned`], [`NaiveDateTime`], [`Date`]
//!   and the compat `DateTime`) measures from the Unix epoch, halves away from
//!   zero and truncates toward it. A [`Date`] rounds its midnight and returns
//!   `None` when the unit leaves a time of day behind. The method names follow
//!   chrono's `DurationRound`, but the rules are kaal's own: a negative unit is
//!   used as its magnitude, and the result is an `Option` where chrono returns
//!   a `Result`.
//! * Calendar-boundary rounding (`round_to_weekday`, `trunc_to_weekday`,
//!   `round_to_month`, `trunc_to_month` on [`Date`], [`NaiveDateTime`] and
//!   [`Zoned`], plus the `_in_zone` forms) has no chrono equivalent, so nothing
//!   constrains its shape. The date-time forms move only the date and keep the
//!   clock time.
//! * `parse_from_str` supports the specifiers listed under
//!   [strptime](#strptime); the others fail with an error that
//!   [`ParseError::is_unsupported_specifier`] recognises. A leap second
//!   (`:60`) carries into the next second, so a [`NaiveDateTime`] never holds
//!   one; on the last second of the last supported day the carry is out of
//!   range, where chrono accepts it.
//! * `validate_format` and `format` reject `%#z`, which chrono tokenizes but
//!   then fails to write (its `to_string` panics).
//! * `to_rfc2822` panics outside years 0 to 9999, where chrono's formatter
//!   panics too; there is no non-panicking form.
//! * Local time comes from `TZ` or `/etc/localtime` and is re-read when `TZ`
//!   changes. `tz::TimeZoneData` reads TZif files and POSIX rules by name or
//!   from bytes, but there is no bundled database. A `TZ` name that cannot be
//!   found means UTC, as in glibc; chrono guesses a fixed offset instead.
//!
//! ## strptime
//!
//! `Date::parse_from_str`, `NaiveDateTime::parse_from_str` and their
//! [`compat`] counterparts follow chrono's rules (field widths, padding,
//! whitespace, consistency checks and the error for each failure). Supported:
//! `%Y %y %G %g %V %u %w %m %d %e %H %k %I %l %M %S %f %.f %.3f %.6f %.9f %3f %6f
//! %9f %b %h %B %a %A %j %p %P %s %z %:z %::z %:::z %Z %n %t %%` and the composites
//! `%D %F %R %T %X %c %x %r %v`. An offset (`%z`) is checked but a naive result drops it.
//! `%s` is a non-negative Unix timestamp in seconds read as UTC: alone it gives
//! the date and time, next to other fields it must agree with them, and
//! `Date::parse_from_str` still needs a date from the other fields.

#![cfg_attr(all(not(feature = "std"), not(test)), no_std)]
#![forbid(unsafe_code)]
#![warn(missing_docs)]

extern crate alloc;

/// Heap items a `no_std` build cannot get from the prelude.
pub(crate) mod heap {
    pub(crate) use ::alloc::string::{String, ToString};
    pub(crate) use ::alloc::vec;
    pub(crate) use ::alloc::vec::Vec;
}

pub mod calendar;
mod civil;
#[cfg(feature = "std")]
pub mod clock;
pub mod compat;
mod date;
mod error;
mod format;
pub mod interval;
mod months;
mod naive;
mod offset;
#[cfg(feature = "rand")]
pub mod random;
mod rfc2822;
mod rfc3339;
pub mod schedule;
#[cfg(feature = "serde")]
pub mod serde;
mod span;
mod strptime;
pub mod timeline;
mod timestamp;
#[cfg(feature = "std")]
pub mod tz;
mod zoned;

#[cfg(feature = "std")]
pub use clock::{Clock, Instant, MockClock, Stopwatch, SystemClock, Timer};
pub use date::{Date, IsoWeek, Time, Weekday};
pub use error::{FormatError, OutOfRangeError, ParseError, SpanParseError};
pub use interval::Interval;
pub use months::Months;
pub use naive::{NaiveDateTime, validate_format};
pub use offset::Offset;
pub use rfc3339::SecondsFormat;
pub use schedule::{MAX_TIMELINE_OCCURRENCES, Occurrences, Schedule};
#[cfg(feature = "std")]
pub use schedule::{ZoneOccurrences, ZoneSchedule};
pub use span::Span;
pub use timeline::Timeline;
pub use timestamp::Timestamp;
pub use zoned::Zoned;
