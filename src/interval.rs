//! Half-open ranges of instants, [`Interval`], with set operations, shifting
//! and stepping iterators.
//!
//! ```
//! use kaal::{Interval, Span, Timestamp};
//!
//! let start = Timestamp::parse_rfc3339("2024-01-01T00:00:00Z").unwrap();
//! let day = Interval::from_start(start, Span::days(1)).unwrap();
//! assert_eq!(day.chunks(Span::hours(6)).count(), 4);
//! ```

use crate::{Span, Timestamp};
use core::fmt;

/// A half-open range of instants, `start..end`.
///
/// `start` is included and `end` is excluded, so two intervals that meet at a
/// boundary leave no gap and share no instant. An interval whose bounds are
/// equal is empty and contains nothing. `end` is never earlier than `start`.
///
/// ```
/// use kaal::{Interval, Span, Timestamp};
///
/// let day = Interval::new(
///     Timestamp::parse_rfc3339("2024-01-01T00:00:00Z").unwrap(),
///     Timestamp::parse_rfc3339("2024-01-02T00:00:00Z").unwrap(),
/// )
/// .unwrap();
/// assert_eq!(day.duration(), Span::hours(24));
/// assert!(day.contains(Timestamp::parse_rfc3339("2024-01-01T12:00:00Z").unwrap()));
/// assert!(!day.contains(Timestamp::parse_rfc3339("2024-01-02T00:00:00Z").unwrap()));
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Interval {
    start: Timestamp,
    end: Timestamp,
}

impl Interval {
    /// The interval from `start` up to but not including `end`; `None` when
    /// `end` is earlier than `start`.
    ///
    /// ```
    /// use kaal::{Interval, Timestamp};
    ///
    /// let t = Timestamp::from_secs(100).unwrap();
    /// assert!(Interval::new(t, t).unwrap().is_empty());
    /// assert!(Interval::new(t, t - kaal::Span::seconds(1)).is_none());
    /// ```
    pub fn new(start: Timestamp, end: Timestamp) -> Option<Interval> {
        if start <= end {
            Some(Interval { start, end })
        } else {
            None
        }
    }

    /// The empty interval at `at`.
    pub const fn empty(at: Timestamp) -> Interval {
        Interval { start: at, end: at }
    }

    /// An interval of `duration` starting at `start`; `None` for a negative
    /// duration or when the end leaves the supported range.
    ///
    /// ```
    /// use kaal::{Interval, Span, Timestamp};
    ///
    /// let start = Timestamp::from_secs(0).unwrap();
    /// let hour = Interval::from_start(start, Span::hours(1)).unwrap();
    /// assert_eq!(hour.end(), start + Span::hours(1));
    /// assert!(Interval::from_start(start, Span::seconds(-1)).is_none());
    /// ```
    pub fn from_start(start: Timestamp, duration: Span) -> Option<Interval> {
        if duration.is_negative() {
            return None;
        }
        Some(Interval {
            start,
            end: start.checked_add(duration)?,
        })
    }

    /// An interval of `duration` ending at `end`; `None` for a negative
    /// duration or when the start leaves the supported range.
    ///
    /// ```
    /// use kaal::{Interval, Span, Timestamp};
    ///
    /// let end = Timestamp::from_secs(0).unwrap();
    /// let hour = Interval::from_end(end, Span::hours(1)).unwrap();
    /// assert_eq!(hour.start(), end - Span::hours(1));
    /// ```
    pub fn from_end(end: Timestamp, duration: Span) -> Option<Interval> {
        if duration.is_negative() {
            return None;
        }
        Some(Interval {
            start: end.checked_sub(duration)?,
            end,
        })
    }

    /// The first instant.
    pub const fn start(&self) -> Timestamp {
        self.start
    }

    /// The instant just past the last one, or the start for an empty interval.
    pub const fn end(&self) -> Timestamp {
        self.end
    }

    /// The length of the interval, `end - start`; zero when empty.
    ///
    /// Unrounded, so a day across a daylight-saving change is 23 or 25 hours.
    /// The difference always fits a [`Span`] because the timestamp range is
    /// far narrower than the span range.
    pub fn duration(&self) -> Span {
        self.end.signed_duration_since(self.start)
    }

    /// True when the interval holds no instant.
    pub const fn is_empty(&self) -> bool {
        self.start.as_secs() == self.end.as_secs()
            && self.start.subsec_nanos() == self.end.subsec_nanos()
    }

    /// True when `at` lies in the interval.
    ///
    /// Compare against [`Interval::end`] directly to test closing the range
    /// with `<=`.
    pub fn contains(&self, at: Timestamp) -> bool {
        self.start <= at && at < self.end
    }

