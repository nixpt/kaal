//! Sets of instants stored as [`Timeline`]s: ordered, disjoint intervals that
//! merge on overlap and touch.
//!
//! An [`Interval`] covers one contiguous range. A [`Timeline`] covers any number
//! of them and keeps the representation canonical: segments are sorted, never
//! overlap, never touch, and never empty. That makes coverage queries, totals,
//! gaps and set algebra cheap and unambiguous.
//!
//! ```
//! use kaal::{Interval, Span, Timeline, Timestamp};
//!
//! let start = Timestamp::from_secs(0).unwrap();
//! let mut timeline = Timeline::from(Interval::from_start(start, Span::hours(2)).unwrap());
//! timeline.insert(Interval::from_start(start + Span::hours(1), Span::hours(2)).unwrap());
//! assert_eq!(timeline.segment_count(), 1);
//! assert_eq!(timeline.duration(), Span::hours(3));
//!
//! let hole = Interval::from_start(start + Span::minutes(30), Span::minutes(30)).unwrap();
//! timeline.remove(hole);
//! assert_eq!(timeline.segment_count(), 2);
//! assert_eq!(timeline.gaps().count(), 1);
//! ```

use crate::heap::Vec;
use crate::{Interval, Span, Timestamp};
use core::fmt;

/// A set of instants stored as sorted, disjoint, non-touching intervals.
///
/// Inserting an interval that overlaps or touches existing segments merges
/// them; removing a range splits segments where needed. The representation is
/// canonical, so two timelines that cover the same instants compare equal
/// regardless of the order they were built in.
///
/// ```
/// use kaal::{Interval, Span, Timeline, Timestamp};
///
/// let t = Timestamp::from_secs(0).unwrap();
/// let mut timeline = Timeline::new();
/// timeline.insert(Interval::from_start(t, Span::hours(1)).unwrap());
/// assert!(timeline.contains(t + Span::minutes(30)));
/// assert!(!timeline.contains(t + Span::hours(1)));
/// ```
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Timeline {
    /// Sorted, non-empty, non-overlapping, non-touching segments.
    segments: Vec<Interval>,
}

impl Timeline {
    /// An empty timeline, covering no instants.
    ///
    /// ```
    /// use kaal::Timeline;
    ///
    /// let timeline = Timeline::new();
    /// assert!(timeline.is_empty());
    /// assert_eq!(timeline.duration(), kaal::Span::ZERO);
    /// ```
    pub fn new() -> Timeline {
        Timeline {
            segments: Vec::new(),
        }
    }

    /// A timeline holding the instants of `interval`; an empty interval yields
    /// an empty timeline.
    pub fn from_interval(interval: Interval) -> Timeline {
        let mut timeline = Timeline::new();
        timeline.insert(interval);
        timeline
    }

    /// A timeline covering every instant of every interval in `intervals`.
    ///
    /// Overlapping and touching intervals merge, so the result is canonical
    /// whatever the input order.
    pub fn from_intervals<I>(intervals: I) -> Timeline
    where
        I: IntoIterator<Item = Interval>,
    {
        intervals.into_iter().collect()
    }

    /// True when no instant is covered.
    pub fn is_empty(&self) -> bool {
        self.segments.is_empty()
    }

    /// The number of disjoint segments.
    ///
    /// Adjacent segments never touch, so this is also the number of covered
    /// ranges. A timeline with one segment covers one contiguous interval.
    pub fn segment_count(&self) -> usize {
        self.segments.len()
    }

