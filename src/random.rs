//! Random [`Timestamp`], [`Date`] and [`NaiveDateTime`] values.
//!
//! Enabled by the `rand` feature. The `StandardUniform` distribution covers
//! each type's whole supported range, so `rng.random()` needs no range
//! argument, and `rng.random_range(low..=high)` samples a bounded
//! [`Timestamp`], [`Date`] or [`NaiveDateTime`].
//!
//! ```
//! use kaal::{Date, NaiveDateTime, Timestamp};
//! use rand::Rng;
//!
//! fn sample<R: Rng>(rng: &mut R) -> (Timestamp, Date, NaiveDateTime) {
//!     (rng.random(), rng.random(), rng.random())
//! }
//!
//! fn bounded<R: Rng>(rng: &mut R, low: Timestamp, high: Timestamp) -> Timestamp {
//!     rng.random_range(low..=high)
//! }
//!
//! fn bounded_naive<R: Rng>(
//!     rng: &mut R,
//!     low: NaiveDateTime,
//!     high: NaiveDateTime,
//! ) -> NaiveDateTime {
//!     rng.random_range(low..=high)
//! }
//!
//! # fn main() {}
//! ```

use crate::civil;
use crate::date::{MAX_YEAR, MIN_YEAR};
use crate::timestamp::{MAX_SECS, MIN_SECS};
use crate::{Date, NaiveDateTime, Time, Timestamp};
use rand::Rng;
use rand::distr::uniform::{Error as UniformError, SampleBorrow, SampleUniform, UniformSampler};
use rand::distr::{Distribution, StandardUniform, Uniform};

/// First supported day, as days since 1970-01-01.
const MIN_DAYS: i64 = civil::days_from_civil(MIN_YEAR, 1, 1);
/// Last supported day, as days since 1970-01-01.
const MAX_DAYS: i64 = civil::days_from_civil(MAX_YEAR, 12, 31);
/// Nanoseconds in a day, for converting civil values to an offset.
const NANOS_PER_DAY: i128 = 86_400_000_000_000;

impl Distribution<Timestamp> for StandardUniform {
    /// A uniformly random instant in `Timestamp::MIN..=Timestamp::MAX`.
    fn sample<R: Rng + ?Sized>(&self, rng: &mut R) -> Timestamp {
        let secs = rng.random_range(MIN_SECS..=MAX_SECS);
        let nanos = rng.random_range(0..1_000_000_000u32);
        Timestamp::new(secs, nanos).expect("sampled within the timestamp range")
    }
}

impl Distribution<Date> for StandardUniform {
    /// A uniformly random date in the supported years.
    fn sample<R: Rng + ?Sized>(&self, rng: &mut R) -> Date {
        let days = rng.random_range(MIN_DAYS..=MAX_DAYS);
        Date::from_days_since_epoch(days).expect("sampled within the date range")
    }
}

impl Distribution<NaiveDateTime> for StandardUniform {
    /// A uniformly random date and time of day.
    fn sample<R: Rng + ?Sized>(&self, rng: &mut R) -> NaiveDateTime {
        let date = rng.random::<Date>();
        let seconds = rng.random_range(0..86_400u32);
        let nanos = rng.random_range(0..1_000_000_000u32);
        NaiveDateTime::new(date, Time::from_secs_of_day(seconds, nanos))
    }
}

impl SampleUniform for Timestamp {
    type Sampler = UniformTimestamp;
}

/// The sampler behind `rng.random_range(..)` for [`Timestamp`].
#[derive(Clone, Debug)]
pub struct UniformTimestamp {
    low: i128,
    inner: Uniform<u128>,
}

impl UniformTimestamp {
    fn build(low: i128, high: i128) -> Result<UniformTimestamp, UniformError> {
        let width = (high - low) as u128 + 1;
        let inner = Uniform::new_inclusive(0u128, width - 1)?;
        Ok(UniformTimestamp { low, inner })
    }
}

impl UniformSampler for UniformTimestamp {
    type X = Timestamp;

    fn new<B1, B2>(low: B1, high: B2) -> Result<UniformTimestamp, UniformError>
    where
        B1: SampleBorrow<Timestamp> + Sized,
        B2: SampleBorrow<Timestamp> + Sized,
    {
        let low = low.borrow().total_nanos();
        let high = high.borrow().total_nanos();
        if low >= high {
            return Err(UniformError::EmptyRange);
        }
        UniformTimestamp::build(low, high - 1)
    }

