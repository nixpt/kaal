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

/// A strftime pattern is unsupported or needs a field the value does not have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatError;

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("bad or unsupported format string")
    }
}

impl core::error::Error for FormatError {}
