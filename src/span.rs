#[cfg(feature = "std")]
use crate::error::OutOfRangeError;
use core::fmt;
use core::iter::Sum;
use core::ops::{Add, AddAssign, Div, Mul, Neg, Sub, SubAssign};

const NANOS_PER_MILLI: i128 = 1_000_000;
const NANOS_PER_SEC: i128 = 1_000_000_000;
/// Same bound as chrono's `TimeDelta`: `i64::MAX` milliseconds either way.
const MAX_NANOS: i128 = i64::MAX as i128 * NANOS_PER_MILLI;

/// Rounds `nanos` to a multiple of `unit`: nearest with halves away from zero,
/// or toward zero when `round` is false. `None` for a zero unit.
pub(crate) fn round_nanos(nanos: i128, unit: Span, round: bool) -> Option<i128> {
    let unit = unit.total_nanos().abs();
    if unit == 0 {
        return None;
    }
    let quotient = nanos / unit;
    let remainder = nanos % unit;
    let magnitude = quotient.abs() * unit
        + if round && remainder.abs() * 2 >= unit {
            unit
        } else {
            0
        };
    Some(if nanos < 0 { -magnitude } else { magnitude })
}

/// A signed length of time with nanosecond resolution.
///
/// The range is `±i64::MAX` milliseconds, the same as chrono's `TimeDelta`,
/// so constructors that overflow there panic (the `try_*` forms return `None`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Span {
    nanos: i128,
}

impl Span {
    /// The zero-length span.
    pub const ZERO: Span = Span { nanos: 0 };
    /// The longest positive span: `i64::MAX` milliseconds.
    pub const MAX: Span = Span { nanos: MAX_NANOS };
    /// The longest negative span.
    pub const MIN: Span = Span { nanos: -MAX_NANOS };

    pub(crate) fn from_total_nanos(nanos: i128) -> Option<Span> {
        if (-MAX_NANOS..=MAX_NANOS).contains(&nanos) {
            Some(Span { nanos })
        } else {
            None
        }
    }

    pub(crate) const fn total_nanos(self) -> i128 {
        self.nanos
    }

    fn scaled(n: i64, unit: i128) -> Option<Span> {
        Span::from_total_nanos(n as i128 * unit)
    }

    /// `secs` whole seconds plus `nanos` nanoseconds (both may be negative).
    pub fn new(secs: i64, nanos: i32) -> Option<Span> {
        Span::from_total_nanos(secs as i128 * NANOS_PER_SEC + nanos as i128)
    }

    /// The zero-length span.
    pub const fn zero() -> Span {
        Span::ZERO
    }

    /// Weeks. Panics when out of range; see [`Span::try_weeks`].
    pub fn weeks(n: i64) -> Span {
        Span::try_weeks(n).expect("Span::weeks out of bounds")
    }
    /// Days. Panics when out of range; see [`Span::try_days`].
    pub fn days(n: i64) -> Span {
        Span::try_days(n).expect("Span::days out of bounds")
    }
    /// Hours. Panics when out of range; see [`Span::try_hours`].
    pub fn hours(n: i64) -> Span {
        Span::try_hours(n).expect("Span::hours out of bounds")
    }
    /// Minutes. Panics when out of range; see [`Span::try_minutes`].
    pub fn minutes(n: i64) -> Span {
        Span::try_minutes(n).expect("Span::minutes out of bounds")
    }
    /// Seconds. Panics when out of range; see [`Span::try_seconds`].
    pub fn seconds(n: i64) -> Span {
        Span::try_seconds(n).expect("Span::seconds out of bounds")
    }
    /// Milliseconds. Panics for `i64::MIN`, which is one below [`Span::MIN`].
    pub fn milliseconds(n: i64) -> Span {
        Span::try_milliseconds(n).expect("Span::milliseconds out of bounds")
    }
    /// Microseconds (always in range).
    pub fn microseconds(n: i64) -> Span {
        Span::scaled(n, 1000).expect("i64 microseconds are always in range")
    }
    /// Nanoseconds (always in range).
    pub fn nanoseconds(n: i64) -> Span {
        Span { nanos: n as i128 }
    }

    /// Weeks, or `None` when out of range.
    pub fn try_weeks(n: i64) -> Option<Span> {
        Span::scaled(n, 604_800 * NANOS_PER_SEC)
    }
    /// Days, or `None` when out of range.
    pub fn try_days(n: i64) -> Option<Span> {
        Span::scaled(n, 86_400 * NANOS_PER_SEC)
    }
    /// Hours, or `None` when out of range.
    pub fn try_hours(n: i64) -> Option<Span> {
        Span::scaled(n, 3600 * NANOS_PER_SEC)
    }
    /// Minutes, or `None` when out of range.
    pub fn try_minutes(n: i64) -> Option<Span> {
        Span::scaled(n, 60 * NANOS_PER_SEC)
    }
    /// Seconds, or `None` when out of range.
    pub fn try_seconds(n: i64) -> Option<Span> {
        Span::scaled(n, NANOS_PER_SEC)
    }
    /// Milliseconds, or `None` for `i64::MIN`.
    pub fn try_milliseconds(n: i64) -> Option<Span> {
        Span::scaled(n, NANOS_PER_MILLI)
    }