    fn new_inclusive<B1, B2>(low: B1, high: B2) -> Result<UniformTimestamp, UniformError>
    where
        B1: SampleBorrow<Timestamp> + Sized,
        B2: SampleBorrow<Timestamp> + Sized,
    {
        let low = low.borrow().total_nanos();
        let high = high.borrow().total_nanos();
        if low > high {
            return Err(UniformError::EmptyRange);
        }
        UniformTimestamp::build(low, high)
    }

    fn sample<R: Rng + ?Sized>(&self, rng: &mut R) -> Timestamp {
        let nanos = self.low + self.inner.sample(rng) as i128;
        Timestamp::from_total_nanos(nanos).expect("sampled within the timestamp range")
    }
}

impl SampleUniform for Date {
    type Sampler = UniformDate;
}

/// The sampler behind `rng.random_range(..)` for [`Date`].
#[derive(Clone, Debug)]
pub struct UniformDate {
    low: i64,
    inner: Uniform<u64>,
}

impl UniformDate {
    fn build(low: i64, high: i64) -> Result<UniformDate, UniformError> {
        let width = (high - low) as u64 + 1;
        let inner = Uniform::new_inclusive(0u64, width - 1)?;
        Ok(UniformDate { low, inner })
    }
}

impl UniformSampler for UniformDate {
    type X = Date;

    fn new<B1, B2>(low: B1, high: B2) -> Result<UniformDate, UniformError>
    where
        B1: SampleBorrow<Date> + Sized,
        B2: SampleBorrow<Date> + Sized,
    {
        let low = low.borrow().days_since_epoch();
        let high = high.borrow().days_since_epoch();
        if low >= high {
            return Err(UniformError::EmptyRange);
        }
        UniformDate::build(low, high - 1)
    }

    fn new_inclusive<B1, B2>(low: B1, high: B2) -> Result<UniformDate, UniformError>
    where
        B1: SampleBorrow<Date> + Sized,
        B2: SampleBorrow<Date> + Sized,
    {
        let low = low.borrow().days_since_epoch();
        let high = high.borrow().days_since_epoch();
        if low > high {
            return Err(UniformError::EmptyRange);
        }
        UniformDate::build(low, high)
    }

    fn sample<R: Rng + ?Sized>(&self, rng: &mut R) -> Date {
        let days = self.low + self.inner.sample(rng) as i64;
        Date::from_days_since_epoch(days).expect("sampled within the date range")
    }
}

/// Nanoseconds since 1970-01-01T00:00:00 for a civil date and time.
fn naive_nanos(value: NaiveDateTime) -> i128 {
    let secs =
        value.date().days_since_epoch() as i128 * 86_400 + value.time().secs_of_day() as i128;
    secs * 1_000_000_000 + value.time().nanosecond() as i128
}

/// The inverse of [`naive_nanos`]; `None` outside the supported years.
fn naive_from_nanos(nanos: i128) -> Option<NaiveDateTime> {
    let days = i64::try_from(nanos.div_euclid(NANOS_PER_DAY)).ok()?;
    let rem = nanos.rem_euclid(NANOS_PER_DAY);
    let date = Date::from_days_since_epoch(days)?;
    let secs = (rem / 1_000_000_000) as u32;
    let subsec = (rem % 1_000_000_000) as u32;
    Some(NaiveDateTime::new(
        date,
        Time::from_secs_of_day(secs, subsec),
    ))
}

impl SampleUniform for NaiveDateTime {
    type Sampler = UniformNaiveDateTime;
}

/// The sampler behind `rng.random_range(..)` for [`NaiveDateTime`].
#[derive(Clone, Debug)]
pub struct UniformNaiveDateTime {
    low: i128,
    inner: Uniform<u128>,
}

impl UniformNaiveDateTime {
    fn build(low: i128, high: i128) -> Result<UniformNaiveDateTime, UniformError> {
        let width = (high - low) as u128 + 1;
        let inner = Uniform::new_inclusive(0u128, width - 1)?;
        Ok(UniformNaiveDateTime { low, inner })
    }
}

impl UniformSampler for UniformNaiveDateTime {
    type X = NaiveDateTime;

    fn new<B1, B2>(low: B1, high: B2) -> Result<UniformNaiveDateTime, UniformError>
    where
        B1: SampleBorrow<NaiveDateTime> + Sized,
        B2: SampleBorrow<NaiveDateTime> + Sized,
    {
        let low = naive_nanos(*low.borrow());
        let high = naive_nanos(*high.borrow());
        if low >= high {
            return Err(UniformError::EmptyRange);
        }
        UniformNaiveDateTime::build(low, high - 1)
    }

