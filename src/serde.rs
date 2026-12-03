//! serde support, wire-compatible with chrono's `serde` feature.
//!
//! * [`Timestamp`], [`Zoned`] and the chrono-shaped `DateTime` serialize as
//!   RFC 3339 strings with 0, 3, 6 or 9 fraction digits and `Z` for a zero
//!   offset, exactly as chrono does.
//! * [`Date`] serializes as `YYYY-MM-DD`; [`Time`] as `HH:MM:SS[.fraction]`;
//!   [`Span`] as the tuple
//!   `(secs, nanos)` with floor semantics.
//! * [`Interval`] serializes as a map with `start` and `end` instants;
//!   [`Timeline`] as an array of those in canonical order. Deserialization
//!   rejects empty, unsorted, overlapping or touching timeline segments.
//! * [`ts_seconds`] and friends are `#[serde(with = "...")]` modules that store an
//!   instant as an integer, like `chrono::serde::ts_seconds`.

use crate::{Date, Interval, Span, Time, Timeline, Timestamp, Zoned};
use ::alloc::format;
use ::alloc::vec::Vec;
use ::serde::ser::{SerializeSeq, SerializeStruct};
use ::serde::{Deserialize, Deserializer, Serialize, Serializer, de, ser};
use core::fmt;
use core::marker::PhantomData;

macro_rules! string_form {
    ($ty:ty, $expecting:expr) => {
        impl Serialize for $ty {
            fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.collect_str(self)
            }
        }

        impl<'de> Deserialize<'de> for $ty {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<$ty, D::Error> {
                struct V;
                impl de::Visitor<'_> for V {
                    type Value = $ty;
                    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                        f.write_str($expecting)
                    }
                    fn visit_str<E: de::Error>(self, v: &str) -> Result<$ty, E> {
                        v.parse().map_err(E::custom)
                    }
                }
                d.deserialize_str(V)
            }
        }
    };
}

string_form!(Timestamp, "an RFC 3339 formatted date and time string");
string_form!(Zoned, "an RFC 3339 formatted date and time string");
string_form!(Date, "a formatted date string");
string_form!(Time, "a formatted time-of-day string");

/// The fields of a serialized [`Interval`], in output order.
const INTERVAL_FIELDS: &[&str] = &["start", "end"];

impl Serialize for Interval {
    /// Serializes as a map with `start` and `end`, both RFC 3339 instants.
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut out = s.serialize_struct("Interval", INTERVAL_FIELDS.len())?;
        out.serialize_field("start", &self.start())?;
        out.serialize_field("end", &self.end())?;
        out.end()
    }
}

/// The field names of a serialized [`Interval`].
enum IntervalField {
    Start,
    End,
}

impl<'de> Deserialize<'de> for IntervalField {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<IntervalField, D::Error> {
        struct V;
        impl de::Visitor<'_> for V {
            type Value = IntervalField;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an Interval field")
            }
            fn visit_str<E: de::Error>(self, v: &str) -> Result<IntervalField, E> {
                match v {
                    "start" => Ok(IntervalField::Start),
                    "end" => Ok(IntervalField::End),
                    _ => Err(E::unknown_field(v, INTERVAL_FIELDS)),
                }
            }
        }
        d.deserialize_identifier(V)
    }
}

impl<'de> Deserialize<'de> for Interval {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Interval, D::Error> {
        struct V;

        fn build<E: de::Error>(start: Timestamp, end: Timestamp) -> Result<Interval, E> {
            Interval::new(start, end)
                .ok_or_else(|| E::custom("interval start must not be after end"))
        }

        impl<'de> de::Visitor<'de> for V {
            type Value = Interval;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an Interval with start and end")
            }

            fn visit_seq<A: de::SeqAccess<'de>>(self, mut seq: A) -> Result<Interval, A::Error> {
                let start = seq
                    .next_element()?
                    .ok_or_else(|| de::Error::invalid_length(0, &self))?;
                let end = seq
                    .next_element()?
                    .ok_or_else(|| de::Error::invalid_length(1, &self))?;
                build(start, end)
            }

            fn visit_map<A: de::MapAccess<'de>>(self, mut map: A) -> Result<Interval, A::Error> {
                let mut start = None;
                let mut end = None;
                while let Some(field) = map.next_key::<IntervalField>()? {
                    match field {
                        IntervalField::Start => {
                            if start.replace(map.next_value()?).is_some() {
                                return Err(de::Error::duplicate_field("start"));
                            }
                        }
                        IntervalField::End => {
                            if end.replace(map.next_value()?).is_some() {
                                return Err(de::Error::duplicate_field("end"));
                            }
                        }
                    }
                }
                let start = start.ok_or_else(|| de::Error::missing_field("start"))?;
                let end = end.ok_or_else(|| de::Error::missing_field("end"))?;
                build(start, end)
            }
        }

        d.deserialize_struct("Interval", INTERVAL_FIELDS, V)
    }
}

impl Serialize for Timeline {
    /// Serializes as an array of `{start, end}` objects in canonical order.
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut out = s.serialize_seq(Some(self.segment_count()))?;
        for segment in self.segments() {
            out.serialize_element(&segment)?;
        }
        out.end()
    }
}