    /// Whole weeks, truncated toward zero.
    pub fn num_weeks(&self) -> i64 {
        self.num_days() / 7
    }
    /// Whole days, truncated toward zero.
    pub fn num_days(&self) -> i64 {
        self.num_seconds() / 86_400
    }
    /// Whole hours, truncated toward zero.
    pub fn num_hours(&self) -> i64 {
        self.num_seconds() / 3600
    }
    /// Whole minutes, truncated toward zero.
    pub fn num_minutes(&self) -> i64 {
        self.num_seconds() / 60
    }
    /// Whole seconds, truncated toward zero.
    pub fn num_seconds(&self) -> i64 {
        (self.nanos / NANOS_PER_SEC) as i64
    }
    /// Whole milliseconds, truncated toward zero.
    pub fn num_milliseconds(&self) -> i64 {
        (self.nanos / NANOS_PER_MILLI) as i64
    }
    /// Whole microseconds, truncated toward zero; `None` when it overflows `i64`.
    pub fn num_microseconds(&self) -> Option<i64> {
        i64::try_from(self.nanos / 1000).ok()
    }
    /// Nanoseconds; `None` when it overflows `i64`.
    pub fn num_nanoseconds(&self) -> Option<i64> {
        i64::try_from(self.nanos).ok()
    }
    /// The sub-second part, with the same sign as the span.
    pub fn subsec_nanos(&self) -> i32 {
        (self.nanos % NANOS_PER_SEC) as i32
    }

    /// True for a zero-length span.
    pub fn is_zero(&self) -> bool {
        self.nanos == 0
    }
    /// True when the span is below zero.
    pub fn is_negative(&self) -> bool {
        self.nanos < 0
    }
    /// The absolute value.
    pub fn abs(self) -> Span {
        Span {
            nanos: self.nanos.abs(),
        }
    }

    /// Sum, or `None` on overflow.
    pub fn checked_add(self, rhs: Span) -> Option<Span> {
        Span::from_total_nanos(self.nanos + rhs.nanos)
    }
    /// Difference, or `None` on overflow.
    pub fn checked_sub(self, rhs: Span) -> Option<Span> {
        Span::from_total_nanos(self.nanos - rhs.nanos)
    }

    /// Rounds to the nearest multiple of `unit`, halves away from zero.
    ///
    /// `None` when `unit` is zero or the rounded value does not fit a span. A
    /// negative unit is used as its magnitude, so the result is a multiple of
    /// it either way.
    pub fn duration_round(self, unit: Span) -> Option<Span> {
        Span::from_total_nanos(round_nanos(self.nanos, unit, true)?)
    }

    /// Truncates to a multiple of `unit`, toward zero.
    ///
    /// `None` when `unit` is zero. A negative unit is used as its magnitude.
    pub fn duration_trunc(self, unit: Span) -> Option<Span> {
        Span::from_total_nanos(round_nanos(self.nanos, unit, false)?)
    }

    /// Converts from `std::time::Duration`; fails above [`Span::MAX`].
    #[cfg(feature = "std")]
    pub fn from_std(d: std::time::Duration) -> Result<Span, OutOfRangeError> {
        Span::from_total_nanos(d.as_nanos() as i128).ok_or(OutOfRangeError(()))
    }
    /// Converts to `std::time::Duration`; fails for negative spans.
    #[cfg(feature = "std")]
    pub fn to_std(&self) -> Result<std::time::Duration, OutOfRangeError> {
        if self.nanos < 0 {
            return Err(OutOfRangeError(()));
        }
        Ok(std::time::Duration::new(
            (self.nanos / NANOS_PER_SEC) as u64,
            (self.nanos % NANOS_PER_SEC) as u32,
        ))
    }

    /// `(secs, nanos)` with `nanos` in `0..1_000_000_000` (floor division).
    pub(crate) fn floor_parts(&self) -> (i64, u32) {
        (
            self.nanos.div_euclid(NANOS_PER_SEC) as i64,
            self.nanos.rem_euclid(NANOS_PER_SEC) as u32,
        )
    }
}

