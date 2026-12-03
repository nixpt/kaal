use core::fmt;

/// A fixed offset from UTC, in seconds east, strictly inside ±24 h.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Offset {
    secs: i32,
}

impl Offset {
    /// UTC itself.
    pub const UTC: Offset = Offset { secs: 0 };

    /// Seconds east of UTC; `None` unless `-86_400 < secs < 86_400`.
    pub const fn east(secs: i32) -> Option<Offset> {
        if secs > -86_400 && secs < 86_400 {
            Some(Offset { secs })
        } else {
            None
        }
    }

    /// Seconds west of UTC; `None` unless `-86_400 < secs < 86_400`.
    pub const fn west(secs: i32) -> Option<Offset> {
        Offset::east(-secs)
    }

    /// Seconds east of UTC.
    pub const fn as_secs(self) -> i32 {
        self.secs
    }

    /// True for the zero offset.
    pub const fn is_utc(self) -> bool {
        self.secs == 0
    }

    /// Writes `+HH:MM` (seconds are rounded to the nearest minute), or `Z`
    /// for zero when `zulu` is set.
    pub(crate) fn write_hhmm(self, w: &mut dyn fmt::Write, colon: bool, zulu: bool) -> fmt::Result {
        if zulu && self.secs == 0 {
            return w.write_char('Z');
        }
        let (sign, abs) = if self.secs < 0 {
            ('-', -self.secs)
        } else {
            ('+', self.secs)
        };
        let minutes = (abs + 30) / 60;
        write!(w, "{sign}{:02}", minutes / 60)?;
        if colon {
            w.write_char(':')?;
        }
        write!(w, "{:02}", minutes % 60)
    }

    /// `+HH:MM`, with `:SS` appended when the offset has a seconds part.
    pub(crate) fn write_display(self, w: &mut dyn fmt::Write) -> fmt::Result {
        let (sign, abs) = if self.secs < 0 {
            ('-', -self.secs)
        } else {
            ('+', self.secs)
        };
        write!(w, "{sign}{:02}:{:02}", abs / 3600, abs / 60 % 60)?;
        if abs % 60 != 0 {
            write!(w, ":{:02}", abs % 60)?;
        }
        Ok(())
    }

    /// `+HH:MM:SS` always.
    pub(crate) fn write_hhmmss(self, w: &mut dyn fmt::Write) -> fmt::Result {
        let (sign, abs) = if self.secs < 0 {
            ('-', -self.secs)
        } else {
            ('+', self.secs)
        };
        write!(
            w,
            "{sign}{:02}:{:02}:{:02}",
            abs / 3600,
            abs / 60 % 60,
            abs % 60
        )
    }
}

impl fmt::Display for Offset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.write_display(f)
    }
}

impl fmt::Debug for Offset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.write_display(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn range() {
        assert!(Offset::east(86_399).is_some());
        assert!(Offset::east(86_400).is_none());
        assert!(Offset::west(-86_400).is_none());
        assert_eq!(Offset::west(3600).unwrap().as_secs(), -3600);
    }

    #[test]
    fn display() {
        assert_eq!(Offset::east(19_800).unwrap().to_string(), "+05:30");
        assert_eq!(Offset::east(-3600).unwrap().to_string(), "-01:00");
        assert_eq!(Offset::east(3601).unwrap().to_string(), "+01:00:01");
    }
}
