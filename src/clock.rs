//! Monotonic clock readings, stopwatches and countdown timers.
//!
//! Everything here is built on `std::time::Instant`, so it is monotonic: it
//! never jumps backward when the system clock is adjusted, and it is the right
//! source for measuring durations. Use [`Timestamp`](crate::Timestamp) when the
//! wall-clock reading matters instead.
//!
//! ```
//! use kaal::clock::{Stopwatch, Timer};
//! use kaal::Span;
//!
//! let mut watch = Stopwatch::start();
//! let elapsed = watch.stop();
//! assert!(watch.is_stopped());
//! assert_eq!(watch.elapsed(), elapsed);
//!
//! let timer = Timer::new(Span::seconds(30));
//! assert!(!timer.is_expired());
//! assert!(timer.remaining() <= Span::seconds(30));
//! ```
//!
//! [`Stopwatch`] and [`Timer`] read the clock through the [`Clock`] trait. They
//! use [`SystemClock`] unless built with another source, so a test can advance
//! [`MockClock`] by hand and check exact readings without sleeping.
//!
//! ```
//! use kaal::clock::{MockClock, Stopwatch, Timer};
//! use kaal::Span;
//!
//! let clock = MockClock::new();
//! let mut watch = Stopwatch::with_clock(clock.clone());
//! clock.advance(Span::seconds(5));
//! assert_eq!(watch.elapsed(), Span::seconds(5));
//!
//! let timer = Timer::with_clock(clock.clone(), Span::seconds(3));
//! clock.advance(Span::seconds(3));
//! assert!(timer.is_expired());
//! ```

use crate::Span;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::Instant as StdInstant;

/// `a + b`, clamped to the [`Span`] range instead of overflowing.
fn saturating_add(a: Span, b: Span) -> Span {
    a.checked_add(b).unwrap_or(if b.is_negative() {
        Span::MIN
    } else {
        Span::MAX
    })
}

/// `later - earlier`, clamped to the [`Span`] range and to zero from below: a
/// clock that went backward reads as no time having passed, never as a
/// negative duration.
fn forward_since(later: Span, earlier: Span) -> Span {
    if later <= earlier {
        return Span::ZERO;
    }
    later.checked_sub(earlier).unwrap_or(Span::MAX)
}

/// A source of monotonic readings for [`Stopwatch`] and [`Timer`].
///
/// A reading is a count of nanoseconds from an origin the clock chooses: only
/// the difference between readings from the same clock is meaningful, and a
/// clock must never go backward. [`SystemClock`] reads the system's monotonic
/// clock; [`MockClock`] is advanced by hand.
pub trait Clock {
    /// The current reading, in nanoseconds from this clock's origin.
    fn now(&self) -> Span;
}

/// The system's monotonic clock, the default source for stopwatches and timers.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemClock;

impl SystemClock {
    /// The system clock.
    pub const fn new() -> SystemClock {
        SystemClock
    }
}

impl Clock for SystemClock {
    fn now(&self) -> Span {
        // One origin for the whole process, so readings from separate
        // stopwatches can be compared.
        static ORIGIN: OnceLock<StdInstant> = OnceLock::new();
        Span::from_std(ORIGIN.get_or_init(StdInstant::now).elapsed()).unwrap_or(Span::MAX)
    }
}

/// A clock a test moves by hand.
///
/// Clones share their reading, so a stopwatch can hold a clone while the test
/// keeps another. The reading starts at zero unless built with
/// [`MockClock::at`].
///
/// ```
/// use kaal::clock::{Clock, MockClock};
/// use kaal::Span;
///
/// let clock = MockClock::new();
/// assert_eq!(clock.now(), Span::ZERO);
/// clock.advance(Span::seconds(90));
/// assert_eq!(clock.now(), Span::seconds(90));
/// ```
#[derive(Clone, Debug)]
pub struct MockClock {
    reading: Arc<Mutex<Span>>,
}

impl MockClock {
    /// A clock reading zero.
    pub fn new() -> MockClock {
        MockClock::at(Span::ZERO)
    }

    /// A clock reading `reading`.
    pub fn at(reading: Span) -> MockClock {
        MockClock {
            reading: Arc::new(Mutex::new(reading)),
        }
    }

    /// The current reading.
    pub fn reading(&self) -> Span {
        *self.lock()
    }