    /// The segments in ascending order.
    ///
    /// Each is non-empty, and each starts after the previous one ends.
    ///
    /// ```
    /// use kaal::{Interval, Span, Timeline, Timestamp};
    ///
    /// let t = Timestamp::from_secs(0).unwrap();
    /// let timeline = Timeline::from_intervals([
    ///     Interval::from_start(t, Span::hours(1)).unwrap(),
    ///     Interval::from_start(t + Span::hours(2), Span::hours(1)).unwrap(),
    /// ]);
    /// let segments: Vec<_> = timeline.segments().collect();
    /// assert_eq!(segments.len(), 2);
    /// ```
    pub fn segments(&self) -> impl Iterator<Item = Interval> + '_ {
        self.segments.iter().copied()
    }

    /// The earliest covered instant, or `None` when empty.
    pub fn start(&self) -> Option<Timestamp> {
        self.segments.first().map(|segment| segment.start())
    }

    /// The instant just past the last covered one, or `None` when empty.
    ///
    /// This is the end of the last segment, not of a gap-free range: the
    /// timeline may have holes before it.
    pub fn end(&self) -> Option<Timestamp> {
        self.segments.last().map(|segment| segment.end())
    }

    /// The total covered length, gaps excluded.
    ///
    /// ```
    /// use kaal::{Interval, Span, Timeline, Timestamp};
    ///
    /// let t = Timestamp::from_secs(0).unwrap();
    /// let timeline = Timeline::from_intervals([
    ///     Interval::from_start(t, Span::hours(2)).unwrap(),
    ///     Interval::from_start(t + Span::hours(5), Span::hours(1)).unwrap(),
    /// ]);
    /// assert_eq!(timeline.duration(), Span::hours(3));
    /// ```
    pub fn duration(&self) -> Span {
        self.segments
            .iter()
            .fold(Span::ZERO, |total, segment| total + segment.duration())
    }

    /// True when `at` lies in a covered segment.
    ///
    /// Segment bounds are half-open, so the end of a segment is not covered;
    /// after merging, that is also the start of the gap that follows.
    pub fn contains(&self, at: Timestamp) -> bool {
        let index = self.segments.partition_point(|segment| segment.end() <= at);
        self.segments
            .get(index)
            .is_some_and(|segment| segment.start() <= at)
    }

    /// True when every instant of `interval` is covered.
    ///
    /// A non-empty interval must fit inside one segment, since a contiguous
    /// range cannot span a gap. An empty interval is contained when its point
    /// lies in a segment's closed bounds.
    ///
    /// ```
    /// use kaal::{Interval, Span, Timeline, Timestamp};
    ///
    /// let t = Timestamp::from_secs(0).unwrap();
    /// let timeline = Timeline::from_intervals([
    ///     Interval::from_start(t, Span::hours(2)).unwrap(),
    ///     Interval::from_start(t + Span::hours(4), Span::hours(2)).unwrap(),
    /// ]);
    /// let inside = Interval::from_start(t + Span::minutes(30), Span::hours(1)).unwrap();
    /// let across_gap = Interval::from_start(t + Span::hours(1), Span::hours(3)).unwrap();
    /// assert!(timeline.contains_interval(inside));
    /// assert!(!timeline.contains_interval(across_gap));
    /// ```
    pub fn contains_interval(&self, interval: Interval) -> bool {
        // Segments are disjoint and sorted, so only the first one that ends at
        // or after the interval's end can hold it.
        let index = self
            .segments
            .partition_point(|segment| segment.end() < interval.end());
        self.segments
            .get(index)
            .is_some_and(|segment| segment.contains_interval(interval))
    }

    /// True when every instant of `other` is also covered by this timeline.
    ///
    /// An empty timeline is a subset of any timeline, so every timeline is a
    /// superset of it.
    pub fn is_superset(&self, other: &Timeline) -> bool {
        other
            .segments
            .iter()
            .all(|segment| self.contains_interval(*segment))
    }

    /// True when every instant of this timeline is also covered by `other`.
    pub fn is_subset(&self, other: &Timeline) -> bool {
        other.is_superset(self)
    }

    /// True when the timelines share no instant.
    pub fn is_disjoint(&self, other: &Timeline) -> bool {
        !self.intersects(other)
    }

    /// True when at least one instant is covered by both timelines.
    pub fn intersects(&self, other: &Timeline) -> bool {
        let (mut left, mut right) = (0, 0);
        while left < self.segments.len() && right < other.segments.len() {
            let a = self.segments[left];
            let b = other.segments[right];
            if a.intersects(b) {
                return true;
            }
            if a.end() <= b.end() {
                left += 1;
            } else {
                right += 1;
            }
        }
        false
    }

    /// Adds every instant of `interval`, merging overlapping and touching
    /// segments. An empty interval changes nothing.
    ///
    /// ```
    /// use kaal::{Interval, Span, Timeline, Timestamp};
    ///
    /// let t = Timestamp::from_secs(0).unwrap();
    /// let mut timeline = Timeline::new();
    /// timeline.insert(Interval::from_start(t, Span::hours(1)).unwrap());
    /// timeline.insert(Interval::from_start(t + Span::hours(1), Span::hours(1)).unwrap());
    /// assert_eq!(timeline.segment_count(), 1); // touching segments merged
    /// ```
    pub fn insert(&mut self, interval: Interval) {
        if interval.is_empty() {
            return;
        }
        let mut start = interval.start();
        let mut end = interval.end();
        let first = self
            .segments
            .partition_point(|segment| segment.end() < start);
        let last = self
            .segments
            .partition_point(|segment| segment.start() <= end);
        if first < last {
            start = start.min(self.segments[first].start());
            end = end.max(self.segments[last - 1].end());
            self.segments.drain(first..last);
        }
        self.segments.insert(
            first,
            Interval::new(start, end).expect("normalized segment"),
        );
    }

    /// Removes every instant of `interval`, splitting a segment when the cut
    /// falls inside it. An empty interval changes nothing.
    ///
    /// ```
    /// use kaal::{Interval, Span, Timeline, Timestamp};
    ///
    /// let t = Timestamp::from_secs(0).unwrap();
    /// let mut timeline = Timeline::from(Interval::from_start(t, Span::hours(3)).unwrap());
    /// timeline.remove(Interval::from_start(t + Span::hours(1), Span::hours(1)).unwrap());
    /// assert_eq!(timeline.segment_count(), 2);
    /// ```
    pub fn remove(&mut self, interval: Interval) {
        if interval.is_empty() || self.segments.is_empty() {
            return;
        }
        let mut result = Vec::with_capacity(self.segments.len() + 1);
        for segment in self.segments.drain(..) {
            let Some(overlap) = segment.intersection(interval) else {
                result.push(segment);
                continue;
            };
            if segment.start() < overlap.start() {
                result.push(Interval::new(segment.start(), overlap.start()).expect("left piece"));
            }
            if overlap.end() < segment.end() {
                result.push(Interval::new(overlap.end(), segment.end()).expect("right piece"));
            }
        }
        self.segments = result;
    }

    /// Every instant covered by either timeline.
    ///
    /// A single linear merge of the two sorted segment lists.
    pub fn union(&self, other: &Timeline) -> Timeline {
        let (left, right) = (&self.segments, &other.segments);
        let mut segments = Vec::with_capacity(left.len() + right.len());
        let (mut i, mut j) = (0, 0);
        while i < left.len() || j < right.len() {
            let take_left =
                j == right.len() || (i < left.len() && left[i].start() <= right[j].start());
            let next = if take_left {
                i += 1;
                left[i - 1]
            } else {
                j += 1;
                right[j - 1]
            };
            push_merged(&mut segments, next);
        }
        Timeline { segments }
    }

    /// Every instant covered by both timelines.
    ///
    /// ```
    /// use kaal::{Interval, Span, Timeline, Timestamp};
    ///
    /// let t = Timestamp::from_secs(0).unwrap();
    /// let a = Timeline::from(Interval::from_start(t, Span::hours(2)).unwrap());
    /// let b = Timeline::from(Interval::from_start(t + Span::hours(1), Span::hours(2)).unwrap());
    /// assert_eq!(a.intersection(&b).duration(), Span::hours(1));
    /// ```
    pub fn intersection(&self, other: &Timeline) -> Timeline {
        let mut segments = Vec::new();
        let (mut left, mut right) = (0, 0);
        while left < self.segments.len() && right < other.segments.len() {
            let a = self.segments[left];
            let b = other.segments[right];
            if let Some(overlap) = a.intersection(b) {
                // Overlaps of different pairs are separated by a gap in one of
                // the inputs, so they never touch.
                segments.push(overlap);
            }
            if a.end() <= b.end() {
                left += 1;
            } else {
                right += 1;
            }
        }
        Timeline { segments }
    }

    /// The instants covered by this timeline but not by `other`.
    ///
    /// ```
    /// use kaal::{Interval, Span, Timeline, Timestamp};
    ///
    /// let t = Timestamp::from_secs(0).unwrap();
    /// let a = Timeline::from(Interval::from_start(t, Span::hours(2)).unwrap());
    /// let b = Timeline::from(Interval::from_start(t + Span::hours(1), Span::hours(2)).unwrap());
    /// assert_eq!(a.difference(&b).duration(), Span::hours(1));
    /// ```
    pub fn difference(&self, other: &Timeline) -> Timeline {
        let mut segments = Vec::new();
        let mut other_index = 0;
        for segment in &self.segments {
            let mut current = *segment;
            while other_index < other.segments.len()
                && other.segments[other_index].end() <= current.start()
            {
                other_index += 1;
            }
            let mut index = other_index;
            while index < other.segments.len() && other.segments[index].start() < current.end() {
                if let Some(overlap) = current.intersection(other.segments[index]) {
                    if current.start() < overlap.start() {
                        segments.push(
                            Interval::new(current.start(), overlap.start()).expect("left piece"),
                        );
                    }
                    if overlap.end() < current.end() {
                        current = Interval::new(overlap.end(), current.end()).expect("right piece");
                    } else {
                        current = Interval::empty(overlap.end());
                        break;
                    }
                }
                index += 1;
            }
            if !current.is_empty() {
                segments.push(current);
            }
        }
        Timeline { segments }
    }

    /// The uncovered intervals between segments, in ascending order.
    ///
    /// Only interior gaps are reported: a timeline that starts later than
    /// `Timestamp::MIN` has no gap before its first segment.
    pub fn gaps(&self) -> Gaps<'_> {
        Gaps {
            segments: &self.segments,
            index: 0,
        }
    }

    /// The smallest interval containing every covered instant.
    ///
    /// Gaps are included, so the result's duration can exceed
    /// [`duration`](Timeline::duration). `None` for an empty timeline.
    ///
    /// ```
    /// use kaal::{Interval, Span, Timeline, Timestamp};
    ///
    /// let t = Timestamp::from_secs(0).unwrap();
    /// let timeline = Timeline::from_intervals([
    ///     Interval::from_start(t, Span::hours(1)).unwrap(),
    ///     Interval::from_start(t + Span::hours(3), Span::hours(1)).unwrap(),
    /// ]);
    /// assert_eq!(
    ///     timeline.bounding_interval(),
    ///     Some(Interval::from_start(t, Span::hours(4)).unwrap())
    /// );
    /// ```
    pub fn bounding_interval(&self) -> Option<Interval> {
        Interval::new(self.start()?, self.end()?)
    }

    /// Every instant of either timeline but not both.
    ///
    /// ```
    /// use kaal::{Interval, Span, Timeline, Timestamp};
    ///
    /// let t = Timestamp::from_secs(0).unwrap();
    /// let a = Timeline::from(Interval::from_start(t, Span::hours(2)).unwrap());
    /// let b = Timeline::from(Interval::from_start(t + Span::hours(1), Span::hours(2)).unwrap());
    /// assert_eq!(a.symmetric_difference(&b).duration(), Span::hours(2));
    /// ```
    pub fn symmetric_difference(&self, other: &Timeline) -> Timeline {
        self.difference(other).union(&other.difference(self))
    }

    /// The instants inside `bounds` that this timeline does not cover.
    ///
    /// The result is always contained in `bounds`; an empty `bounds` gives an
    /// empty timeline. Use [`gaps`](Timeline::gaps) for the unbounded interior
    /// holes.
    ///
    /// ```
    /// use kaal::{Interval, Span, Timeline, Timestamp};
    ///
    /// let t = Timestamp::from_secs(0).unwrap();
    /// let timeline = Timeline::from(Interval::from_start(t, Span::hours(1)).unwrap());
    /// let bounds = Interval::from_start(t, Span::hours(3)).unwrap();
    /// assert_eq!(timeline.complement(bounds).duration(), Span::hours(2));
    /// ```
    pub fn complement(&self, bounds: Interval) -> Timeline {
        Timeline::from(bounds).difference(self)
    }

    /// Removes every instant.
    pub fn clear(&mut self) {
        self.segments.clear();
    }

    /// Builds a timeline whose segments are already canonical.
    ///
    /// The caller must guarantee that every segment is non-empty, sorted and
    /// separated from its neighbours (the previous end is strictly less than
    /// the next start). Used by serde after validating its input.
    #[cfg(feature = "serde")]
    pub(crate) fn from_canonical_segments(segments: Vec<Interval>) -> Timeline {
        Timeline { segments }
    }

    /// The same timeline moved by `span`; `None` when a segment leaves the
    /// supported range.
    ///
    /// ```
    /// use kaal::{Interval, Span, Timeline, Timestamp};
    ///
    /// let t = Timestamp::from_secs(10_800).unwrap();
    /// let timeline = Timeline::from(Interval::from_start(t, Span::hours(1)).unwrap());
    /// assert_eq!(
    ///     timeline.shift_by(Span::hours(-2)).unwrap().start(),
    ///     Some(Timestamp::from_secs(3_600).unwrap())
    /// );
    /// ```
    pub fn shift_by(&self, span: Span) -> Option<Timeline> {
        let mut result = Timeline::new();
        for segment in &self.segments {
            result.segments.push(segment.shift_by(span)?);
        }
        Some(result)
    }
}