    fn new_inclusive<B1, B2>(low: B1, high: B2) -> Result<UniformNaiveDateTime, UniformError>
    where
        B1: SampleBorrow<NaiveDateTime> + Sized,
        B2: SampleBorrow<NaiveDateTime> + Sized,
    {
        let low = naive_nanos(*low.borrow());
        let high = naive_nanos(*high.borrow());
        if low > high {
            return Err(UniformError::EmptyRange);
        }
        UniformNaiveDateTime::build(low, high)
    }

    fn sample<R: Rng + ?Sized>(&self, rng: &mut R) -> NaiveDateTime {
        let nanos = self.low + self.inner.sample(rng) as i128;
        naive_from_nanos(nanos).expect("sampled within the naive date-time range")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Offset;
    use rand::RngCore;

    /// A small deterministic source so the tests need no entropy.
    struct Lcg(u64);

    impl Lcg {
        fn new(seed: u64) -> Lcg {
            Lcg(seed)
        }
    }

    impl RngCore for Lcg {
        fn next_u32(&mut self) -> u32 {
            self.next_u64() as u32
        }

        fn next_u64(&mut self) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            self.0
        }

        fn fill_bytes(&mut self, dst: &mut [u8]) {
            for chunk in dst.chunks_mut(8) {
                let bytes = self.next_u64().to_le_bytes();
                chunk.copy_from_slice(&bytes[..chunk.len()]);
            }
        }
    }

    #[test]
    fn generated_values_are_valid() {
        let mut rng = Lcg::new(7);
        for _ in 0..1_000 {
            let instant: Timestamp = rng.random();
            assert!(instant >= Timestamp::MIN && instant <= Timestamp::MAX);

            let date: Date = rng.random();
            assert_eq!(
                Date::from_ymd(date.year(), date.month(), date.day()),
                Some(date)
            );

            let civil: NaiveDateTime = rng.random();
            let back = civil.and_utc().to_zoned(Offset::UTC);
            assert_eq!(NaiveDateTime::new(back.date(), back.time()), civil);
            assert!(civil.time().hour() < 24);
        }
    }

    #[test]
    fn a_seed_repeats_the_sequence() {
        let mut a = Lcg::new(11);
        let mut b = Lcg::new(11);
        for _ in 0..20 {
            assert_eq!(a.random::<Timestamp>(), b.random::<Timestamp>());
            assert_eq!(a.random::<Date>(), b.random::<Date>());
            assert_eq!(a.random::<NaiveDateTime>(), b.random::<NaiveDateTime>());
        }
    }

    #[test]
    fn bounded_ranges_stay_inside() {
        let mut rng = Lcg::new(13);
        let low = Timestamp::new(1_000, 0).unwrap();
        let high = Timestamp::new(2_000, 0).unwrap();
        for _ in 0..1_000 {
            let instant: Timestamp = rng.random_range(low..=high);
            assert!(instant >= low && instant <= high);
            let instant: Timestamp = rng.random_range(low..high);
            assert!(instant >= low && instant < high);
        }
        assert_eq!(rng.random_range(low..=low), low);

        let first = Date::from_ymd(2000, 1, 1).unwrap();
        let last = Date::from_ymd(2000, 12, 31).unwrap();
        for _ in 0..1_000 {
            let date: Date = rng.random_range(first..=last);
            assert!(date >= first && date <= last);
            let date: Date = rng.random_range(first..last);
            assert!(date >= first && date < last);
        }

        // The whole supported range, inclusive at both ends.
        let _: Timestamp = rng.random_range(Timestamp::MIN..=Timestamp::MAX);
        let earliest = Date::from_days_since_epoch(MIN_DAYS).unwrap();
        let latest = Date::from_days_since_epoch(MAX_DAYS).unwrap();
        let date: Date = rng.random_range(earliest..=latest);
        assert!(date >= earliest && date <= latest);
    }

    #[test]
    fn invalid_ranges_are_rejected() {
        let low = Timestamp::new(10, 0).unwrap();
        let high = Timestamp::new(20, 0).unwrap();
        assert!(Uniform::<Timestamp>::new(high, low).is_err());
        assert!(Uniform::<Timestamp>::new(low, low).is_err());
        assert!(Uniform::<Timestamp>::new_inclusive(high, low).is_err());
        assert!(Uniform::<Timestamp>::new_inclusive(low, low).is_ok());

        let first = Date::from_ymd(2000, 1, 1).unwrap();
        let last = Date::from_ymd(2000, 1, 2).unwrap();
        assert!(Uniform::<Date>::new(last, first).is_err());
        assert!(Uniform::<Date>::new(first, first).is_err());
        assert!(Uniform::<Date>::new_inclusive(last, first).is_err());
        assert!(Uniform::<Date>::new_inclusive(first, first).is_ok());
    }