    /// Sets the reading. A clock should not go backward while something is
    /// measuring with it, but nothing here prevents it: [`Stopwatch`] and
    /// [`Timer`] treat a reading that moved backward as no time having passed.
    pub fn set(&self, reading: Span) {
        *self.lock() = reading;
    }

    /// Moves the reading by `by` and returns the new value; a negative span
    /// moves it backward. The result saturates at [`Span::MIN`] and
    /// [`Span::MAX`] rather than overflowing.
    pub fn advance(&self, by: Span) -> Span {
        let mut reading = self.lock();
        *reading = saturating_add(*reading, by);
        *reading
    }

    fn lock(&self) -> MutexGuard<'_, Span> {
        self.reading
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl Default for MockClock {
    fn default() -> MockClock {
        MockClock::new()
    }
}

impl Clock for MockClock {
    fn now(&self) -> Span {
        self.reading()
    }
}

/// A monotonic reading on the clock, with [`Span`] arithmetic.
///
/// This is a thin wrapper around `std::time::Instant` that speaks [`Span`]
/// instead of `std::time::Duration`, so it combines with the rest of the
/// crate. It carries no calendar meaning: the origin is arbitrary and the
/// value is only meaningful relative to another [`Instant`] from the same
/// process.
///
/// ```
/// use kaal::clock::Instant;
/// use kaal::Span;
///
/// let start = Instant::now();
/// let later = start + Span::seconds(5);
/// assert_eq!(later - start, Span::seconds(5));
/// assert!(start.checked_sub(Span::seconds(5)).is_some());
/// ```
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Instant(StdInstant);

impl Instant {
    /// The current reading.
    pub fn now() -> Instant {
        Instant(StdInstant::now())
    }

    /// The monotonic time elapsed since this reading, as a non-negative span.
    pub fn elapsed(&self) -> Span {
        Span::from_std(self.0.elapsed()).unwrap_or(Span::MAX)
    }

    /// The time since `earlier`, or `None` when `earlier` is later than `self`.
    ///
    /// ```
    /// use kaal::clock::Instant;
    /// use kaal::Span;
    ///
    /// let start = Instant::now();
    /// let end = start + Span::seconds(1);
    /// assert_eq!(end.checked_duration_since(start), Some(Span::seconds(1)));
    /// assert_eq!(start.checked_duration_since(end), None);
    /// ```
    pub fn checked_duration_since(&self, earlier: Instant) -> Option<Span> {
        self.0
            .checked_duration_since(earlier.0)
            .map(|d| Span::from_std(d).unwrap_or(Span::MAX))
    }

    /// The time since `earlier`, or [`Span::ZERO`] when `earlier` is later than
    /// `self`.
    pub fn saturating_duration_since(&self, earlier: Instant) -> Span {
        Span::from_std(self.0.saturating_duration_since(earlier.0)).unwrap_or(Span::MAX)
    }

    /// The reading `span` later, or `None` when it leaves the platform's range.
    /// A negative span moves backward.
    pub fn checked_add(self, span: Span) -> Option<Instant> {
        self.shift(span, true).map(Instant)
    }

    /// The reading `span` earlier, or `None` when it leaves the platform's
    /// range. A negative span moves forward.
    pub fn checked_sub(self, span: Span) -> Option<Instant> {
        self.shift(span, false).map(Instant)
    }

    fn shift(self, span: Span, forward: bool) -> Option<StdInstant> {
        let (magnitude, forward) = if span.is_negative() {
            (span.abs(), !forward)
        } else {
            (span, forward)
        };
        let duration = magnitude.to_std().ok()?;
        if forward {
            self.0.checked_add(duration)
        } else {
            self.0.checked_sub(duration)
        }
    }
}

impl core::ops::Add<Span> for Instant {
    type Output = Instant;
    /// The reading `span` later; panics when it leaves the platform's range.
    fn add(self, rhs: Span) -> Instant {
        self.checked_add(rhs).expect("`Instant + Span` overflowed")
    }
}

impl core::ops::Sub<Span> for Instant {
    type Output = Instant;
    /// The reading `span` earlier; panics when it leaves the platform's range.
    fn sub(self, rhs: Span) -> Instant {
        self.checked_sub(rhs).expect("`Instant - Span` overflowed")
    }
}

impl core::ops::Sub<Instant> for Instant {
    type Output = Span;
    /// The time since `rhs`; panics when `rhs` is later than `self`.
    fn sub(self, rhs: Instant) -> Span {
        self.checked_duration_since(rhs)
            .expect("`Instant - Instant` is negative")
    }
}

/// A stopwatch that can be paused and restarted.
///
/// ```
/// use kaal::clock::Stopwatch;
///
/// let mut watch = Stopwatch::start();
/// let first = watch.stop();
/// assert!(watch.is_stopped());
/// // While stopped, time does not accumulate.
/// assert_eq!(watch.elapsed(), first);
/// assert!(watch.resume());
/// assert!(watch.is_running());
/// ```
#[derive(Clone, Copy, Debug)]
pub struct Stopwatch<C: Clock = SystemClock> {
    clock: C,
    running_since: Span,
    lap_since: Span,
    accumulated: Span,
    running: bool,
}

impl Stopwatch<SystemClock> {
    /// A running stopwatch, reading zero.
    pub fn start() -> Stopwatch {
        Stopwatch::with_clock(SystemClock)
    }

