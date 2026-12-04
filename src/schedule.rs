//! Recurrence schedules: instants repeated every fixed span, every whole
//! month, or on selected days of the week.
//!
//! A [`Schedule`] is a rule without a starting point. [`Schedule::starting_at`]
//! anchors it and returns an [`Occurrences`] iterator, which is unbounded unless
//! [`Occurrences::until`] sets an exclusive end.
//!
//! Calendar rules are read in UTC unless `Schedule::in_zone` wraps the schedule
//! in a `ZoneSchedule`, which reads them in a time zone instead and keeps a
//! local time of day across daylight-saving changes. Either way the anchor
//! supplies both the date and the time of day.
//!
//! # Limits
//!
//! A fixed cadence is at least [`Schedule::min_step`] (one second). A finer
//! step is refused at construction (and by the serde implementation), because
//! it can only ever be a runaway: a one-nanosecond cadence has a billion
//! occurrences per second. [`Schedule::timeline`] and
//! [`ZoneSchedule::timeline`] build a set in memory, so they also refuse a
//! window holding more than [`MAX_TIMELINE_OCCURRENCES`] occurrences and return
//! `None` instead of looping for a very long time. The lazy iterators
//! ([`Occurrences`], [`ZoneOccurrences`]) have no such cap; they do work only as
//! the caller pulls items.
//!
//! # Daylight-saving policy
//!
//! A [`ZoneSchedule`] keeps the anchor's local wall-clock time and resolves it
//! to an instant with one fixed rule, the same one RFC 5545 (iCalendar) uses
//! for recurrences:
//!
//! * A local time that happens **twice** (a fall-back fold, 01:30 on the night
//!   clocks go back) resolves to the **first** occurrence, the earlier instant.
//! * A local time that **never happens** (a spring-forward gap, 02:30 when
//!   clocks jump from 02:00 to 03:00) resolves using the offset in force just
//!   *before* the jump, so the occurrence lands the same elapsed time after
//!   the old reading: 02:30 becomes 03:30.
//!
//! A schedule must always produce an instant, so it never skips an occurrence
//! or reports ambiguity. That differs from the [`compat`](crate::compat) layer,
//! which mirrors chrono: there a gap gives `None` and a fold gives
//! `LocalResult::Ambiguous` with both candidates, and the caller decides. When
//! a gap pushes an occurrence onto a later local date (a zone that skips a whole
//! day, such as Pacific/Apia on 2011-12-30), the occurrence of the next local
//! day can resolve to the same instant; occurrences are strictly increasing,
//! so the repeat is dropped.
//!
//! ```
//! use kaal::{Schedule, Span, Timestamp};
//!
//! let start = Timestamp::parse_rfc3339("2024-01-31T09:00:00Z").unwrap();
//! let monthly: Vec<String> = Schedule::every_months(1)
//!     .unwrap()
//!     .starting_at(start)
//!     .take(3)
//!     .map(|t| t.to_string())
//!     .collect();
//! assert_eq!(
//!     monthly,
//!     [
//!         "2024-01-31T09:00:00Z",
//!         "2024-02-29T09:00:00Z",
//!         "2024-03-31T09:00:00Z"
//!     ]
//! );
//! ```

#[cfg(feature = "std")]
use crate::tz::TimeZoneData;
#[cfg(feature = "std")]
use crate::{Date, NaiveDateTime, Zoned};
use crate::{Interval, Offset, Span, Timeline, Timestamp, Weekday};
use core::fmt;

