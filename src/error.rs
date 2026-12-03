use core::fmt;

/// An RFC 3339 / date string failed to parse.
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
}

impl ParseError {
    pub(crate) const OUT_OF_RANGE: ParseError = ParseError(ParseErrorKind::OutOfRange);
    pub(crate) const INVALID: ParseError = ParseError(ParseErrorKind::Invalid);
    pub(crate) const TOO_SHORT: ParseError = ParseError(ParseErrorKind::TooShort);
    pub(crate) const TOO_LONG: ParseError = ParseError(ParseErrorKind::TooLong);
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self.0 {
            ParseErrorKind::OutOfRange => "input is out of range",
            ParseErrorKind::Invalid => "input contains invalid characters",
            ParseErrorKind::TooShort => "premature end of input",
            ParseErrorKind::TooLong => "trailing input",
        })
    }
}

impl std::error::Error for ParseError {}

/// A span does not fit the target type (for example a negative span into
/// [`std::time::Duration`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutOfRangeError(pub(crate) ());

impl fmt::Display for OutOfRangeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Source span is out of range for the target type")
    }
}

impl std::error::Error for OutOfRangeError {}

/// A strftime pattern is unsupported or needs a field the value does not have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatError;

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("bad or unsupported format string")
    }
}

impl std::error::Error for FormatError {}