    /// A stopped stopwatch, reading zero.
    pub fn stopped() -> Stopwatch {
        let clock = SystemClock;
        let now = clock.now();
        Stopwatch {
            clock,
            running_since: now,
            lap_since: now,
            accumulated: Span::ZERO,
            running: false,
        }
    }
}

impl<C: Clock> Stopwatch<C> {
    /// A running stopwatch reading zero, measuring on `clock`.
    ///
    /// ```
    /// use kaal::clock::{MockClock, Stopwatch};
    /// use kaal::Span;
    ///
    /// let clock = MockClock::new();
    /// let mut watch = Stopwatch::with_clock(clock.clone());
    /// clock.advance(Span::milliseconds(250));
    /// assert_eq!(watch.elapsed(), Span::milliseconds(250));
    /// ```
    pub fn with_clock(clock: C) -> Stopwatch<C> {
        let now = clock.now();
        Stopwatch {
            clock,
            running_since: now,
            lap_since: now,
            accumulated: Span::ZERO,
            running: true,
        }
    }

    /// The clock the stopwatch reads.
    pub fn clock(&self) -> &C {
        &self.clock
    }

    /// The time measured so far, frozen while stopped.
    ///
    /// The result is never negative: if the clock reads earlier than when the
    /// stopwatch started (a mock clock set backward), the running stretch counts
    /// as zero. Sums saturate at [`Span::MAX`] instead of overflowing.
    pub fn elapsed(&self) -> Span {
        if self.running {
            saturating_add(
                self.accumulated,
                forward_since(self.clock.now(), self.running_since),
            )
        } else {
            self.accumulated
        }
    }

    /// True while the stopwatch is accumulating time.
    pub fn is_running(&self) -> bool {
        self.running
    }

    /// True while the stopwatch is paused.
    pub fn is_stopped(&self) -> bool {
        !self.running
    }

    /// Pauses the stopwatch and returns the total time measured. Calling it
    /// while stopped changes nothing.
    pub fn stop(&mut self) -> Span {
        if self.running {
            self.accumulated = self.elapsed();
            self.running = false;
        }
        self.accumulated
    }

    /// Resumes a stopped stopwatch and returns true, or returns false when it
    /// was already running. The paused stretch is not counted.
    pub fn resume(&mut self) -> bool {
        if self.running {
            return false;
        }
        let now = self.clock.now();
        self.running_since = now;
        self.lap_since = now;
        self.running = true;
        true
    }

    /// Zeroes the stopwatch, starts it, and returns the time it had measured.
    ///
    /// ```
    /// use kaal::clock::Stopwatch;
    ///
    /// let mut watch = Stopwatch::start();
    /// watch.stop();
    /// let _previous = watch.restart();
    /// assert!(watch.is_running());
    /// assert!(watch.elapsed() < kaal::Span::seconds(1));
    /// ```
    pub fn restart(&mut self) -> Span {
        let previous = self.elapsed();
        let now = self.clock.now();
        self.running_since = now;
        self.lap_since = now;
        self.accumulated = Span::ZERO;
        self.running = true;
        previous
    }