impl Add for Span {
    type Output = Span;
    fn add(self, rhs: Span) -> Span {
        self.checked_add(rhs).expect("`Span + Span` overflowed")
    }
}
impl Sub for Span {
    type Output = Span;
    fn sub(self, rhs: Span) -> Span {
        self.checked_sub(rhs).expect("`Span - Span` overflowed")
    }
}
impl AddAssign for Span {
    fn add_assign(&mut self, rhs: Span) {
        *self = *self + rhs;
    }
}
impl SubAssign for Span {
    fn sub_assign(&mut self, rhs: Span) {
        *self = *self - rhs;
    }
}
impl Neg for Span {
    type Output = Span;
    fn neg(self) -> Span {
        Span { nanos: -self.nanos }
    }
}
impl Mul<i32> for Span {
    type Output = Span;
    fn mul(self, rhs: i32) -> Span {
        Span::from_total_nanos(self.nanos * rhs as i128).expect("`Span * i32` overflowed")
    }
}
impl Div<i32> for Span {
    type Output = Span;
    fn div(self, rhs: i32) -> Span {
        assert!(rhs != 0, "`i32` is zero");
        // Same rounding as chrono: divide the seconds, then the sub-second part, then carry.
        let (secs, nanos) = self.floor_parts();
        let (secs, nanos) = (secs, nanos as i32);
        let r = rhs as i64;
        let quot = secs / r;
        let extra = (secs % r) * 1_000_000_000 / r;
        let nanos = nanos / rhs + extra as i32;
        let (quot, nanos) = match nanos {
            i32::MIN..=-1 => (quot - 1, nanos + 1_000_000_000),
            1_000_000_000..=i32::MAX => (quot + 1, nanos - 1_000_000_000),
            _ => (quot, nanos),
        };
        Span::from_total_nanos(quot as i128 * NANOS_PER_SEC + nanos as i128)
            .expect("`Span / i32` out of range")
    }
}
impl Sum for Span {
    fn sum<I: Iterator<Item = Span>>(iter: I) -> Span {
        iter.fold(Span::ZERO, |a, b| a + b)
    }
}
impl<'a> Sum<&'a Span> for Span {
    fn sum<I: Iterator<Item = &'a Span>>(iter: I) -> Span {
        iter.fold(Span::ZERO, |a, b| a + *b)
    }
}

impl fmt::Display for Span {
    /// ISO 8601 duration, in the same form chrono prints (`PT1.5S`, `-PT3S`, `P0D`).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.nanos < 0 { "-" } else { "" };
        write!(f, "{sign}P")?;
        let abs = self.nanos.unsigned_abs();
        if abs == 0 {
            return f.write_str("0D");
        }
        let secs = abs / NANOS_PER_SEC as u128;
        let mut frac = (abs % NANOS_PER_SEC as u128) as u32;
        write!(f, "T{secs}")?;
        if frac > 0 {
            let mut figures = 9usize;
            while frac % 10 == 0 {
                frac /= 10;
                figures -= 1;
            }
            write!(f, ".{frac:0figures$}")?;
        }
        f.write_str("S")
    }
}

impl fmt::Debug for Span {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rand64(state: &mut u64) -> u64 {
        *state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        *state
    }

    fn rand128(state: &mut u64) -> i128 {
        ((rand64(state) as i128) << 64) | rand64(state) as i128
    }

    /// The multiple of `u` nearest to `x`, halves away from zero.
    fn nearest_multiple(x: i128, u: i128) -> i128 {
        let below = x.div_euclid(u) * u;
        let above = below + u;
        match (x - below).cmp(&(above - x)) {
            core::cmp::Ordering::Less => below,
            core::cmp::Ordering::Greater => above,
            core::cmp::Ordering::Equal if x >= 0 => above,
            core::cmp::Ordering::Equal => below,
        }
    }

    #[test]
    fn rounding_invariants_hold() {
        let mut state = 0x1234_5678_9ABC_DEF0;
        let max = Span::MAX.nanos;
        for _ in 0..100_000 {
            let x = rand128(&mut state).rem_euclid(2 * max + 1) - max;
            let unit = Span {
                nanos: rand128(&mut state).rem_euclid(max) + 1,
            };
            let span = Span { nanos: x };
            let u = unit.nanos;

            let truncated = span
                .duration_trunc(unit)
                .expect("truncation never leaves the range");
            let t = truncated.nanos;
            assert_eq!(t % u, 0, "trunc({x}, {u}) = {t} is not a multiple");
            assert!((x - t).abs() < u, "trunc({x}, {u}) = {t} is a unit away");
            assert!(
                t.abs() <= x.abs(),
                "trunc({x}, {u}) = {t} moved away from zero"
            );
            assert_eq!(truncated.duration_trunc(unit), Some(truncated));
            assert_eq!(truncated.duration_round(unit), Some(truncated));
            assert_eq!(
                Span { nanos: -x }.duration_trunc(unit),
                Some(Span { nanos: -t }),
                "truncation must be sign-symmetric"
            );

            match span.duration_round(unit) {
                Some(rounded) => {
                    let r = rounded.nanos;
                    assert_eq!(r % u, 0, "round({x}, {u}) = {r} is not a multiple");
                    assert!(
                        (r - x).abs() * 2 <= u,
                        "round({x}, {u}) = {r} is over half a unit away"
                    );
                    assert_eq!(rounded.duration_round(unit), Some(rounded));
                    assert_eq!(rounded.duration_trunc(unit), Some(rounded));
                    assert_eq!(
                        Span { nanos: -x }.duration_round(unit),
                        Some(Span { nanos: -r }),
                        "rounding must be sign-symmetric"
                    );
                    if (r - x).abs() * 2 == u {
                        let below = x.div_euclid(u) * u;
                        assert_eq!(r, if x >= 0 { below + u } else { below });
                    }
                }
                None => {
                    let nearest = nearest_multiple(x, u);
                    assert!(
                        nearest < -max || nearest > max,
                        "round({x}, {u}) returned None but {nearest} is representable"
                    );
                }
            }
        }
    }