/// A recurrence rule; build one with [`Schedule::every`],
/// [`Schedule::every_months`], [`Schedule::on_weekdays`] or
/// [`Schedule::every_weekday`].
///
/// ```
/// use kaal::{Schedule, Span, Timestamp, Weekday};
///
/// let start = Timestamp::parse_rfc3339("2024-01-03T08:30:00Z").unwrap(); // Wednesday
/// let mon_wed = Schedule::on_weekdays([Weekday::Mon, Weekday::Wed]).unwrap();
/// let next: Vec<String> = mon_wed
///     .starting_at(start)
///     .take(4)
///     .map(|t| t.to_string())
///     .collect();
/// assert_eq!(
///     next,
///     [
///         "2024-01-03T08:30:00Z",
///         "2024-01-08T08:30:00Z",
///         "2024-01-10T08:30:00Z",
///         "2024-01-15T08:30:00Z"
///     ]
/// );
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Schedule {
    cadence: Cadence,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Cadence {
    /// A fixed-length step.
    Every(Span),
    /// A whole number of calendar months, counted from the anchor.
    Months(i64),
    /// Days of the week, as bits `0..=6` from Monday.
    Weekdays(u8),
}

/// Bits for Monday to Friday.
const WEEKDAYS_MON_TO_FRI: u8 = 0b0001_1111;

/// The most occurrences [`Schedule::timeline`] and [`ZoneSchedule::timeline`]
/// will materialise; a window with more gives `None`.
pub const MAX_TIMELINE_OCCURRENCES: usize = 100_000;

impl Schedule {
    /// The shortest fixed step a schedule accepts: one second.
    pub fn min_step() -> Span {
        Span::seconds(1)
    }

    /// Repeats every `step`; `None` for a step shorter than
    /// [`Schedule::min_step`] (one second), which includes zero and negative
    /// steps.
    ///
    /// The step is a fixed length, so a day across a daylight-saving change is
    /// 23 or 25 hours; [`Schedule::every_months`] is the calendar-following
    /// cadence.
    ///
    /// ```
    /// use kaal::{Schedule, Span, Timestamp};
    ///
    /// let start = Timestamp::from_secs(0).unwrap();
    /// let quarter_hours: Vec<_> = Schedule::every(Span::minutes(15))
    ///     .unwrap()
    ///     .starting_at(start)
    ///     .take(3)
    ///     .map(|t| t.as_secs())
    ///     .collect();
    /// assert_eq!(quarter_hours, [0, 900, 1800]);
    /// ```
    pub fn every(step: Span) -> Option<Schedule> {
        if step < Schedule::min_step() {
            return None;
        }
        Some(Schedule {
            cadence: Cadence::Every(step),
        })
    }

    /// Repeats every `months` whole months, counted from the anchor; `None` for
    /// a zero or negative count.
    ///
    /// The day of month comes from the anchor, clamped to the last day of a
    /// shorter month: a schedule anchored on 31 January yields 29 February and
    /// then 31 March.
    ///
    /// ```
    /// use kaal::{Schedule, Timestamp};
    ///
    /// let start = Timestamp::parse_rfc3339("2023-01-31T00:00:00Z").unwrap();
    /// let thirds: Vec<_> = Schedule::every_months(3)
    ///     .unwrap()
    ///     .starting_at(start)
    ///     .take(3)
    ///     .map(|t| t.to_string())
    ///     .collect();
    /// assert_eq!(
    ///     thirds,
    ///     ["2023-01-31T00:00:00Z", "2023-04-30T00:00:00Z", "2023-07-31T00:00:00Z"]
    /// );
    /// ```
    pub fn every_months(months: i64) -> Option<Schedule> {
        if months <= 0 {
            return None;
        }
        Some(Schedule {
            cadence: Cadence::Months(months),
        })
    }

    /// Repeats on the selected days of the week, at the anchor's time of day;
    /// `None` when `days` is empty.
    ///
    /// ```
    /// use kaal::{Schedule, Timestamp, Weekday};
    ///
    /// let saturday = Timestamp::parse_rfc3339("2024-01-06T08:30:00Z").unwrap();
    /// let weekend: Vec<_> = Schedule::on_weekdays([Weekday::Sat, Weekday::Sun])
    ///     .unwrap()
    ///     .starting_at(saturday)
    ///     .take(3)
    ///     .map(|t| t.to_string())
    ///     .collect();
    /// assert_eq!(
    ///     weekend,
    ///     ["2024-01-06T08:30:00Z", "2024-01-07T08:30:00Z", "2024-01-13T08:30:00Z"]
    /// );
    /// ```
    pub fn on_weekdays<I>(days: I) -> Option<Schedule>
    where
        I: IntoIterator<Item = Weekday>,
    {
        let mut mask = 0u8;
        for day in days {
            mask |= 1 << day.num_days_from_monday();
        }
        if mask == 0 {
            return None;
        }
        Some(Schedule {
            cadence: Cadence::Weekdays(mask),
        })
    }

    /// Repeats on Monday to Friday, at the anchor's time of day.
    ///
    /// ```
    /// use kaal::{Schedule, Timestamp};
    ///
    /// let saturday = Timestamp::parse_rfc3339("2024-01-06T08:30:00Z").unwrap();
    /// let mut weekdays = Schedule::every_weekday().starting_at(saturday);
    /// assert_eq!(weekdays.next().unwrap().to_string(), "2024-01-08T08:30:00Z");
    /// ```
    pub fn every_weekday() -> Schedule {
        Schedule {
            cadence: Cadence::Weekdays(WEEKDAYS_MON_TO_FRI),
        }
    }

    /// The occurrences of the schedule from `start`, inclusive, without an end.
    ///
    /// The anchor fixes the time of day for weekday schedules and the day of
    /// month for monthly ones. Every iterator ends when the next occurrence
    /// would leave the supported range.
    ///
    /// ```
    /// use kaal::{Schedule, Span, Timestamp};
    ///
    /// let start = Timestamp::parse_rfc3339("2024-06-01T12:00:00Z").unwrap();
    /// let end = Timestamp::parse_rfc3339("2024-06-02T00:00:00Z").unwrap();
    /// let today = Schedule::every(Span::hours(6))
    ///     .unwrap()
    ///     .starting_at(start)
    ///     .until(end);
    /// assert_eq!(today.count(), 2); // 12:00 and 18:00, not 00:00 tomorrow
    /// ```
    pub fn starting_at(self, start: Timestamp) -> Occurrences {
        let (next, done) = match self.cadence {
            Cadence::Weekdays(mask) => match align_weekday(start, mask) {
                Some(at) => (at, false),
                None => (start, true),
            },
            _ => (start, false),
        };
        Occurrences {
            schedule: self,
            start,
            next,
            index: 0,
            limit: None,
            done,
        }
    }

    /// Materializes occurrences in `start..end` as a [`Timeline`], each
    /// occupying `slot` from its instant and clipped to `end`.
    ///
    /// Overlapping or touching slots merge, exactly as when inserting into a
    /// timeline directly. The result is always contained in `start..end`, and
    /// an empty or reversed range gives an empty timeline. Returns `None` for a
    /// zero or negative `slot`, since a timeline cannot represent a bare
    /// instant, and for a window holding more than
    /// [`MAX_TIMELINE_OCCURRENCES`] occurrences, so a fine cadence over a long
    /// window fails fast instead of running for a very long time.
    ///
    /// ```
    /// use kaal::{Schedule, Span, Timestamp};
    ///
    /// let start = Timestamp::parse_rfc3339("2024-01-01T00:00:00Z").unwrap();
    /// let end = Timestamp::parse_rfc3339("2024-01-01T04:00:00Z").unwrap();
    /// let slots = Schedule::every(Span::hours(1))
    ///     .unwrap()
    ///     .timeline(start, end, Span::minutes(30))
    ///     .unwrap();
    /// assert_eq!(slots.segment_count(), 4);
    /// assert_eq!(slots.duration(), Span::hours(2));
    /// ```
    pub fn timeline(self, start: Timestamp, end: Timestamp, slot: Span) -> Option<Timeline> {
        if slot.is_negative() || slot.is_zero() {
            return None;
        }
        let mut timeline = Timeline::new();
        if start >= end {
            return Some(timeline);
        }
        for (count, at) in self.starting_at(start).until(end).enumerate() {
            if count >= MAX_TIMELINE_OCCURRENCES {
                return None;
            }
            let slot_end = at
                .checked_add(slot)
                .map_or(end, |slot_end| slot_end.min(end));
            timeline
                .insert(Interval::new(at, slot_end).expect("slot starts before the window end"));
        }
        Some(timeline)
    }

    /// The cadence, for the serde implementation.
    #[cfg(feature = "serde")]
    pub(crate) fn cadence(self) -> Cadence {
        self.cadence
    }
}

impl fmt::Debug for Schedule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.cadence {
            Cadence::Every(step) => write!(f, "Schedule::every({step})"),
            Cadence::Months(months) => write!(f, "Schedule::every_months({months})"),
            Cadence::Weekdays(mask) => {
                f.write_str("Schedule::on_weekdays([")?;
                let mut first = true;
                for day in [
                    Weekday::Mon,
                    Weekday::Tue,
                    Weekday::Wed,
                    Weekday::Thu,
                    Weekday::Fri,
                    Weekday::Sat,
                    Weekday::Sun,
                ] {
                    if mask & (1 << day.num_days_from_monday()) != 0 {
                        if !first {
                            f.write_str(", ")?;
                        }
                        write!(f, "{day}")?;
                        first = false;
                    }
                }
                f.write_str("])")
            }
        }
    }
}