    /// The time since the previous lap (or since the last [`Stopwatch::restart`]).
    /// Never negative: a clock that moved backward reads as zero.
    ///
    /// A lap marker records the moment of the call, so the next lap measures
    /// from there. While the stopwatch is stopped no time accumulates and the
    /// lap reads zero.
    ///
    /// ```
    /// use kaal::clock::Stopwatch;
    ///
    /// let mut watch = Stopwatch::start();
    /// let lap = watch.lap();
    /// assert!(lap <= watch.elapsed());
    /// ```
    pub fn lap(&mut self) -> Span {
        let now = self.clock.now();
        let lap = if self.running {
            forward_since(now, self.lap_since)
        } else {
            Span::ZERO
        };
        self.lap_since = now;
        lap
    }
}

/// A countdown that expires a fixed span after it was started.
///
/// ```
/// use kaal::clock::Timer;
/// use kaal::Span;
///
/// let mut timer = Timer::new(Span::seconds(60));
/// assert!(!timer.is_expired());
/// assert!(timer.remaining() > Span::ZERO);
///
/// timer.restart();
/// assert!(timer.elapsed() < Span::seconds(1));
///
/// // A zero timer is already expired.
/// assert!(Timer::new(Span::ZERO).is_expired());
/// ```
#[derive(Clone, Copy, Debug)]
pub struct Timer<C: Clock = SystemClock> {
    clock: C,
    started: Span,
    duration: Span,
}

impl Timer<SystemClock> {
    /// A timer that runs for `duration` from now. A negative duration is
    /// treated as zero, so the timer is already expired.
    pub fn new(duration: Span) -> Timer {
        Timer::with_clock(SystemClock, duration)
    }
}

impl<C: Clock> Timer<C> {
    /// A timer that runs for `duration` from `clock`'s current reading. A
    /// negative duration is treated as zero, so the timer is already expired.
    ///
    /// ```
    /// use kaal::clock::{MockClock, Timer};
    /// use kaal::Span;
    ///
    /// let clock = MockClock::new();
    /// let timer = Timer::with_clock(clock.clone(), Span::seconds(10));
    /// clock.advance(Span::seconds(4));
    /// assert_eq!(timer.remaining(), Span::seconds(6));
    /// ```
    pub fn with_clock(clock: C, duration: Span) -> Timer<C> {
        Timer {
            started: clock.now(),
            clock,
            duration: if duration.is_negative() {
                Span::ZERO
            } else {
                duration
            },
        }
    }

    /// The clock the timer reads.
    pub fn clock(&self) -> &C {
        &self.clock
    }

    /// The span the timer counts down from.
    pub fn duration(&self) -> Span {
        self.duration
    }

    /// The time since the timer started, clamped to `0..=duration`. A clock
    /// that moved backward reads as zero elapsed.
    pub fn elapsed(&self) -> Span {
        let elapsed = forward_since(self.clock.now(), self.started);
        if elapsed < self.duration {
            elapsed
        } else {
            self.duration
        }
    }

    /// The span left, clamped to `0..=duration`: [`Span::ZERO`] once expired,
    /// and never more than [`Timer::duration`] even if the clock moved backward.
    pub fn remaining(&self) -> Span {
        self.duration - self.elapsed()
    }

    /// True once [`Timer::remaining`] has reached zero.
    pub fn is_expired(&self) -> bool {
        self.elapsed() >= self.duration
    }

    /// Restarts the countdown with the same duration.
    pub fn restart(&mut self) {
        self.started = self.clock.now();
    }