    /// True when every instant of `other` is in the interval. An empty `other`
    /// is contained whenever its point lies in `[start, end]`.
    ///
    /// ```
    /// use kaal::{Interval, Span, Timestamp};
    ///
    /// let start = Timestamp::from_secs(100).unwrap();
    /// let day = Interval::from_start(start, Span::days(1)).unwrap();
    /// assert!(day.contains_interval(Interval::from_start(start, Span::hours(6)).unwrap()));
    /// assert!(!day.contains_interval(Interval::from_end(start, Span::seconds(1)).unwrap()));
    /// ```
    pub fn contains_interval(&self, other: Interval) -> bool {
        self.start <= other.start && other.end <= self.end
    }

    /// True when the two intervals share at least one instant. Intervals that
    /// only touch at a boundary do not, and an empty interval intersects
    /// nothing, matching [`Interval::intersection`].
    ///
    /// ```
    /// use kaal::{Interval, Span, Timestamp};
    ///
    /// let t = Timestamp::from_secs(100).unwrap();
    /// let a = Interval::from_start(t, Span::hours(1)).unwrap();
    /// let b = Interval::from_start(t + Span::hours(1), Span::hours(1)).unwrap();
    /// assert!(!a.intersects(b));
    /// ```
    pub fn intersects(&self, other: Interval) -> bool {
        self.start < self.end
            && other.start < other.end
            && self.start < other.end
            && other.start < self.end
    }

    /// The overlap of the two intervals; `None` when they are disjoint or only
    /// touch at a boundary.
    ///
    /// ```
    /// use kaal::{Interval, Span, Timestamp};
    ///
    /// let t = Timestamp::from_secs(100).unwrap();
    /// let a = Interval::from_start(t, Span::hours(2)).unwrap();
    /// let b = Interval::from_start(t + Span::hours(1), Span::hours(2)).unwrap();
    /// let overlap = a.intersection(b).unwrap();
    /// assert_eq!(overlap.duration(), Span::hours(1));
    /// ```
    pub fn intersection(&self, other: Interval) -> Option<Interval> {
        let start = if self.start >= other.start {
            self.start
        } else {
            other.start
        };
        let end = if self.end <= other.end {
            self.end
        } else {
            other.end
        };
        if start < end {
            Some(Interval { start, end })
        } else {
            None
        }
    }

    /// The union of two intervals that overlap or touch; `None` when neither
    /// holds, since a gap cannot be represented by one interval.
    ///
    /// Empty intervals are ignored, so an empty interval inside the other
    /// merges to that other interval.
    ///
    /// ```
    /// use kaal::{Interval, Span, Timestamp};
    ///
    /// let t = Timestamp::from_secs(100).unwrap();
    /// let a = Interval::from_start(t, Span::hours(1)).unwrap();
    /// let b = Interval::from_start(t + Span::hours(1), Span::hours(1)).unwrap();
    /// assert_eq!(a.merge(b).unwrap().duration(), Span::hours(2));
    /// ```
    pub fn merge(self, other: Interval) -> Option<Interval> {
        if (self.start < other.end && other.start < self.end)
            || self.end == other.start
            || other.end == self.start
        {
            Some(self.convex_hull(other))
        } else {
            None
        }
    }

    /// The smallest interval that covers both, gap included.
    ///
    /// ```
    /// use kaal::{Interval, Span, Timestamp};
    ///
    /// let t = Timestamp::from_secs(100).unwrap();
    /// let a = Interval::from_start(t, Span::hours(1)).unwrap();
    /// let b = Interval::from_start(t + Span::hours(5), Span::hours(1)).unwrap();
    /// assert_eq!(a.convex_hull(b).duration(), Span::hours(6));
    /// ```
    pub fn convex_hull(self, other: Interval) -> Interval {
        Interval {
            start: if self.start <= other.start {
                self.start
            } else {
                other.start
            },
            end: if self.end >= other.end {
                self.end
            } else {
                other.end
            },
        }
    }

    /// The same interval moved by `span`; `None` when either end leaves the
    /// supported range.
    ///
    /// ```
    /// use kaal::{Interval, Span, Timestamp};
    ///
    /// let t = Timestamp::from_secs(100).unwrap();
    /// let day = Interval::from_start(t, Span::days(1)).unwrap();
    /// assert_eq!(day.shift_by(Span::hours(-1)).unwrap().start(), t - Span::hours(1));
    /// ```
    pub fn shift_by(self, span: Span) -> Option<Interval> {
        Some(Interval {
            start: self.start.checked_add(span)?,
            end: self.end.checked_add(span)?,
        })
    }