/// The instants of a [`Schedule`] from an anchor; see [`Schedule::starting_at`].
#[derive(Clone, Debug)]
pub struct Occurrences {
    schedule: Schedule,
    start: Timestamp,
    next: Timestamp,
    index: i64,
    limit: Option<Timestamp>,
    done: bool,
}

impl Occurrences {
    /// Ends the iterator before `end`, matching a half-open interval.
    ///
    /// ```
    /// use kaal::{Schedule, Span, Timestamp};
    ///
    /// let start = Timestamp::from_secs(0).unwrap();
    /// let end = Timestamp::from_secs(3600).unwrap();
    /// let hourly = Schedule::every(Span::hours(1)).unwrap().starting_at(start);
    /// assert_eq!(hourly.until(end).count(), 1);
    /// ```
    pub fn until(mut self, end: Timestamp) -> Occurrences {
        self.limit = Some(end);
        self
    }
}

impl Iterator for Occurrences {
    type Item = Timestamp;

    fn next(&mut self) -> Option<Timestamp> {
        if self.done {
            return None;
        }
        let current = match self.schedule.cadence {
            Cadence::Every(step) => {
                let current = self.next;
                match current.checked_add(step) {
                    Some(next) => self.next = next,
                    None => self.done = true,
                }
                current
            }
            Cadence::Months(months) => {
                let offset = match months.checked_mul(self.index) {
                    Some(offset) => offset,
                    None => {
                        self.done = true;
                        return None;
                    }
                };
                match self.start.checked_add_months(offset) {
                    Some(current) => {
                        self.index += 1;
                        current
                    }
                    None => {
                        self.done = true;
                        return None;
                    }
                }
            }
            Cadence::Weekdays(mask) => {
                let current = self.next;
                match current
                    .checked_add(Span::days(1))
                    .and_then(|at| align_weekday(at, mask))
                {
                    Some(next) => self.next = next,
                    None => self.done = true,
                }
                current
            }
        };
        if let Some(limit) = self.limit {
            if current >= limit {
                self.done = true;
                return None;
            }
        }
        Some(current)
    }
}

/// A [`Schedule`] whose calendar rules are read in a time zone; build one with
/// [`Schedule::in_zone`].
///
/// Fixed spans still count elapsed time, so the zone only decides the offsets
/// attached to those occurrences. Weekday and monthly schedules keep the
/// anchor's local time of day, so 09:00 stays 09:00 across a daylight-saving
/// change and only the offset moves.
///
/// Local times are resolved with two fixed policies. An hour that repeats when
/// clocks go back resolves to the earlier instant. An hour skipped when clocks
/// go forward resolves with the offset from just before the jump, which places
/// the occurrence at the same elapsed distance after the old local reading (a
/// 02:30 that never occurs happens instead at 03:30).
///
/// ```
/// use kaal::tz::TimeZoneData;
/// use kaal::{Date, NaiveDateTime, Schedule, Time};
///
/// let zone = TimeZoneData::from_posix("CET-1CEST,M3.5.0,M10.5.0/3").unwrap();
/// let start = NaiveDateTime::new(
///     Date::from_ymd(2024, 3, 29).unwrap(), // the Friday before the switch
///     Time::from_hms_nano(9, 0, 0, 0).unwrap(),
/// );
/// let next: Vec<String> = Schedule::every_weekday()
///     .in_zone(zone)
///     .starting_at(start)
///     .take(2)
///     .map(|z| z.to_rfc3339())
///     .collect();
/// assert_eq!(
///     next,
///     ["2024-03-29T09:00:00+01:00", "2024-04-01T09:00:00+02:00"]
/// );
/// ```
#[cfg(feature = "std")]
#[derive(Clone)]
pub struct ZoneSchedule {
    schedule: Schedule,
    zone: TimeZoneData,
}

#[cfg(feature = "std")]
impl Schedule {
    /// Reads this schedule's calendar rules in `zone` instead of UTC; see
    /// [`ZoneSchedule`].
    ///
    /// ```
    /// use kaal::tz::TimeZoneData;
    /// use kaal::{Schedule, Span};
    ///
    /// let utc = Schedule::every(Span::hours(1)).unwrap();
    /// let berlin = utc.in_zone(TimeZoneData::from_posix("CET-1CEST,M3.5.0,M10.5.0/3").unwrap());
    /// assert_eq!(*berlin.zone(), TimeZoneData::from_posix("CET-1CEST,M3.5.0,M10.5.0/3").unwrap());
    /// ```
    pub fn in_zone(self, zone: TimeZoneData) -> ZoneSchedule {
        ZoneSchedule {
            schedule: self,
            zone,
        }
    }
}

#[cfg(feature = "std")]
impl ZoneSchedule {
    /// The zone the rules are read in.
    pub fn zone(&self) -> &TimeZoneData {
        &self.zone
    }

    /// The plain schedule, for the serde implementation.
    #[cfg(feature = "serde")]
    pub(crate) fn schedule(&self) -> Schedule {
        self.schedule
    }

