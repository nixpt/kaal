//! A count of whole months, shared by the month-arithmetic methods.

/// A number of whole calendar months.
///
/// The count is unsigned: the direction comes from the method it is passed to,
/// [`checked_add_months`](crate::Date::checked_add_months) or
/// [`checked_sub_months`](crate::Date::checked_sub_months). The type exists for
/// the chrono-shaped [`compat`](crate::compat) API; native kaal methods take a
/// plain `i64` count, like [`Date::checked_add_days`](crate::Date::checked_add_days).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Months(u32);

impl Months {
    /// A span of `num` months.
    pub const fn new(num: u32) -> Months {
        Months(num)
    }

    /// The number of months, without a sign.
    pub const fn as_u32(&self) -> u32 {
        self.0
    }
}