    /// The instants `start`, `start + step`, and so on while below the end.
    ///
    /// A zero or negative step yields no instants. The last instant is always
    /// below [`Interval::end`], so an interval of ten minutes stepped by three
    /// yields four instants, not five.
    ///
    /// ```
    /// use kaal::{Interval, Span, Timestamp};
    ///
    /// let start = Timestamp::from_secs(0).unwrap();
    /// let ten_minutes = Interval::from_start(start, Span::minutes(10)).unwrap();
    /// assert_eq!(ten_minutes.iter_by(Span::minutes(3)).count(), 4);
    /// ```
    pub fn iter_by(self, step: Span) -> IntervalIter {
        IntervalIter {
            next: self.start,
            end: self.end,
            step,
            done: step.is_negative() || step.is_zero() || self.is_empty(),
        }
    }

    /// The interval cut into consecutive pieces of at most `step`, the last one
    /// shorter when the length is not a multiple of `step`.
    ///
    /// A zero or negative step yields nothing. Every instant of the interval
    /// falls in exactly one piece, and an empty interval has no pieces.
    ///
    /// ```
    /// use kaal::{Interval, Span, Timestamp};
    ///
    /// let start = Timestamp::from_secs(0).unwrap();
    /// let hour = Interval::from_start(start, Span::hours(1)).unwrap();
    /// let pieces: Vec<_> = hour.chunks(Span::minutes(25)).collect();
    /// assert_eq!(pieces.len(), 3);
    /// assert_eq!(pieces[2].duration(), Span::minutes(10));
    /// ```
    pub fn chunks(self, step: Span) -> Chunks {
        Chunks {
            next: self.start,
            end: self.end,
            step,
            done: step.is_negative() || step.is_zero() || self.is_empty(),
        }
    }
}

impl fmt::Debug for Interval {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Interval({}..{})", self.start, self.end)
    }
}

/// The instants of an [`Interval`] at a fixed step; see [`Interval::iter_by`].
#[derive(Clone, Debug)]
pub struct IntervalIter {
    next: Timestamp,
    end: Timestamp,
    step: Span,
    done: bool,
}

impl Iterator for IntervalIter {
    type Item = Timestamp;

    fn next(&mut self) -> Option<Timestamp> {
        if self.done || self.next >= self.end {
            self.done = true;
            return None;
        }
        let current = self.next;
        match self.next.checked_add(self.step) {
            Some(next) if next > current => self.next = next,
            _ => self.done = true,
        }
        Some(current)
    }
}

/// Consecutive intervals of at most one step; see [`Interval::chunks`].
#[derive(Clone, Debug)]
pub struct Chunks {
    next: Timestamp,
    end: Timestamp,
    step: Span,
    done: bool,
}

impl Iterator for Chunks {
    type Item = Interval;