    /// The occurrences from the local wall-clock anchor `start`, inclusive.
    ///
    /// The anchor supplies the local time of day for weekday and monthly
    /// schedules, and the day of month for monthly ones. The iterator ends when
    /// the next occurrence would leave the supported range.
    ///
    /// ```
    /// use kaal::tz::TimeZoneData;
    /// use kaal::{Date, NaiveDateTime, Schedule, Time};
    ///
    /// let zone = TimeZoneData::from_posix("CET-1CEST,M3.5.0,M10.5.0/3").unwrap();
    /// let start = NaiveDateTime::new(
    ///     Date::from_ymd(2024, 10, 20).unwrap(), // a Sunday before the switch
    ///     Time::from_hms_nano(2, 30, 0, 0).unwrap(),
    /// );
    /// let next: Vec<String> = Schedule::on_weekdays([kaal::Weekday::Sun])
    ///     .unwrap()
    ///     .in_zone(zone)
    ///     .starting_at(start)
    ///     .take(2)
    ///     .map(|z| z.to_rfc3339())
    ///     .collect();
    /// assert_eq!(
    ///     next,
    ///     ["2024-10-20T02:30:00+02:00", "2024-10-27T02:30:00+02:00"]
    /// );
    /// ```
    pub fn starting_at(self, start: NaiveDateTime) -> ZoneOccurrences {
        let ZoneSchedule { schedule, zone } = self;
        let mut done = false;
        let mut next_instant = Timestamp::MIN;
        let mut next_date = start.date();
        match schedule.cadence {
            Cadence::Every(_) => match resolve_local(&zone, start) {
                Some(instant) => next_instant = instant,
                None => done = true,
            },
            Cadence::Weekdays(mask) => match align_local_date(start.date(), mask) {
                Some(date) => next_date = date,
                None => done = true,
            },
            Cadence::Months(_) => {}
        }
        ZoneOccurrences {
            schedule,
            zone,
            anchor: start,
            next_instant,
            next_date,
            index: 0,
            limit: None,
            last: None,
            done,
        }
    }

    /// Materializes occurrences before `end` as a [`Timeline`], each taking
    /// `slot` of elapsed time and clipped to `end`.
    ///
    /// `start` is the local wall-clock anchor, as in
    /// [`ZoneSchedule::starting_at`], while `end` is an exclusive instant, as
    /// in [`ZoneOccurrences::until`]. Slots are fixed elapsed spans, so across
    /// a daylight-saving change their local end may shift even though their
    /// length does not. Overlapping or touching slots merge.
    ///
    /// Returns `None` for a zero or negative `slot`, and for a window holding
    /// more than [`MAX_TIMELINE_OCCURRENCES`] occurrences; an empty window or a
    /// period with no occurrences gives an empty timeline.
    ///
    /// ```
    /// use kaal::tz::TimeZoneData;
    /// use kaal::{Date, NaiveDateTime, Schedule, Span, Time, Timestamp};
    ///
    /// let zone = TimeZoneData::from_posix("CET-1CEST,M3.5.0,M10.5.0/3").unwrap();
    /// let start = NaiveDateTime::new(
    ///     Date::from_ymd(2024, 3, 29).unwrap(),
    ///     Time::from_hms_nano(9, 0, 0, 0).unwrap(),
    /// );
    /// let end = Timestamp::parse_rfc3339("2024-04-01T20:00:00Z").unwrap();
    /// let day = Span::hours(8);
    /// let work = Schedule::every_weekday()
    ///     .in_zone(zone)
    ///     .timeline(start, end, day)
    ///     .unwrap();
    /// assert_eq!(work.segment_count(), 2); // Friday and Monday
    /// assert_eq!(work.duration(), Span::hours(16));
    /// ```
    pub fn timeline(self, start: NaiveDateTime, end: Timestamp, slot: Span) -> Option<Timeline> {
        if slot.is_negative() || slot.is_zero() {
            return None;
        }
        let mut timeline = Timeline::new();
        for (count, at) in self.starting_at(start).until(end).enumerate() {
            if count >= MAX_TIMELINE_OCCURRENCES {
                return None;
            }
            let slot_start = at.timestamp();
            let slot_end = slot_start
                .checked_add(slot)
                .map_or(end, |slot_end| slot_end.min(end));
            timeline.insert(
                Interval::new(slot_start, slot_end).expect("slot starts before the window end"),
            );
        }
        Some(timeline)
    }
}

#[cfg(feature = "std")]
impl fmt::Debug for ZoneSchedule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} in zone", self.schedule)
    }
}

/// The instants of a [`ZoneSchedule`] from a local anchor; see
/// [`ZoneSchedule::starting_at`].
#[cfg(feature = "std")]
#[derive(Clone)]
pub struct ZoneOccurrences {
    schedule: Schedule,
    zone: TimeZoneData,
    anchor: NaiveDateTime,
    next_instant: Timestamp,
    next_date: Date,
    index: i64,
    limit: Option<Timestamp>,
    /// The last instant produced, so occurrences stay strictly increasing.
    last: Option<Timestamp>,
    done: bool,
}

#[cfg(feature = "std")]
impl ZoneOccurrences {
    /// Ends the iterator before `end`, matching a half-open interval.
    ///
    /// ```
    /// use kaal::tz::TimeZoneData;
    /// use kaal::{Date, NaiveDateTime, Schedule, Time};
    ///
    /// let zone = TimeZoneData::from_posix("CET-1CEST,M3.5.0,M10.5.0/3").unwrap();
    /// let start = NaiveDateTime::new(
    ///     Date::from_ymd(2024, 3, 29).unwrap(),
    ///     Time::from_hms_nano(9, 0, 0, 0).unwrap(),
    /// );
    /// let end = kaal::Timestamp::parse_rfc3339("2024-04-01T00:00:00Z").unwrap();
    /// let count = Schedule::every_weekday()
    ///     .in_zone(zone)
    ///     .starting_at(start)
    ///     .until(end)
    ///     .count();
    /// assert_eq!(count, 1); // Friday only; Monday is past the end
    /// ```
    pub fn until(mut self, end: Timestamp) -> ZoneOccurrences {
        self.limit = Some(end);
        self
    }
}

#[cfg(feature = "std")]
impl ZoneOccurrences {
    /// The next candidate instant of the cadence, which may repeat the
    /// previous one when a daylight-saving gap folds two local days together.
    fn advance(&mut self) -> Option<Timestamp> {
        if self.done {
            return None;
        }
        let instant = match self.schedule.cadence {
            Cadence::Every(step) => {
                let current = self.next_instant;
                match current.checked_add(step) {
                    Some(next) => self.next_instant = next,
                    None => self.done = true,
                }
                current
            }
            Cadence::Months(months) => {
                let offset = match months.checked_mul(self.index) {
                    Some(offset) => offset,
                    None => {
                        self.done = true;
                        return None;
                    }
                };
                match self.anchor.checked_add_months(offset) {
                    Some(local) => match resolve_local(&self.zone, local) {
                        Some(instant) => {
                            self.index += 1;
                            instant
                        }
                        None => {
                            self.done = true;
                            return None;
                        }
                    },
                    None => {
                        self.done = true;
                        return None;
                    }
                }
            }
            Cadence::Weekdays(mask) => {
                let local = NaiveDateTime::new(self.next_date, self.anchor.time());
                let instant = match resolve_local(&self.zone, local) {
                    Some(instant) => instant,
                    None => {
                        self.done = true;
                        return None;
                    }
                };
                let mut date = self.next_date;
                loop {
                    match date.checked_add_days(1) {
                        Some(next) => {
                            date = next;
                            if mask & (1 << date.weekday().num_days_from_monday()) != 0 {
                                break;
                            }
                        }
                        None => {
                            self.done = true;
                            break;
                        }
                    }
                }
                self.next_date = date;
                instant
            }
        };
        Some(instant)
    }
}