    #[test]
    fn truncation_toward_zero() {
        let s = Span::milliseconds(-1500);
        assert_eq!(s.num_seconds(), -1);
        assert_eq!(s.num_milliseconds(), -1500);
        assert_eq!(s.subsec_nanos(), -500_000_000);
        assert_eq!(s.floor_parts(), (-2, 500_000_000));
    }

    #[test]
    fn bounds() {
        assert!(Span::try_hours(i64::MAX).is_none());
        assert!(Span::try_days(106_751_991_167).is_some());
        assert_eq!(Span::MAX.num_milliseconds(), i64::MAX);
        assert!(Span::MAX.checked_add(Span::nanoseconds(1)).is_none());
    }

    #[cfg(feature = "std")]
    #[test]
    fn std_conversions() {
        let d = std::time::Duration::new(5, 7);
        assert_eq!(Span::from_std(d).unwrap().to_std().unwrap(), d);
        assert!(Span::seconds(-1).to_std().is_err());
        assert!(Span::from_std(std::time::Duration::MAX).is_err());
    }

    #[test]
    fn rounding_and_truncation() {
        let sec = Span::seconds(1);
        assert_eq!(
            Span::milliseconds(1500).duration_round(sec),
            Some(Span::seconds(2))
        );
        assert_eq!(
            Span::milliseconds(2500).duration_round(sec),
            Some(Span::seconds(3))
        );
        assert_eq!(
            Span::milliseconds(-1500).duration_round(sec),
            Some(Span::seconds(-2))
        );
        assert_eq!(
            Span::milliseconds(-2500).duration_round(sec),
            Some(Span::seconds(-3))
        );
        assert_eq!(
            Span::milliseconds(1499).duration_round(sec),
            Some(Span::seconds(1))
        );
        assert_eq!(
            Span::milliseconds(-1499).duration_round(sec),
            Some(Span::seconds(-1))
        );
        assert_eq!(
            Span::seconds(90).duration_round(Span::minutes(1)),
            Some(Span::minutes(2))
        );
        assert_eq!(
            Span::milliseconds(1500).duration_trunc(sec),
            Some(Span::seconds(1))
        );
        assert_eq!(
            Span::milliseconds(-1500).duration_trunc(sec),
            Some(Span::seconds(-1))
        );
        assert_eq!(
            Span::seconds(90).duration_trunc(Span::minutes(1)),
            Some(Span::minutes(1))
        );
        assert_eq!(
            Span::seconds(-90).duration_trunc(Span::minutes(1)),
            Some(Span::minutes(-1))
        );
        assert_eq!(
            Span::milliseconds(500).duration_round(sec),
            Some(Span::seconds(1))
        );
        assert_eq!(
            Span::milliseconds(-500).duration_round(sec),
            Some(Span::seconds(-1))
        );
        assert_eq!(Span::seconds(1).duration_round(Span::ZERO), None);
        assert_eq!(Span::seconds(1).duration_trunc(Span::ZERO), None);
        assert_eq!(
            Span::milliseconds(1500).duration_round(Span::seconds(-1)),
            Some(Span::seconds(2))
        );
        // `MAX` is 7 ns past a multiple of 9, so rounding up leaves the range
        // while truncating stays inside it.
        assert_eq!(Span::MAX.duration_round(Span::nanoseconds(9)), None);
        let truncated = Span::MAX.duration_trunc(Span::nanoseconds(9)).unwrap();
        assert_eq!(
            Span::MAX.checked_sub(truncated).unwrap().num_nanoseconds(),
            Some(7)
        );
    }

    #[test]
    fn display_iso() {
        assert_eq!(Span::ZERO.to_string(), "P0D");
        assert_eq!(Span::milliseconds(1500).to_string(), "PT1.5S");
        assert_eq!(Span::milliseconds(-1500).to_string(), "-PT1.5S");
    }
}