    #[test]
    fn bounded_naive_date_times_stay_inside() {
        let mut rng = Lcg::new(29);
        let first = Date::from_ymd(2000, 1, 1).unwrap();
        let last = Date::from_ymd(2000, 12, 31).unwrap();
        let low = NaiveDateTime::new(first, Time::from_hms_nano(6, 0, 0, 0).unwrap());
        let high = NaiveDateTime::new(last, Time::from_hms_nano(18, 30, 0, 999_999_999).unwrap());
        for _ in 0..1_000 {
            let instant: NaiveDateTime = rng.random_range(low..=high);
            assert!(instant >= low && instant <= high);
            let instant: NaiveDateTime = rng.random_range(low..high);
            assert!(instant >= low && instant < high);
        }
        assert_eq!(rng.random_range(low..=low), low);

        // Values on either side of midnight stay ordered.
        let before =
            NaiveDateTime::new(first, Time::from_hms_nano(23, 59, 59, 999_999_998).unwrap());
        let after = NaiveDateTime::new(
            Date::from_ymd(2000, 1, 2).unwrap(),
            Time::from_hms_nano(0, 0, 0, 1).unwrap(),
        );
        for _ in 0..1_000 {
            let instant: NaiveDateTime = rng.random_range(before..=after);
            assert!(instant >= before && instant <= after);
        }

        // The whole supported range.
        let earliest = NaiveDateTime::new(
            Date::from_days_since_epoch(MIN_DAYS).unwrap(),
            Time::from_hms_nano(0, 0, 0, 0).unwrap(),
        );
        let latest = NaiveDateTime::new(
            Date::from_days_since_epoch(MAX_DAYS).unwrap(),
            Time::from_hms_nano(23, 59, 59, 999_999_999).unwrap(),
        );
        let _: NaiveDateTime = rng.random_range(earliest..=latest);

        assert_eq!(naive_from_nanos(naive_nanos(low)), Some(low));
        assert_eq!(naive_from_nanos(naive_nanos(high)), Some(high));

        assert!(Uniform::<NaiveDateTime>::new(high, low).is_err());
        assert!(Uniform::<NaiveDateTime>::new(low, low).is_err());
        assert!(Uniform::<NaiveDateTime>::new_inclusive(high, low).is_err());
        assert!(Uniform::<NaiveDateTime>::new_inclusive(low, low).is_ok());
    }

    #[test]
    fn narrow_ranges_reach_both_ends() {
        let mut rng = Lcg::new(31);
        let low = Timestamp::new(5, 0).unwrap();
        let next = Timestamp::new(5, 1).unwrap();
        let (mut saw_low, mut saw_next) = (false, false);
        for _ in 0..200 {
            let inclusive: Timestamp = rng.random_range(low..=next);
            saw_low |= inclusive == low;
            saw_next |= inclusive == next;
            // An exclusive range of one value can only give that value.
            assert_eq!(rng.random_range(low..next), low);
        }
        assert!(saw_low && saw_next);

        let day = Date::from_ymd(2000, 1, 1).unwrap();
        let after = Date::from_ymd(2000, 1, 2).unwrap();
        let (mut saw_day, mut saw_after) = (false, false);
        for _ in 0..200 {
            let inclusive: Date = rng.random_range(day..=after);
            saw_day |= inclusive == day;
            saw_after |= inclusive == after;
            assert_eq!(rng.random_range(day..after), day);
        }
        assert!(saw_day && saw_after);

        // Exclusive bounds at the edges of the supported range.
        let earliest = Date::from_days_since_epoch(MIN_DAYS).unwrap();
        let latest = Date::from_days_since_epoch(MAX_DAYS).unwrap();
        let date: Date = rng.random_range(earliest..latest);
        assert!(date < latest);
        let _: Timestamp = rng.random_range(Timestamp::MIN..Timestamp::MAX);
        assert_eq!(
            rng.random_range(Timestamp::MAX..=Timestamp::MAX),
            Timestamp::MAX
        );
        assert_eq!(
            rng.random_range(Timestamp::MIN..=Timestamp::MIN),
            Timestamp::MIN
        );
    }

    #[test]
    fn samples_are_not_all_the_same() {
        let mut rng = Lcg::new(0x9E37_79B9_7F4A_7C15);
        let first: Timestamp = rng.random();
        let second: Timestamp = rng.random();
        assert_ne!(first, second);

        let first: Date = rng.random();
        let second: Date = rng.random();
        assert_ne!(first, second);
    }
}