#[cfg(feature = "std")]
impl Iterator for ZoneOccurrences {
    type Item = Zoned;

    fn next(&mut self) -> Option<Zoned> {
        loop {
            let instant = self.advance()?;
            if self.last.is_some_and(|last| instant <= last) {
                // A gap pushed an earlier local day onto this instant already.
                // Every candidate advances the cadence, so this terminates.
                if self.done {
                    return None;
                }
                continue;
            }
            if self.limit.is_some_and(|limit| instant >= limit) {
                self.done = true;
                return None;
            }
            self.last = Some(instant);
            return Some(Zoned::new(instant, self.zone.offset_at(instant)));
        }
    }
}

#[cfg(feature = "std")]
impl fmt::Debug for ZoneOccurrences {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ZoneOccurrences")
            .field("schedule", &self.schedule)
            .field("anchor", &self.anchor)
            .field("limit", &self.limit)
            .finish_non_exhaustive()
    }
}

/// The first date at or after `date` on a day in `mask`, if any fits the range.
#[cfg(feature = "std")]
fn align_local_date(mut date: Date, mask: u8) -> Option<Date> {
    for _ in 0..7 {
        if mask & (1 << date.weekday().num_days_from_monday()) != 0 {
            return Some(date);
        }
        date = date.checked_add_days(1)?;
    }
    None
}

/// The instant matching the local wall-clock reading `local` in `zone`.
///
/// A repeated reading takes the earlier instant. A skipped reading (a
/// daylight-saving gap) uses the offset from before the jump, which shifts it
/// forward by the size of the gap.
#[cfg(feature = "std")]
fn resolve_local(zone: &TimeZoneData, local: NaiveDateTime) -> Option<Timestamp> {
    let secs = local
        .date()
        .days_since_epoch()
        .checked_mul(86_400)?
        .checked_add(local.time().secs_of_day() as i64)?;
    let offset = match zone.offsets_for_local(secs) {
        (Some(first), _) => first.as_secs(),
        (_, Some(second)) => second.as_secs(),
        (None, None) => offset_before_gap(zone, secs)?,
    };
    let total = (secs as i128 - offset as i128) * 1_000_000_000 + local.time().nanosecond() as i128;
    Timestamp::from_total_nanos(total)
}