impl fmt::Debug for Timeline {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.segments.iter()).finish()
    }
}

impl From<Interval> for Timeline {
    fn from(interval: Interval) -> Timeline {
        Timeline::from_interval(interval)
    }
}

impl FromIterator<Interval> for Timeline {
    /// Sorts the intervals and merges them in one pass, `O(n log n)`.
    fn from_iter<I>(intervals: I) -> Timeline
    where
        I: IntoIterator<Item = Interval>,
    {
        let mut all: Vec<Interval> = intervals
            .into_iter()
            .filter(|interval| !interval.is_empty())
            .collect();
        all.sort_unstable_by_key(|interval| interval.start());
        let mut segments = Vec::with_capacity(all.len());
        for interval in all {
            push_merged(&mut segments, interval);
        }
        Timeline { segments }
    }
}

impl Extend<Interval> for Timeline {
    /// Adds every interval with one linear merge, not one insertion each.
    fn extend<I>(&mut self, intervals: I)
    where
        I: IntoIterator<Item = Interval>,
    {
        let added: Timeline = intervals.into_iter().collect();
        if !added.is_empty() {
            *self = self.union(&added);
        }
    }
}

/// Appends `interval` to sorted `segments`, merging it into the last one when
/// they overlap or touch. `interval` must not start before the last start, and
/// an empty one is dropped.
fn push_merged(segments: &mut Vec<Interval>, interval: Interval) {
    if interval.is_empty() {
        return;
    }
    if let Some(last) = segments.last_mut() {
        if let Some(merged) = last.merge(interval) {
            *last = merged;
            return;
        }
    }
    segments.push(interval);
}