impl<'de> Deserialize<'de> for Timeline {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Timeline, D::Error> {
        struct V;
        impl<'de> de::Visitor<'de> for V {
            type Value = Timeline;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an array of sorted, disjoint intervals")
            }

            fn visit_seq<A: de::SeqAccess<'de>>(self, mut seq: A) -> Result<Timeline, A::Error> {
                let mut segments: Vec<Interval> = Vec::new();
                while let Some(segment) = seq.next_element::<Interval>()? {
                    if segment.is_empty() {
                        return Err(de::Error::custom("timeline segments must not be empty"));
                    }
                    if let Some(previous) = segments.last() {
                        if segment.start() <= previous.end() {
                            return Err(de::Error::custom(
                                "timeline segments must be sorted and must not overlap or touch",
                            ));
                        }
                    }
                    segments.push(segment);
                }
                Ok(Timeline::from_canonical_segments(segments))
            }
        }
        d.deserialize_seq(V)
    }
}

impl Serialize for Span {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let (secs, nanos) = self.floor_parts();
        (secs, nanos as i32).serialize(s)
    }
}

impl<'de> Deserialize<'de> for Span {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Span, D::Error> {
        let (secs, nanos) = <(i64, i32)>::deserialize(d)?;
        if !(0..1_000_000_000).contains(&nanos) {
            return Err(de::Error::custom("Span out of bounds"));
        }
        Span::new(secs, nanos).ok_or_else(|| de::Error::custom("Span out of bounds"))
    }
}

/// An instant type that can be stored as an integer count since the Unix epoch.
pub trait UnixTime: Sized {
    /// From `secs` and `nanos` (below 10⁹) since the epoch.
    fn from_unix_parts(secs: i64, nanos: u32) -> Option<Self>;
    /// From milliseconds.
    fn from_unix_millis(ms: i64) -> Option<Self>;
    /// From microseconds.
    fn from_unix_micros(us: i64) -> Option<Self>;
    /// From nanoseconds.
    fn from_unix_nanos(ns: i64) -> Option<Self>;
    /// Whole seconds (floor).
    fn unix_secs(&self) -> i64;
    /// Milliseconds (floor).
    fn unix_millis(&self) -> i64;
    /// Microseconds (floor).
    fn unix_micros(&self) -> i64;
    /// Nanoseconds, `None` when it does not fit `i64`.
    fn unix_nanos_opt(&self) -> Option<i64>;
}

impl UnixTime for Timestamp {
    fn from_unix_parts(secs: i64, nanos: u32) -> Option<Self> {
        Timestamp::new(secs, nanos)
    }
    fn from_unix_millis(ms: i64) -> Option<Self> {
        Timestamp::from_millis(ms)
    }
    fn from_unix_micros(us: i64) -> Option<Self> {
        Timestamp::from_micros(us)
    }
    fn from_unix_nanos(ns: i64) -> Option<Self> {
        Some(Timestamp::from_nanos(ns))
    }
    fn unix_secs(&self) -> i64 {
        self.as_secs()
    }
    fn unix_millis(&self) -> i64 {
        self.as_millis()
    }
    fn unix_micros(&self) -> i64 {
        self.as_micros()
    }
    fn unix_nanos_opt(&self) -> Option<i64> {
        self.as_nanos_opt()
    }
}

/// How an integer in one unit maps onto an instant.
struct TsVisitor<T> {
    from_i64: fn(i64) -> Option<T>,
    from_parts: fn(i64, u32) -> Option<T>,
    unit: &'static str,
    per_sec: u64,
    nanos_per: u64,
}

impl<T: UnixTime> TsVisitor<T> {
    fn new(
        unit: &'static str,
        from_i64: fn(i64) -> Option<T>,
        per_sec: u64,
        nanos_per: u64,
    ) -> Self {
        TsVisitor {
            from_i64,
            from_parts: T::from_unix_parts,
            unit,
            per_sec,
            nanos_per,
        }
    }
}

impl<T> de::Visitor<'_> for TsVisitor<T> {
    type Value = T;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "a unix timestamp in {}", self.unit)
    }
    fn visit_i64<E: de::Error>(self, v: i64) -> Result<T, E> {
        (self.from_i64)(v).ok_or_else(|| E::custom(format!("value is not a legal timestamp: {v}")))
    }
    fn visit_u64<E: de::Error>(self, v: u64) -> Result<T, E> {
        let parts = if self.per_sec == 1 {
            i64::try_from(v).ok().map(|s| (s, 0))
        } else {
            Some((
                (v / self.per_sec) as i64,
                ((v % self.per_sec) * self.nanos_per) as u32,
            ))
        };
        parts
            .and_then(|(s, n)| (self.from_parts)(s, n))
            .ok_or_else(|| E::custom(format!("value is not a legal timestamp: {v}")))
    }
}