/// The offset in force just before the transition that creates the local gap
/// around `local_secs`.
#[cfg(feature = "std")]
fn offset_before_gap(zone: &TimeZoneData, local_secs: i64) -> Option<i32> {
    let mut lo = local_secs.checked_sub(2 * 86_400)?;
    let mut hi = local_secs.checked_add(2 * 86_400)?;
    let first = zone.offset_at(Timestamp::from_secs(lo)?).as_secs();
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if zone.offset_at(Timestamp::from_secs(mid)?).as_secs() == first {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    Some(
        zone.offset_at(Timestamp::from_secs(lo.checked_sub(1)?)?)
            .as_secs(),
    )
}

/// The first instant at or after `at` on a day in `mask`, if any fits the range.
fn align_weekday(mut at: Timestamp, mask: u8) -> Option<Timestamp> {
    for _ in 0..7 {
        if mask & weekday_bit(at) != 0 {
            return Some(at);
        }
        at = at.checked_add(Span::days(1))?;
    }
    None
}

fn weekday_bit(at: Timestamp) -> u8 {
    1 << at
        .to_zoned(Offset::UTC)
        .date()
        .weekday()
        .num_days_from_monday()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ts(s: &str) -> Timestamp {
        Timestamp::parse_rfc3339(s).unwrap()
    }

    fn strings(iter: impl Iterator<Item = Timestamp>, n: usize) -> Vec<String> {
        iter.take(n).map(|t| t.to_string()).collect()
    }

    #[test]
    fn fixed_cadence() {
        let schedule = Schedule::every(Span::minutes(15)).unwrap();
        let got = strings(schedule.starting_at(ts("2024-01-01T00:00:00Z")), 3);
        assert_eq!(
            got,
            [
                "2024-01-01T00:00:00Z",
                "2024-01-01T00:15:00Z",
                "2024-01-01T00:30:00Z"
            ]
        );
        assert_eq!(Schedule::every(Span::ZERO), None);
        assert_eq!(Schedule::every(Span::seconds(-1)), None);
    }

    #[test]
    fn steps_below_the_minimum_are_refused() {
        assert_eq!(Schedule::min_step(), Span::seconds(1));
        assert!(Schedule::every(Span::seconds(1)).is_some());
        assert_eq!(Schedule::every(Span::nanoseconds(1)), None);
        assert_eq!(Schedule::every(Span::milliseconds(999)), None);
        assert_eq!(Schedule::every(Span::MIN), None);
        assert!(Schedule::every(Span::MAX).is_some());
    }

    #[test]
    fn timeline_materialisation_is_capped() {
        let schedule = Schedule::every(Span::seconds(1)).unwrap();
        let start = Timestamp::from_secs(0).unwrap();
        let limit = MAX_TIMELINE_OCCURRENCES as i64;
        // Exactly the cap is allowed; one more occurrence is refused.
        let end = Timestamp::from_secs(limit).unwrap();
        assert!(schedule.timeline(start, end, Span::seconds(1)).is_some());
        let end = Timestamp::from_secs(limit + 1).unwrap();
        assert!(schedule.timeline(start, end, Span::seconds(1)).is_none());
        // A huge window returns promptly instead of looping.
        assert!(
            schedule
                .timeline(Timestamp::MIN, Timestamp::MAX, Span::seconds(1))
                .is_none()
        );
    }

    #[test]
    fn extreme_instants_end_the_iteration() {
        let schedule = Schedule::every(Span::hours(1)).unwrap();
        let last = schedule.starting_at(Timestamp::MAX).count();
        assert_eq!(last, 1);
        let monthly = Schedule::every_months(1).unwrap();
        assert!(monthly.starting_at(Timestamp::MAX).count() <= 1);
    }

    #[test]
    fn monthly_follows_the_anchor_day() {
        let schedule = Schedule::every_months(1).unwrap();
        let got = strings(schedule.starting_at(ts("2024-01-31T09:00:00Z")), 4);
        assert_eq!(
            got,
            [
                "2024-01-31T09:00:00Z",
                "2024-02-29T09:00:00Z",
                "2024-03-31T09:00:00Z",
                "2024-04-30T09:00:00Z"
            ]
        );
        assert_eq!(Schedule::every_months(0), None);
        assert_eq!(Schedule::every_months(-3), None);
    }

    #[test]
    fn monthly_quarters() {
        let schedule = Schedule::every_months(3).unwrap();
        let got = strings(schedule.starting_at(ts("2023-01-31T00:00:00Z")), 3);
        assert_eq!(
            got,
            [
                "2023-01-31T00:00:00Z",
                "2023-04-30T00:00:00Z",
                "2023-07-31T00:00:00Z"
            ]
        );
    }

    #[test]
    fn weekday_sets() {
        // 2024-01-06 is a Saturday.
        let saturday = ts("2024-01-06T08:30:00Z");
        let weekdays = Schedule::every_weekday().starting_at(saturday);
        assert_eq!(
            strings(weekdays, 6),
            [
                "2024-01-08T08:30:00Z",
                "2024-01-09T08:30:00Z",
                "2024-01-10T08:30:00Z",
                "2024-01-11T08:30:00Z",
                "2024-01-12T08:30:00Z",
                "2024-01-15T08:30:00Z"
            ]
        );

        let mon_wed = Schedule::on_weekdays([Weekday::Mon, Weekday::Wed]).unwrap();
        assert_eq!(
            strings(mon_wed.starting_at(saturday), 3),
            [
                "2024-01-08T08:30:00Z",
                "2024-01-10T08:30:00Z",
                "2024-01-15T08:30:00Z"
            ]
        );

        let sunday = Schedule::on_weekdays([Weekday::Sun]).unwrap();
        assert_eq!(
            strings(sunday.starting_at(saturday), 2),
            ["2024-01-07T08:30:00Z", "2024-01-14T08:30:00Z"]
        );

        assert_eq!(Schedule::on_weekdays([]), None);
    }

    #[test]
    fn weekday_anchor_inside_the_set_is_the_first_occurrence() {
        let wednesday = ts("2024-01-03T12:00:00Z");
        let mon_wed = Schedule::on_weekdays([Weekday::Mon, Weekday::Wed]).unwrap();
        assert_eq!(
            strings(mon_wed.starting_at(wednesday), 2),
            ["2024-01-03T12:00:00Z", "2024-01-08T12:00:00Z"]
        );
    }

    #[test]
    fn until_is_exclusive() {
        let start = ts("2024-06-01T00:00:00Z");
        let end = ts("2024-06-01T01:00:00Z");
        let schedule = Schedule::every(Span::minutes(20)).unwrap();
        let count = schedule.starting_at(start).until(end).count();
        assert_eq!(count, 3); // 00:00, 00:20, 00:40
        assert_eq!(
            schedule.starting_at(start).until(start).count(),
            0,
            "an empty range has no occurrences"
        );
    }

    #[test]
    fn timeline_materializes_and_clips_slots() {
        let start = ts("2024-01-01T00:00:00Z");
        let end = ts("2024-01-01T04:00:00Z");
        let timeline = Schedule::every(Span::hours(1))
            .unwrap()
            .timeline(start, end, Span::minutes(30))
            .unwrap();
        assert_eq!(timeline.segment_count(), 4);
        assert_eq!(timeline.duration(), Span::hours(2));
        assert_eq!(timeline.start(), Some(start));
        assert_eq!(
            timeline.end(),
            Some(start + Span::hours(3) + Span::minutes(30))
        );
        assert!(timeline.is_subset(&Timeline::from(Interval::new(start, end).unwrap())));
    }

    #[test]
    fn timeline_slots_merge_and_clip() {
        let start = ts("2024-01-01T00:00:00Z");
        let end = start + Span::hours(1);
        let merged = Schedule::every(Span::minutes(15))
            .unwrap()
            .timeline(start, end, Span::minutes(20))
            .unwrap();
        assert_eq!(merged.segment_count(), 1);
        assert_eq!(merged.duration(), Span::hours(1));

        let clipped = Schedule::every(Span::hours(1))
            .unwrap()
            .timeline(start, start + Span::minutes(45), Span::hours(1))
            .unwrap();
        assert_eq!(clipped.segment_count(), 1);
        assert_eq!(clipped.duration(), Span::minutes(45));
    }

    #[test]
    fn timeline_rejects_point_slots_and_handles_empty_ranges() {
        let start = ts("2024-01-01T00:00:00Z");
        let hourly = Schedule::every(Span::hours(1)).unwrap();
        assert_eq!(
            hourly.timeline(start, start + Span::hours(1), Span::ZERO),
            None
        );
        assert_eq!(
            hourly.timeline(start, start + Span::hours(1), Span::seconds(-1)),
            None
        );

        let empty = hourly.timeline(start, start, Span::minutes(1)).unwrap();
        assert!(empty.is_empty());
        let reversed = hourly
            .timeline(start + Span::hours(1), start, Span::minutes(1))
            .unwrap();
        assert!(reversed.is_empty());

        // Saturday to Sunday has no weekday occurrence.
        let saturday = ts("2024-01-06T08:30:00Z");
        let sunday = ts("2024-01-07T00:00:00Z");
        let quiet = Schedule::every_weekday()
            .timeline(saturday, sunday, Span::hours(1))
            .unwrap();
        assert!(quiet.is_empty());
    }

    #[test]
    fn iterators_end_at_the_range_edge() {
        let schedule = Schedule::every(Span::days(1)).unwrap();
        let tail: Vec<_> = schedule.starting_at(Timestamp::MAX).collect();
        assert_eq!(tail, [Timestamp::MAX]);

        let monthly = Schedule::every_months(1).unwrap();
        let tail: Vec<_> = monthly.starting_at(Timestamp::MAX).collect();
        assert_eq!(tail, [Timestamp::MAX]);

        let weekdays = Schedule::every_weekday();
        assert!(weekdays.starting_at(Timestamp::MAX).count() <= 1);
    }

    #[test]
    fn month_cadence_keeps_the_time_of_day() {
        let schedule = Schedule::every_months(1).unwrap();
        let got: Vec<_> = schedule
            .starting_at(ts("2024-02-29T23:59:59.5Z"))
            .take(2)
            .map(|t| t.subsec_nanos())
            .collect();
        assert_eq!(got, [500_000_000, 500_000_000]);
    }

    #[cfg(feature = "std")]
    mod zone {
        use super::*;
        use crate::Time;

        fn cet() -> TimeZoneData {
            TimeZoneData::from_posix("CET-1CEST,M3.5.0,M10.5.0/3").unwrap()
        }

        fn local(y: i32, m: u32, d: u32, h: u32, mi: u32) -> NaiveDateTime {
            NaiveDateTime::new(
                Date::from_ymd(y, m, d).unwrap(),
                Time::from_hms_nano(h, mi, 0, 0).unwrap(),
            )
        }

        fn strings(iter: ZoneOccurrences, n: usize) -> Vec<String> {
            iter.take(n).map(|z| z.to_rfc3339()).collect()
        }

        #[test]
        fn local_time_survives_spring_forward() {
            // 2024-03-31 02:00 CET becomes 03:00 CEST.
            let got = strings(
                Schedule::every_weekday()
                    .in_zone(cet())
                    .starting_at(local(2024, 3, 29, 9, 0)),
                3,
            );
            assert_eq!(
                got,
                [
                    "2024-03-29T09:00:00+01:00",
                    "2024-04-01T09:00:00+02:00",
                    "2024-04-02T09:00:00+02:00"
                ]
            );
        }

        #[test]
        fn local_time_survives_fall_back() {
            // 2024-10-27 03:00 CEST becomes 02:00 CET, a 25-hour day.
            let sundays: Vec<Zoned> = Schedule::on_weekdays([Weekday::Sun])
                .unwrap()
                .in_zone(cet())
                .starting_at(local(2024, 10, 20, 9, 0))
                .take(2)
                .collect();
            assert_eq!(
                sundays.iter().map(|z| z.to_rfc3339()).collect::<Vec<_>>(),
                ["2024-10-20T09:00:00+02:00", "2024-10-27T09:00:00+01:00"]
            );
            // Seven local days, plus the repeated hour.
            assert_eq!(
                sundays[1].signed_duration_since(sundays[0]),
                Span::hours(169)
            );
        }

        #[test]
        fn skipped_local_time_moves_forward_by_the_gap() {
            let got = strings(
                Schedule::on_weekdays([Weekday::Sun])
                    .unwrap()
                    .in_zone(cet())
                    .starting_at(local(2024, 3, 24, 2, 30)),
                2,
            );
            assert_eq!(
                got,
                ["2024-03-24T02:30:00+01:00", "2024-03-31T03:30:00+02:00"]
            );
        }

        #[test]
        fn repeated_local_time_uses_the_earlier_instant() {
            let got = strings(
                Schedule::on_weekdays([Weekday::Sun])
                    .unwrap()
                    .in_zone(cet())
                    .starting_at(local(2024, 10, 20, 2, 30)),
                2,
            );
            assert_eq!(
                got,
                ["2024-10-20T02:30:00+02:00", "2024-10-27T02:30:00+02:00"]
            );
        }

        #[test]
        fn monthly_keeps_the_local_day_and_time() {
            let got = strings(
                Schedule::every_months(1)
                    .unwrap()
                    .in_zone(cet())
                    .starting_at(local(2024, 1, 31, 9, 0)),
                4,
            );
            assert_eq!(
                got,
                [
                    "2024-01-31T09:00:00+01:00",
                    "2024-02-29T09:00:00+01:00",
                    "2024-03-31T09:00:00+02:00",
                    "2024-04-30T09:00:00+02:00"
                ]
            );
        }

        #[test]
        fn fixed_spans_count_elapsed_time() {
            let got = strings(
                Schedule::every(Span::days(1))
                    .unwrap()
                    .in_zone(cet())
                    .starting_at(local(2024, 3, 30, 12, 0)),
                2,
            );
            assert_eq!(
                got,
                ["2024-03-30T12:00:00+01:00", "2024-03-31T13:00:00+02:00"]
            );
        }

        #[test]
        fn utc_zone_matches_the_plain_schedule() {
            let start = ts("2024-01-03T08:30:00Z");
            let at = start.to_zoned(Offset::UTC);
            let plain: Vec<_> = Schedule::every_weekday()
                .starting_at(start)
                .take(3)
                .collect();
            let zoned: Vec<_> = Schedule::every_weekday()
                .in_zone(TimeZoneData::utc())
                .starting_at(NaiveDateTime::new(at.date(), at.time()))
                .take(3)
                .map(|z| z.timestamp())
                .collect();
            assert_eq!(plain, zoned);
        }

        #[test]
        fn timeline_materializes_zoned_slots_across_dst() {
            let end = ts("2024-04-01T20:00:00Z");
            let work = Schedule::every_weekday()
                .in_zone(cet())
                .timeline(local(2024, 3, 29, 9, 0), end, Span::hours(8))
                .unwrap();
            assert_eq!(work.segment_count(), 2); // Friday and Monday, not the weekend
            assert_eq!(work.duration(), Span::hours(16));
            let segments: Vec<_> = work
                .segments()
                .map(|segment| (segment.start().to_string(), segment.end().to_string()))
                .collect();
            assert_eq!(
                segments,
                [
                    (
                        "2024-03-29T08:00:00Z".to_string(),
                        "2024-03-29T16:00:00Z".to_string()
                    ),
                    (
                        "2024-04-01T07:00:00Z".to_string(),
                        "2024-04-01T15:00:00Z".to_string()
                    )
                ]
            );
        }

        #[test]
        fn zoned_timeline_merges_clips_and_validates() {
            let zone = TimeZoneData::fixed(Offset::east(3600).unwrap());
            let start = local(2024, 3, 29, 9, 0);
            let end = ts("2024-03-29T09:00:00Z"); // local 10:00, one hour after the anchor

            let merged = Schedule::every(Span::minutes(15))
                .unwrap()
                .in_zone(zone.clone())
                .timeline(start, end, Span::minutes(20))
                .unwrap();
            assert_eq!(merged.segment_count(), 1);
            assert_eq!(merged.duration(), Span::hours(1));

            let clipped = Schedule::every(Span::hours(1))
                .unwrap()
                .in_zone(zone)
                .timeline(start, ts("2024-03-29T08:45:00Z"), Span::hours(1))
                .unwrap();
            assert_eq!(clipped.segment_count(), 1);
            assert_eq!(clipped.duration(), Span::minutes(45));

            let schedule = Schedule::every_weekday().in_zone(cet());
            assert_eq!(schedule.clone().timeline(start, end, Span::ZERO), None);
            assert_eq!(
                schedule.clone().timeline(start, end, Span::seconds(-1)),
                None
            );
            assert!(
                schedule
                    .timeline(start, ts("2024-03-29T07:00:00Z"), Span::hours(1))
                    .unwrap()
                    .is_empty()
            );
        }

        #[test]
        fn until_is_exclusive_on_instants() {
            let end = ts("2024-04-01T00:00:00Z");
            let count = Schedule::every_weekday()
                .in_zone(cet())
                .starting_at(local(2024, 3, 29, 9, 0))
                .until(end)
                .count();
            assert_eq!(count, 1); // Friday only; Monday 07:00Z is past the end
        }

        /// Every day of the week.
        fn daily() -> Schedule {
            Schedule::on_weekdays([
                Weekday::Mon,
                Weekday::Tue,
                Weekday::Wed,
                Weekday::Thu,
                Weekday::Fri,
                Weekday::Sat,
                Weekday::Sun,
            ])
            .unwrap()
        }

        fn new_york_posix() -> TimeZoneData {
            TimeZoneData::from_posix("EST5EDT,M3.2.0,M11.1.0").unwrap()
        }

        /// The real database zone, or `None` where no tz database is installed.
        fn named(name: &str) -> Option<TimeZoneData> {
            TimeZoneData::from_name(name).ok()
        }

        fn new_york_gap(zone: TimeZoneData) {
            // 2024-03-10 02:30 does not exist in New York; it becomes 03:30 EDT.
            let got = strings(
                daily().in_zone(zone).starting_at(local(2024, 3, 9, 2, 30)),
                3,
            );
            assert_eq!(
                got,
                [
                    "2024-03-09T02:30:00-05:00",
                    "2024-03-10T03:30:00-04:00",
                    "2024-03-11T02:30:00-04:00"
                ]
            );
        }

        fn new_york_fold(zone: TimeZoneData) {
            // 2024-11-03 01:30 happens twice; the earlier (EDT) instant is used.
            let got = strings(
                daily().in_zone(zone).starting_at(local(2024, 11, 2, 1, 30)),
                3,
            );
            assert_eq!(
                got,
                [
                    "2024-11-02T01:30:00-04:00",
                    "2024-11-03T01:30:00-04:00",
                    "2024-11-04T01:30:00-05:00"
                ]
            );
        }

        #[test]
        fn new_york_gap_from_a_posix_rule() {
            new_york_gap(new_york_posix());
        }

        #[test]
        fn new_york_fold_from_a_posix_rule() {
            new_york_fold(new_york_posix());
        }

        #[test]
        fn new_york_gap_from_the_database() {
            if let Some(zone) = named("America/New_York") {
                new_york_gap(zone);
            }
        }

        #[test]
        fn new_york_fold_from_the_database() {
            if let Some(zone) = named("America/New_York") {
                new_york_fold(zone);
            }
        }

        #[test]
        fn a_fully_skipped_local_day_does_not_repeat_an_occurrence() {
            // Samoa skipped 2011-12-30 entirely (UTC-10 to UTC+14).
            let Some(zone) = named("Pacific/Apia") else {
                return;
            };
            let got = strings(
                daily()
                    .in_zone(zone)
                    .starting_at(local(2011, 12, 29, 12, 0)),
                4,
            );
            assert_eq!(
                got,
                [
                    "2011-12-29T12:00:00-10:00",
                    "2011-12-31T12:00:00+14:00",
                    "2012-01-01T12:00:00+14:00",
                    "2012-01-02T12:00:00+14:00"
                ]
            );
        }

        #[test]
        fn zone_occurrences_are_strictly_increasing_across_every_apia_edge() {
            let Some(zone) = named("Pacific/Apia") else {
                return;
            };
            for start_day in [28, 29, 30] {
                let mut previous = None;
                let occurrences = daily()
                    .in_zone(zone.clone())
                    .starting_at(local(2011, 12, start_day, 12, 0))
                    .take(10);
                for at in occurrences {
                    if let Some(previous) = previous {
                        assert!(
                            at.signed_duration_since(previous) > Span::ZERO,
                            "{at:?} did not advance"
                        );
                    }
                    previous = Some(at);
                }
            }
        }

        #[test]
        fn zone_timeline_is_capped_instead_of_hanging() {
            let schedule = Schedule::every(Span::seconds(1)).unwrap().in_zone(cet());
            let end = Timestamp::from_secs(10 * MAX_TIMELINE_OCCURRENCES as i64).unwrap();
            assert!(
                schedule
                    .timeline(local(1970, 1, 1, 1, 0), end, Span::seconds(1))
                    .is_none()
            );
        }

        #[test]
        fn zone_schedule_debug_names_the_zone() {
            assert_eq!(
                format!(
                    "{:?}",
                    Schedule::every_weekday().in_zone(TimeZoneData::utc())
                ),
                "Schedule::on_weekdays([Mon, Tue, Wed, Thu, Fri]) in zone"
            );
        }
    }

    #[test]
    fn debug_is_readable() {
        assert_eq!(
            format!("{:?}", Schedule::every(Span::hours(1)).unwrap()),
            "Schedule::every(PT3600S)"
        );
        assert_eq!(
            format!("{:?}", Schedule::every_weekday()),
            "Schedule::on_weekdays([Mon, Tue, Wed, Thu, Fri])"
        );
    }
}