impl IntoIterator for Timeline {
    type Item = Interval;
    type IntoIter = crate::heap::vec::IntoIter<Interval>;

    fn into_iter(self) -> Self::IntoIter {
        self.segments.into_iter()
    }
}

impl<'a> IntoIterator for &'a Timeline {
    type Item = Interval;
    type IntoIter = core::iter::Copied<core::slice::Iter<'a, Interval>>;

    fn into_iter(self) -> Self::IntoIter {
        self.segments.iter().copied()
    }
}

/// The uncovered intervals between the segments of a [`Timeline`]; see
/// [`Timeline::gaps`].
#[derive(Clone, Debug)]
pub struct Gaps<'a> {
    segments: &'a [Interval],
    index: usize,
}

impl Iterator for Gaps<'_> {
    type Item = Interval;

    fn next(&mut self) -> Option<Interval> {
        let gap = Interval::new(
            self.segments.get(self.index)?.end(),
            self.segments.get(self.index + 1)?.start(),
        )
        .expect("normalized segments leave a gap");
        self.index += 1;
        Some(gap)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(secs: i64) -> Timestamp {
        Timestamp::from_secs(secs).unwrap()
    }

    fn iv(start: i64, end: i64) -> Interval {
        Interval::new(at(start), at(end)).unwrap()
    }

    fn covers(timeline: &Timeline, secs: i64) -> bool {
        timeline.contains(at(secs))
    }

    fn assert_normalized(timeline: &Timeline) {
        let segments: Vec<Interval> = timeline.segments().collect();
        for segment in &segments {
            assert!(!segment.is_empty(), "empty segment in {timeline:?}");
        }
        for pair in segments.windows(2) {
            assert!(
                pair[0].end() < pair[1].start(),
                "segments touch in {timeline:?}"
            );
        }
    }

    #[test]
    fn construction_and_queries() {
        let empty = Timeline::new();
        assert!(empty.is_empty());
        assert_eq!(empty.segment_count(), 0);
        assert_eq!(empty.start(), None);
        assert_eq!(empty.end(), None);
        assert_eq!(empty.duration(), Span::ZERO);
        assert_eq!(empty.gaps().count(), 0);
        assert!(!empty.contains(at(0)));

        let timeline = Timeline::from(iv(10, 20));
        assert!(!timeline.is_empty());
        assert_eq!(timeline.segment_count(), 1);
        assert_eq!(timeline.start(), Some(at(10)));
        assert_eq!(timeline.end(), Some(at(20)));
        assert_eq!(timeline.duration(), Span::seconds(10));
        assert!(timeline.contains(at(10)));
        assert!(timeline.contains(at(19)));
        assert!(!timeline.contains(at(20)));
        assert!(!timeline.contains(at(9)));

        assert_eq!(Timeline::from_interval(iv(5, 5)), empty);
        assert_eq!(Timeline::from_intervals(core::iter::empty()), empty);
    }

    #[test]
    fn insertion_merges_overlap_and_touch() {
        let mut timeline = Timeline::new();
        timeline.insert(iv(20, 30));
        timeline.insert(iv(10, 20));
        timeline.insert(iv(0, 5));
        assert_eq!(
            timeline.segments().collect::<Vec<_>>(),
            [iv(0, 5), iv(10, 30)]
        );

        timeline.insert(iv(4, 11));
        assert_eq!(timeline.segments().collect::<Vec<_>>(), [iv(0, 30)]);
        assert_normalized(&timeline);

        // Empty intervals change nothing.
        timeline.insert(Interval::empty(at(100)));
        assert_eq!(timeline.segment_count(), 1);
    }

    #[test]
    fn from_iter_normalizes_regardless_of_order() {
        let forward: Timeline = [iv(0, 2), iv(4, 6), iv(8, 10)].into_iter().collect();
        let backward: Timeline = [iv(8, 10), iv(4, 6), iv(0, 2)].into_iter().collect();
        let shuffled: Timeline = [iv(4, 6), iv(0, 2), iv(8, 10)].into_iter().collect();
        assert_eq!(forward, backward);
        assert_eq!(forward, shuffled);
        assert_normalized(&forward);
    }

    #[test]
    fn from_iter_handles_nested_duplicate_and_empty_input() {
        let timeline: Timeline = [
            iv(0, 10),
            iv(2, 3),
            iv(0, 10),
            Interval::empty(at(50)),
            iv(10, 12),
            iv(20, 21),
        ]
        .into_iter()
        .collect();
        assert_eq!(
            timeline.segments().collect::<Vec<_>>(),
            [iv(0, 12), iv(20, 21)]
        );

        let mut extended = timeline.clone();
        extended.extend([iv(12, 20), Interval::empty(at(-5))]);
        assert_eq!(extended, Timeline::from(iv(0, 21)));
        extended.extend(core::iter::empty());
        assert_eq!(extended, Timeline::from(iv(0, 21)));
    }

    #[test]
    fn removal_splits_and_trims() {
        let mut timeline = Timeline::from(iv(0, 10));
        timeline.remove(iv(3, 7));
        assert_eq!(
            timeline.segments().collect::<Vec<_>>(),
            [iv(0, 3), iv(7, 10)]
        );

        timeline.remove(iv(0, 1));
        assert_eq!(
            timeline.segments().collect::<Vec<_>>(),
            [iv(1, 3), iv(7, 10)]
        );

        timeline.remove(iv(9, 100));
        assert_eq!(
            timeline.segments().collect::<Vec<_>>(),
            [iv(1, 3), iv(7, 9)]
        );

        timeline.remove(iv(2, 8));
        assert_eq!(
            timeline.segments().collect::<Vec<_>>(),
            [iv(1, 2), iv(8, 9)]
        );

        // A removal that misses, or an empty range, changes nothing.
        let before = timeline.clone();
        timeline.remove(iv(3, 6));
        timeline.remove(Interval::empty(at(4)));
        assert_eq!(timeline, before);

        timeline.remove(iv(0, 100));
        assert!(timeline.is_empty());
        assert_normalized(&timeline);
    }

    #[test]
    fn set_operations_match_membership() {
        let a: Timeline = [iv(0, 5), iv(10, 20), iv(25, 30)].into_iter().collect();
        let b: Timeline = [iv(3, 12), iv(18, 27)].into_iter().collect();
        let union = a.union(&b);
        let intersection = a.intersection(&b);
        let difference = a.difference(&b);
        assert_normalized(&union);
        assert_normalized(&intersection);
        assert_normalized(&difference);
        assert_eq!(union, b.union(&a));
        assert_eq!(intersection, b.intersection(&a));
        assert_eq!(union.intersection(&b), b);
        assert_eq!(union.difference(&b), a.difference(&b));

        for secs in -2..35 {
            let in_a = covers(&a, secs);
            let in_b = covers(&b, secs);
            assert_eq!(covers(&union, secs), in_a || in_b, "union at {secs}");
            assert_eq!(
                covers(&intersection, secs),
                in_a && in_b,
                "intersection at {secs}"
            );
            assert_eq!(
                covers(&difference, secs),
                in_a && !in_b,
                "difference at {secs}"
            );
        }

        assert!(a.intersects(&b));
        assert!(!a.intersects(&Timeline::from(iv(31, 40))));
        assert!(!Timeline::new().intersects(&a));
    }

    #[test]
    fn gaps_and_duration_are_consistent() {
        let timeline: Timeline = [iv(0, 5), iv(10, 20), iv(25, 30)].into_iter().collect();
        let gaps: Vec<Interval> = timeline.gaps().collect();
        assert_eq!(gaps, [iv(5, 10), iv(20, 25)]);
        let covered: Span = timeline.segments().map(|segment| segment.duration()).sum();
        assert_eq!(timeline.duration(), covered);
        assert_eq!(timeline.duration(), Span::seconds(20));

        assert_eq!(Timeline::from(iv(0, 5)).gaps().count(), 0);
        assert_eq!(Timeline::new().gaps().count(), 0);
    }

    #[test]
    fn shifting_preserves_shape() {
        let timeline: Timeline = [iv(0, 5), iv(10, 20)].into_iter().collect();
        let moved = timeline.shift_by(Span::hours(1)).unwrap();
        assert_eq!(
            moved.segments().collect::<Vec<_>>(),
            [iv(3_600, 3_605), iv(3_610, 3_620)]
        );
        assert_eq!(moved.duration(), timeline.duration());
        assert_eq!(moved.shift_by(Span::hours(-1)).unwrap(), timeline);
        assert_eq!(
            Timeline::new().shift_by(Span::days(1)).unwrap(),
            Timeline::new()
        );
    }

    #[test]
    fn containment_subset_and_disjoint() {
        let a: Timeline = [iv(0, 10), iv(20, 30)].into_iter().collect();
        let b: Timeline = [iv(2, 4), iv(22, 24)].into_iter().collect();

        assert!(a.contains_interval(iv(0, 10)));
        assert!(a.contains_interval(iv(3, 9)));
        assert!(!a.contains_interval(iv(8, 12)));
        assert!(!a.contains_interval(iv(10, 20)));
        assert!(a.contains_interval(Interval::empty(at(20))));
        assert!(!a.contains_interval(Interval::empty(at(15))));

        assert!(a.is_superset(&b));
        assert!(b.is_subset(&a));
        assert!(!b.is_superset(&a));
        assert!(a.is_superset(&Timeline::new()));
        assert!(Timeline::new().is_subset(&a));
        assert!(!Timeline::new().is_superset(&a));

        assert!(a.is_disjoint(&Timeline::from(iv(10, 20))));
        assert!(!a.is_disjoint(&Timeline::from(iv(9, 11))));
        assert_eq!(a.bounding_interval(), Some(iv(0, 30)));
        assert_eq!(Timeline::new().bounding_interval(), None);
    }

    #[test]
    fn symmetric_difference_and_complement() {
        let a: Timeline = [iv(0, 10), iv(20, 30)].into_iter().collect();
        let b: Timeline = [iv(5, 25)].into_iter().collect();

        let xor = a.symmetric_difference(&b);
        assert_eq!(
            xor.segments().collect::<Vec<_>>(),
            [iv(0, 5), iv(10, 20), iv(25, 30)]
        );
        assert_eq!(xor, b.symmetric_difference(&a));
        assert_eq!(
            a.complement(iv(5, 25)).segments().collect::<Vec<_>>(),
            [iv(10, 20)]
        );
        assert_eq!(a.complement(iv(2, 3)), Timeline::new());
        assert_eq!(a.complement(iv(12, 18)), Timeline::from(iv(12, 18)));
        assert_eq!(
            a.complement(iv(0, 40)).segments().collect::<Vec<_>>(),
            [iv(10, 20), iv(30, 40)]
        );
        assert_eq!(a.complement(Interval::empty(at(15))), Timeline::new());
        assert!(a.complement(iv(0, 40)).is_disjoint(&a));
        assert_eq!(a.complement(iv(0, 40)).union(&a), Timeline::from(iv(0, 40)));
    }

    #[test]
    fn iteration_yields_each_segment_once() {
        let timeline: Timeline = [iv(0, 1), iv(2, 3)].into_iter().collect();
        let owned: Vec<Interval> = timeline.clone().into_iter().collect();
        let borrowed: Vec<Interval> = (&timeline).into_iter().collect();
        assert_eq!(owned, borrowed);
        assert_eq!(owned, timeline.segments().collect::<Vec<_>>());
    }

    /// Deterministic pseudo-random algebra check against a naive set.
    #[test]
    fn random_algebra_matches_a_naive_model() {
        let mut state = 0x2545_F491_4F6C_DD1Du64;
        let mut next = || {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 33) as i64
        };

        const LIMIT: i64 = 80;
        for _ in 0..150 {
            let mut a = Timeline::new();
            let mut b = Timeline::new();
            let mut in_a = [false; LIMIT as usize];
            let mut in_b = [false; LIMIT as usize];
            for timeline in [&mut a, &mut b] {
                for _ in 0..8 {
                    let start = next().rem_euclid(LIMIT - 1);
                    let end = (start + 1 + next().rem_euclid(12)).min(LIMIT);
                    timeline.insert(iv(start, end));
                }
            }
            for (secs, covered) in in_a.iter_mut().enumerate() {
                *covered = a.contains(at(secs as i64));
            }
            for (secs, covered) in in_b.iter_mut().enumerate() {
                *covered = b.contains(at(secs as i64));
            }

            let xor = a.symmetric_difference(&b);
            let complement = a.complement(iv(0, LIMIT));
            assert_normalized(&xor);
            assert_normalized(&complement);
            for secs in 0..LIMIT as usize {
                assert_eq!(covers(&xor, secs as i64), in_a[secs] ^ in_b[secs]);
                assert_eq!(covers(&complement, secs as i64), !in_a[secs]);
            }

            let expected_subset = in_a.iter().zip(&in_b).all(|(a, b)| !a || *b);
            let expected_disjoint = in_a.iter().zip(&in_b).all(|(a, b)| !(*a && *b));
            assert_eq!(a.is_subset(&b), expected_subset);
            assert_eq!(a.is_superset(&b), b.is_subset(&a));
            assert_eq!(a.is_disjoint(&b), expected_disjoint);

            match a.bounding_interval() {
                Some(bounds) => {
                    assert_eq!(bounds.start(), a.start().unwrap());
                    assert_eq!(bounds.end(), a.end().unwrap());
                    for segment in a.segments() {
                        assert!(bounds.contains_interval(segment));
                    }
                }
                None => assert!(a.is_empty()),
            }
        }
    }

    /// Deterministic pseudo-random coverage check against a naive set.
    #[test]
    fn random_edits_match_a_naive_model() {
        let mut state = 0x9E37_79B9_7F4A_7C15u64;
        let mut next = || {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 33) as i64
        };

        const LIMIT: i64 = 120;
        for _ in 0..200 {
            let mut model = [false; LIMIT as usize];
            let mut timeline = Timeline::new();
            for _ in 0..12 {
                let start = next().rem_euclid(LIMIT - 1);
                let end = start + 1 + next().rem_euclid(8);
                let end = end.min(LIMIT);
                timeline.insert(iv(start, end));
                for covered in &mut model[start as usize..end as usize] {
                    *covered = true;
                }
            }

            assert_normalized(&timeline);
            let covered = model.iter().filter(|covered| **covered).count();
            assert_eq!(timeline.duration(), Span::seconds(covered as i64));
            for secs in 0..LIMIT {
                assert_eq!(
                    covers(&timeline, secs),
                    model[secs as usize],
                    "insertion at {secs}: {timeline:?}"
                );
            }

            let start = next().rem_euclid(LIMIT - 1);
            let end = (start + 1 + next().rem_euclid(20)).min(LIMIT);
            timeline.remove(iv(start, end));
            for covered in &mut model[start as usize..end as usize] {
                *covered = false;
            }
            assert_normalized(&timeline);
            for secs in 0..LIMIT {
                assert_eq!(
                    covers(&timeline, secs),
                    model[secs as usize],
                    "removal at {secs}: {timeline:?}"
                );
            }
        }
    }
}