macro_rules! ts_module {
    ($name:ident, $name_opt:ident, $to:ident, $from:expr, $unit:expr, $per_sec:expr, $nanos_per:expr, $doc:expr) => {
        #[doc = $doc]
        pub mod $name {
            use super::*;

            /// Serializes the instant as an integer.
            pub fn serialize<T: UnixTime, S: Serializer>(t: &T, s: S) -> Result<S::Ok, S::Error> {
                s.serialize_i64(t.$to())
            }
            /// Deserializes an integer into an instant.
            pub fn deserialize<'de, T: UnixTime, D: Deserializer<'de>>(
                d: D,
            ) -> Result<T, D::Error> {
                d.deserialize_i64(TsVisitor::new($unit, $from, $per_sec, $nanos_per))
            }
        }

        #[doc = $doc]
        pub mod $name_opt {
            use super::*;

            /// Serializes an optional instant as an integer or null.
            pub fn serialize<T: UnixTime, S: Serializer>(
                t: &Option<T>,
                s: S,
            ) -> Result<S::Ok, S::Error> {
                match t {
                    Some(t) => s.serialize_some(&t.$to()),
                    None => s.serialize_none(),
                }
            }
            /// Deserializes an integer or null.
            pub fn deserialize<'de, T: UnixTime, D: Deserializer<'de>>(
                d: D,
            ) -> Result<Option<T>, D::Error> {
                struct V<T>(PhantomData<T>);
                impl<'de, T: UnixTime> de::Visitor<'de> for V<T> {
                    type Value = Option<T>;
                    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                        write!(f, "a unix timestamp in {} or none", $unit)
                    }
                    fn visit_none<E: de::Error>(self) -> Result<Option<T>, E> {
                        Ok(None)
                    }
                    fn visit_unit<E: de::Error>(self) -> Result<Option<T>, E> {
                        Ok(None)
                    }
                    fn visit_some<D2: Deserializer<'de>>(
                        self,
                        d: D2,
                    ) -> Result<Option<T>, D2::Error> {
                        d.deserialize_i64(TsVisitor::new($unit, $from, $per_sec, $nanos_per))
                            .map(Some)
                    }
                }
                d.deserialize_option(V(PhantomData))
            }
        }
    };
}

ts_module!(
    ts_seconds,
    ts_seconds_option,
    unix_secs,
    |s| T::from_unix_parts(s, 0),
    "seconds",
    1,
    1_000_000_000,
    "Whole seconds since the Unix epoch."
);
ts_module!(
    ts_milliseconds,
    ts_milliseconds_option,
    unix_millis,
    T::from_unix_millis,
    "milliseconds",
    1000,
    1_000_000,
    "Milliseconds since the Unix epoch."
);
ts_module!(
    ts_microseconds,
    ts_microseconds_option,
    unix_micros,
    T::from_unix_micros,
    "microseconds",
    1_000_000,
    1000,
    "Microseconds since the Unix epoch."
);

/// Nanoseconds since the Unix epoch (fails to serialize outside roughly 1677..2262).
pub mod ts_nanoseconds {
    use super::*;

    /// Serializes the instant as an integer.
    pub fn serialize<T: UnixTime, S: Serializer>(t: &T, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_i64(t.unix_nanos_opt().ok_or_else(|| {
            ser::Error::custom("value out of range for a timestamp with nanosecond precision")
        })?)
    }
    /// Deserializes an integer into an instant.
    pub fn deserialize<'de, T: UnixTime, D: Deserializer<'de>>(d: D) -> Result<T, D::Error> {
        d.deserialize_i64(TsVisitor::new(
            "nanoseconds",
            T::from_unix_nanos,
            1_000_000_000,
            1,
        ))
    }
}

/// Nanoseconds since the Unix epoch, optional.
pub mod ts_nanoseconds_option {
    use super::*;

    /// Serializes an optional instant as an integer or null.
    pub fn serialize<T: UnixTime, S: Serializer>(t: &Option<T>, s: S) -> Result<S::Ok, S::Error> {
        match t {
            Some(t) => s.serialize_some(&t.unix_nanos_opt().ok_or_else(|| {
                ser::Error::custom("value out of range for a timestamp with nanosecond precision")
            })?),
            None => s.serialize_none(),
        }
    }
    /// Deserializes an integer or null.
    pub fn deserialize<'de, T: UnixTime, D: Deserializer<'de>>(
        d: D,
    ) -> Result<Option<T>, D::Error> {
        struct V<T>(PhantomData<T>);
        impl<'de, T: UnixTime> de::Visitor<'de> for V<T> {
            type Value = Option<T>;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a unix timestamp in nanoseconds or none")
            }
            fn visit_none<E: de::Error>(self) -> Result<Option<T>, E> {
                Ok(None)
            }
            fn visit_unit<E: de::Error>(self) -> Result<Option<T>, E> {
                Ok(None)
            }
            fn visit_some<D2: Deserializer<'de>>(self, d: D2) -> Result<Option<T>, D2::Error> {
                d.deserialize_i64(TsVisitor::new(
                    "nanoseconds",
                    T::from_unix_nanos,
                    1_000_000_000,
                    1,
                ))
                .map(Some)
            }
        }
        d.deserialize_option(V(PhantomData))
    }
}
