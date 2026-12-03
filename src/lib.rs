//! # kaal
//!
//! A std-only time library: UTC instants, signed spans, civil dates, fixed
//! offsets, RFC 3339, a strftime subset and local time read from the system
//! TZif database. No `unsafe`, no bundled time-zone data.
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
//! ## Differences from chrono
//!
//! * RFC 3339 `:60` (a leap second) parses, as the first instant of the next
//!   second; chrono keeps a nanosecond field above 10⁹ instead.
//! * `strftime`: `%C` prints the true century for every year; chrono prints
//!   garbage outside 0..=9999.
//! * `FromStr` (and serde `Deserialize`) accept chrono's relaxed grammar:
//!   unpadded fields, spaces between components, `UTC`, offsets without a
//!   colon and signed years outside 0..=9999. `parse_rfc3339` is the strict
//!   form, as chrono's `parse_from_rfc3339`.
//! * Not provided: naive date-times, `parse_from_str`, month arithmetic,
//!   rounding and RFC 2822.
//! * Local time comes from `TZ` or `/etc/localtime` and is re-read when `TZ`
//!   changes; there is no `chrono-tz`-style named zone API.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod civil;
pub mod compat;
mod date;
mod error;
mod format;
mod offset;
mod rfc3339;
#[cfg(feature = "serde")]
pub mod serde;
mod span;
mod timestamp;
pub mod tz;
mod zoned;

pub use date::{Date, Time, Weekday};
pub use error::{FormatError, OutOfRangeError, ParseError};
pub use offset::Offset;
pub use rfc3339::SecondsFormat;
pub use span::Span;
pub use timestamp::Timestamp;
pub use zoned::Zoned;