    fn next(&mut self) -> Option<Interval> {
        if self.done || self.next >= self.end {
            self.done = true;
            return None;
        }
        let start = self.next;
        let end = match start.checked_add(self.step) {
            Some(end) if end < self.end => end,
            _ => self.end,
        };
        self.next = end;
        if end >= self.end {
            self.done = true;
        }
        Some(Interval { start, end })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(secs: i64) -> Timestamp {
        Timestamp::from_secs(secs).unwrap()
    }

    #[test]
    fn construction() {
        assert!(Interval::new(at(10), at(5)).is_none());
        let empty = Interval::new(at(10), at(10)).unwrap();
        assert!(empty.is_empty());
        assert_eq!(empty.duration(), Span::ZERO);
        assert!(!empty.contains(at(10)));
        assert_eq!(Interval::from_start(at(0), Span::seconds(-1)), None);
        assert_eq!(Interval::from_end(at(0), Span::seconds(-1)), None);
        assert_eq!(
            Interval::from_end(at(0), Span::seconds(1)).unwrap().start(),
            at(-1)
        );
        assert!(Interval::from_start(Timestamp::MAX, Span::seconds(1)).is_none());
    }

    #[test]
    fn containment_uses_half_open_bounds() {
        let i = Interval::new(at(10), at(20)).unwrap();
        assert!(!i.contains(at(9)));
        assert!(i.contains(at(10)));
        assert!(i.contains(at(19)));
        assert!(!i.contains(at(20)));
        assert!(i.contains_interval(Interval::new(at(10), at(20)).unwrap()));
        assert!(!i.contains_interval(Interval::new(at(9), at(20)).unwrap()));
        assert!(i.contains_interval(Interval::new(at(15), at(15)).unwrap()));
    }

    #[test]
    fn overlaps() {
        let a = Interval::new(at(10), at(20)).unwrap();
        let b = Interval::new(at(20), at(30)).unwrap();
        let c = Interval::new(at(19), at(30)).unwrap();
        assert!(!a.intersects(b));
        assert!(a.intersects(c));
        // An empty interval shares no instant, even strictly inside another.
        let e = Interval::new(at(15), at(15)).unwrap();
        assert!(!a.intersects(e));
        assert!(!e.intersects(a));
        assert_eq!(a.intersection(e), None);
        assert_eq!(a.intersection(b), None);
        assert_eq!(
            a.intersection(c).unwrap(),
            Interval::new(at(19), at(20)).unwrap()
        );
        assert_eq!(a.merge(b).unwrap(), Interval::new(at(10), at(30)).unwrap());
        assert_eq!(a.merge(c).unwrap(), Interval::new(at(10), at(30)).unwrap());
        assert_eq!(
            a.merge(Interval::new(at(30), at(40)).unwrap()),
            None,
            "a gap cannot merge"
        );
        assert_eq!(
            a.convex_hull(Interval::new(at(30), at(40)).unwrap()),
            Interval::new(at(10), at(40)).unwrap()
        );
    }

    #[test]
    fn empty_merges() {
        let a = Interval::new(at(10), at(20)).unwrap();
        let inside = Interval::empty(at(15));
        let outside = Interval::empty(at(25));
        assert_eq!(a.merge(inside), Some(a));
        assert_eq!(a.merge(outside), None);
        assert_eq!(
            Interval::empty(at(15)).merge(a),
            Some(a),
            "an empty left side merges"
        );
        assert_eq!(
            Interval::empty(at(15)).merge(Interval::empty(at(15))),
            Some(Interval::empty(at(15)))
        );
        assert_eq!(Interval::empty(at(15)).merge(Interval::empty(at(16))), None);
    }

    #[test]
    fn shifting() {
        let a = Interval::new(at(10), at(20)).unwrap();
        assert_eq!(
            a.shift_by(Span::seconds(-5)).unwrap(),
            Interval::new(at(5), at(15)).unwrap()
        );
        assert!(
            Interval::empty(Timestamp::MIN)
                .shift_by(Span::seconds(-1))
                .is_none()
        );
    }

    #[test]
    fn stepping_covers_the_interval() {
        let i = Interval::new(at(0), at(10)).unwrap();
        let steps: Vec<i64> = i.iter_by(Span::seconds(3)).map(|t| t.as_secs()).collect();
        assert_eq!(steps, vec![0, 3, 6, 9]);
        assert_eq!(i.iter_by(Span::seconds(20)).count(), 1);
        assert_eq!(i.iter_by(Span::ZERO).count(), 0);
        assert_eq!(i.iter_by(Span::seconds(-1)).count(), 0);
        assert_eq!(Interval::empty(at(5)).iter_by(Span::seconds(1)).count(), 0);
        assert_eq!(i.iter_by(Span::seconds(60)).count(), 1);
    }

    #[test]
    fn chunking_partitions_the_interval() {
        let i = Interval::new(at(0), at(10)).unwrap();
        let pieces: Vec<Interval> = i.chunks(Span::seconds(4)).collect();
        assert_eq!(
            pieces,
            vec![
                Interval::new(at(0), at(4)).unwrap(),
                Interval::new(at(4), at(8)).unwrap(),
                Interval::new(at(8), at(10)).unwrap(),
            ]
        );
        assert_eq!(i.chunks(Span::seconds(10)).count(), 1);
        assert_eq!(i.chunks(Span::seconds(1)).count(), 10);
        assert_eq!(i.chunks(Span::ZERO).count(), 0);
        assert_eq!(i.chunks(Span::seconds(-1)).count(), 0);
        assert_eq!(Interval::empty(at(5)).chunks(Span::seconds(1)).count(), 0);
    }

    #[test]
    fn nanosecond_bounds_are_ordered() {
        let a = Timestamp::new(10, 500_000_000).unwrap();
        let b = Timestamp::new(10, 600_000_000).unwrap();
        let i = Interval::new(a, b).unwrap();
        assert!(i.contains(a));
        assert!(!i.contains(b));
        assert_eq!(i.duration(), Span::milliseconds(100));
        assert_eq!(
            Interval::empty(at(10)).shift_by(Span::nanoseconds(1)),
            Some(Interval::empty(Timestamp::new(10, 1).unwrap()))
        );
    }

    #[test]
    fn full_range_duration_is_representable() {
        let whole = Interval::new(Timestamp::MIN, Timestamp::MAX).unwrap();
        assert!(whole.duration().num_nanoseconds().is_none());
        assert_eq!(
            whole.duration(),
            Timestamp::MAX.signed_duration_since(Timestamp::MIN)
        );
    }

    #[test]
    fn debug_shows_bounds() {
        let i = Interval::new(at(0), at(1)).unwrap();
        assert_eq!(
            format!("{i:?}"),
            "Interval(1970-01-01T00:00:00Z..1970-01-01T00:00:01Z)"
        );
    }
}