    /// Restarts the countdown with a new duration. A negative duration is
    /// treated as zero.
    pub fn reset(&mut self, duration: Span) {
        self.duration = if duration.is_negative() {
            Span::ZERO
        } else {
            duration
        };
        self.started = self.clock.now();
    }
}

/// Blocks the current thread for `duration`.
///
/// A zero or negative span returns immediately. This is the blocking complement
/// of [`Timer`]: the crate has no executor or notification mechanism, so an
/// alarm that must run a callback belongs to the application or its runtime.
///
/// ```
/// use kaal::clock::sleep;
/// use kaal::Span;
///
/// sleep(Span::ZERO);
/// ```
pub fn sleep(duration: Span) {
    if duration.is_negative() || duration.is_zero() {
        return;
    }
    if let Ok(duration) = duration.to_std() {
        std::thread::sleep(duration);
    }
}

/// Blocks the current thread until the monotonic `deadline`, returning at once
/// when it has already passed.
///
/// ```
/// use kaal::clock::{sleep_until, Instant};
///
/// sleep_until(Instant::now());
/// ```
pub fn sleep_until(deadline: Instant) {
    let wait = deadline.saturating_duration_since(Instant::now());
    if !wait.is_zero() {
        sleep(wait);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instant_arithmetic_round_trips() {
        let start = Instant::now();
        assert_eq!(start + Span::seconds(3) - Span::seconds(3), start);
        assert_eq!(
            (start + Span::seconds(3)).checked_duration_since(start),
            Some(Span::seconds(3))
        );
        assert_eq!(start - Span::seconds(3) + Span::seconds(3), start);
        assert_eq!(
            (start - Span::seconds(3)).saturating_duration_since(start),
            Span::ZERO
        );
        assert_eq!(
            (start + Span::milliseconds(1500)) - start,
            Span::milliseconds(1500)
        );
        // A negative span moves the other way.
        assert_eq!(start + Span::seconds(-3), start - Span::seconds(3));
        assert!(Instant::now().saturating_duration_since(start) >= Span::ZERO);
    }

    #[test]
    fn stopwatch_pauses_and_resumes() {
        let mut watch = Stopwatch::stopped();
        assert_eq!(watch.elapsed(), Span::ZERO);
        assert!(watch.resume());
        assert!(!watch.resume());
        assert!(watch.is_running());
        let paused = watch.stop();
        assert_eq!(watch.stop(), paused, "stopping twice changes nothing");
        assert_eq!(watch.elapsed(), paused);
        assert!(watch.elapsed() >= Span::ZERO);
    }

    #[test]
    fn stopwatch_restart_and_lap() {
        let mut watch = Stopwatch::start();
        let lap = watch.lap();
        assert!(lap <= watch.elapsed());
        let previous = watch.restart();
        assert!(previous >= lap);
        assert!(watch.elapsed() <= previous + Span::seconds(1));
        assert!(watch.lap() <= watch.elapsed());

        watch.stop();
        assert_eq!(watch.lap(), Span::ZERO, "a stopped lap reads zero");
    }

    #[test]
    fn timer_counts_down() {
        let timer = Timer::new(Span::milliseconds(50));
        assert_eq!(timer.duration(), Span::milliseconds(50));
        assert!(timer.remaining() <= Span::milliseconds(50));
        assert!(timer.elapsed() <= timer.duration());
        assert!(!timer.is_expired());
        assert!(Timer::new(Span::seconds(-1)).is_expired());
        assert_eq!(Timer::new(Span::seconds(-1)).duration(), Span::ZERO);
    }

    #[test]
    fn timer_restarts() {
        let mut timer = Timer::new(Span::seconds(1));
        assert!(!timer.is_expired());

        timer.reset(Span::hours(1));
        assert!(!timer.is_expired());
        assert!(timer.remaining() > Span::seconds(59 * 60));
        assert_eq!(timer.duration(), Span::hours(1));
        timer.restart();
        assert!(!timer.is_expired());
        assert!(Timer::new(Span::ZERO).is_expired());
    }

    #[test]
    fn mock_clock_drives_stopwatch() {
        let clock = MockClock::new();
        let mut watch = Stopwatch::with_clock(clock.clone());
        assert_eq!(watch.elapsed(), Span::ZERO);

        clock.advance(Span::seconds(5));
        assert_eq!(watch.elapsed(), Span::seconds(5));
        assert_eq!(watch.lap(), Span::seconds(5));

        clock.advance(Span::seconds(2));
        assert_eq!(watch.lap(), Span::seconds(2));
        assert_eq!(watch.elapsed(), Span::seconds(7));
        assert_eq!(watch.restart(), Span::seconds(7));
        assert_eq!(watch.elapsed(), Span::ZERO);

        clock.advance(Span::seconds(1));
        assert_eq!(watch.stop(), Span::seconds(1));
        clock.advance(Span::seconds(10));
        assert_eq!(watch.elapsed(), Span::seconds(1), "a stopped watch freezes");

        assert!(watch.resume());
        clock.advance(Span::seconds(1));
        assert_eq!(watch.elapsed(), Span::seconds(2));
        assert_eq!(watch.clock().reading(), Span::seconds(19));
    }

    #[test]
    fn mock_clock_drives_timer() {
        let clock = MockClock::new();
        let mut timer = Timer::with_clock(clock.clone(), Span::seconds(10));
        assert_eq!(timer.remaining(), Span::seconds(10));

        clock.advance(Span::seconds(4));
        assert_eq!(timer.elapsed(), Span::seconds(4));
        assert_eq!(timer.remaining(), Span::seconds(6));
        assert!(!timer.is_expired());

        clock.advance(Span::seconds(6));
        assert!(timer.is_expired());
        assert_eq!(timer.remaining(), Span::ZERO);
        assert_eq!(timer.elapsed(), Span::seconds(10));

        timer.reset(Span::seconds(2));
        assert!(!timer.is_expired());
        assert_eq!(timer.remaining(), Span::seconds(2));
        clock.advance(Span::seconds(2));
        assert!(timer.is_expired());

        timer.restart();
        assert!(!timer.is_expired(), "a restart begins a new countdown");
        assert_eq!(timer.remaining(), Span::seconds(2));
    }

    #[test]
    fn mock_clock_reading_is_shared() {
        let clock = MockClock::at(Span::seconds(100));
        let handle = clock.clone();
        assert_eq!(handle.reading(), Span::seconds(100));
        handle.advance(Span::seconds(-20));
        assert_eq!(clock.reading(), Span::seconds(80));
        clock.set(Span::seconds(5));
        assert_eq!(handle.now(), Span::seconds(5));
        assert_eq!(MockClock::default().reading(), Span::ZERO);
    }

    #[test]
    fn stopwatch_clamps_a_clock_that_goes_backwards() {
        let clock = MockClock::at(Span::seconds(100));
        let mut watch = Stopwatch::with_clock(clock.clone());
        clock.advance(Span::seconds(5));
        clock.set(Span::seconds(50));
        assert_eq!(watch.elapsed(), Span::ZERO, "never negative");
        assert_eq!(watch.lap(), Span::ZERO);
        // Time moving forward again from the new reading counts normally.
        clock.set(Span::seconds(104));
        assert_eq!(watch.lap(), Span::seconds(54));
        assert!(watch.stop() >= Span::ZERO);
        assert!(watch.elapsed() >= Span::ZERO);
    }

    #[test]
    fn timer_clamps_a_clock_that_goes_backwards() {
        let clock = MockClock::at(Span::seconds(100));
        let timer = Timer::with_clock(clock.clone(), Span::seconds(10));
        clock.set(Span::seconds(40));
        assert_eq!(timer.elapsed(), Span::ZERO);
        assert_eq!(timer.remaining(), Span::seconds(10), "never above duration");
        assert!(!timer.is_expired());
        clock.set(Span::seconds(-1_000));
        assert_eq!(timer.remaining(), timer.duration());
        clock.set(Span::seconds(200));
        assert!(timer.is_expired());
        assert_eq!(timer.remaining(), Span::ZERO);
    }

    #[test]
    fn mock_clock_extremes_saturate_instead_of_panicking() {
        let clock = MockClock::at(Span::MIN);
        let mut watch = Stopwatch::with_clock(clock.clone());
        let timer = Timer::with_clock(clock.clone(), Span::seconds(1));
        clock.set(Span::MAX);
        assert_eq!(watch.elapsed(), Span::MAX);
        assert_eq!(watch.lap(), Span::MAX);
        assert_eq!(watch.stop(), Span::MAX);
        assert_eq!(timer.elapsed(), Span::seconds(1));
        assert!(timer.is_expired());

        assert_eq!(clock.advance(Span::MAX), Span::MAX);
        clock.set(Span::MIN);
        assert_eq!(clock.advance(Span::MIN), Span::MIN);
        assert_eq!(clock.advance(Span::seconds(-1)), Span::MIN);

        // Accumulated time plus a running stretch saturates too.
        let mut watch = Stopwatch::with_clock(MockClock::at(Span::MIN));
        watch.clock().set(Span::MAX);
        watch.stop();
        assert!(watch.resume());
        watch.clock().set(Span::MAX);
        assert_eq!(watch.elapsed(), Span::MAX);
    }

    #[test]
    fn sleep_returns_when_due() {
        sleep(Span::ZERO);
        sleep(Span::seconds(-1));
        sleep_until(Instant::now());
        sleep_until(Instant::now() - Span::seconds(1));
    }

    #[test]
    fn system_clock_never_goes_backward() {
        let clock = SystemClock::new();
        let first = clock.now();
        let second = clock.now();
        assert!(second >= first);
        assert!(second >= Span::ZERO);
    }
}
