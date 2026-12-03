use core::fmt;

/// A date, time or RFC 3339 string failed to parse.
///
/// The messages match the ones chrono produces for the same inputs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ParseError(pub(crate) ParseErrorKind);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum ParseErrorKind {
    OutOfRange,
    Invalid,
    TooShort,
    TooLong,
    Impossible,
    NotEnough,
    BadFormat,
    Unsupported,
}

impl ParseError {
    pub(crate) const OUT_OF_RANGE: ParseError = ParseError(ParseErrorKind::OutOfRange);
    pub(crate) const INVALID: ParseError = ParseError(ParseErrorKind::Invalid);
    pub(crate) const TOO_SHORT: ParseError = ParseError(ParseErrorKind::TooShort);
    pub(crate) const TOO_LONG: ParseError = ParseError(ParseErrorKind::TooLong);
    pub(crate) const IMPOSSIBLE: ParseError = ParseError(ParseErrorKind::Impossible);
    pub(crate) const NOT_ENOUGH: ParseError = ParseError(ParseErrorKind::NotEnough);
    pub(crate) const BAD_FORMAT: ParseError = ParseError(ParseErrorKind::BadFormat);
    pub(crate) const UNSUPPORTED: ParseError = ParseError(ParseErrorKind::Unsupported);

    /// Whether the error is a format specifier that kaal's parser does not
    /// support (chrono would accept some of these). Every other error carries
    /// the same message chrono gives.
    pub fn is_unsupported_specifier(&self) -> bool {
        self.0 == ParseErrorKind::Unsupported
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self.0 {
            ParseErrorKind::OutOfRange => "input is out of range",
            ParseErrorKind::Invalid => "input contains invalid characters",
            ParseErrorKind::TooShort => "premature end of input",
            ParseErrorKind::TooLong => "trailing input",
            ParseErrorKind::Impossible => "no possible date and time matching input",
            ParseErrorKind::NotEnough => "input is not enough for unique date and time",
            ParseErrorKind::BadFormat => "bad or unsupported format string",
            ParseErrorKind::Unsupported => "format specifier not supported by kaal's parser",
        })
    }
}

impl core::error::Error for ParseError {}

/// A span does not fit the target type (for example a negative span into
/// `std::time::Duration`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutOfRangeError(pub(crate) ());

impl fmt::Display for OutOfRangeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Source span is out of range for the target type")
    }
}

impl core::error::Error for OutOfRangeError {}

/// An ISO 8601 duration string failed to parse as a [`Span`](crate::Span).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SpanParseError(pub(crate) SpanParseErrorKind);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum SpanParseErrorKind {
    MissingDesignator,
    MissingComponent,
    MissingNumber,
    MissingUnit,
    MissingT,
    UnsupportedUnit,
    OutOfOrder,
    WeekAlone,
    FractionNotLast,
    InvalidCharacter,
    OutOfRange,
}

impl SpanParseError {
    pub(crate) const MISSING_DESIGNATOR: SpanParseError =
        SpanParseError(SpanParseErrorKind::MissingDesignator);
    pub(crate) const MISSING_COMPONENT: SpanParseError =
        SpanParseError(SpanParseErrorKind::MissingComponent);
    pub(crate) const MISSING_NUMBER: SpanParseError =
        SpanParseError(SpanParseErrorKind::MissingNumber);
    pub(crate) const MISSING_UNIT: SpanParseError = SpanParseError(SpanParseErrorKind::MissingUnit);
    pub(crate) const MISSING_T: SpanParseError = SpanParseError(SpanParseErrorKind::MissingT);
    pub(crate) const UNSUPPORTED_UNIT: SpanParseError =
        SpanParseError(SpanParseErrorKind::UnsupportedUnit);
    pub(crate) const OUT_OF_ORDER: SpanParseError = SpanParseError(SpanParseErrorKind::OutOfOrder);
    pub(crate) const WEEK_ALONE: SpanParseError = SpanParseError(SpanParseErrorKind::WeekAlone);
    pub(crate) const FRACTION_NOT_LAST: SpanParseError =
        SpanParseError(SpanParseErrorKind::FractionNotLast);
    pub(crate) const INVALID_CHARACTER: SpanParseError =
        SpanParseError(SpanParseErrorKind::InvalidCharacter);
    pub(crate) const OUT_OF_RANGE: SpanParseError = SpanParseError(SpanParseErrorKind::OutOfRange);

    /// Whether the duration is well formed but does not fit a
    /// [`Span`](crate::Span).
    pub fn is_out_of_range(&self) -> bool {
        self.0 == SpanParseErrorKind::OutOfRange
    }
}

impl fmt::Display for SpanParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self.0 {
            SpanParseErrorKind::MissingDesignator => "an ISO 8601 duration must start with `P`",
            SpanParseErrorKind::MissingComponent => "the ISO 8601 duration has no components",
            SpanParseErrorKind::MissingNumber => "expected a number in the ISO 8601 duration",
            SpanParseErrorKind::MissingUnit => "expected a unit after the number",
            SpanParseErrorKind::MissingT => "time components need a `T` before them",
            SpanParseErrorKind::UnsupportedUnit => {
                "ISO 8601 years and months are not supported; use weeks or days"
            }
            SpanParseErrorKind::OutOfOrder => "ISO 8601 components are repeated or out of order",
            SpanParseErrorKind::WeekAlone => "a week duration cannot combine with other components",
            SpanParseErrorKind::FractionNotLast => {
                "only the smallest component of an ISO 8601 duration may have a fraction"
            }
            SpanParseErrorKind::InvalidCharacter => "invalid character in the ISO 8601 duration",
            SpanParseErrorKind::OutOfRange => "duration is out of range for a span",
        })
    }
}

impl core::error::Error for SpanParseError {}

/// A strftime pattern is unsupported or needs a field the value does not have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatError;

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("bad or unsupported format string")
    }
}

impl core::error::Error for FormatError {}
