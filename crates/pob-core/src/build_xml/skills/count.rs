//! The count of a gem (`count`) or a socket group (`groupCount`). As upstream `PoB` reads it with
//! `tonumber`, a count can have a fraction, for example `1.5`.

use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::str::FromStr;

use crate::breakdown::lua_format;

/// A finite, non-negative skill count.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SkillCount(f64);

impl SkillCount {
    /// The count of a new gem.
    pub const ONE: Self = Self(1.0);

    /// Returns the count `value`, or `None` when it is negative, infinite, or `NaN`.
    #[must_use]
    pub fn new(value: f64) -> Option<Self> {
        // Adding zero turns -0 into 0, so that equal counts have equal bits.
        (value.is_finite() && value >= 0.0).then_some(Self(value + 0.0))
    }

    /// Returns the count as a number.
    #[must_use]
    pub const fn get(self) -> f64 {
        self.0
    }

    /// Formats the count as Lua `%g` does, as upstream `CopySocketGroup` writes it.
    #[must_use]
    pub fn short_text(self) -> String {
        lua_format::g(self.0)
    }
}

impl Default for SkillCount {
    fn default() -> Self {
        Self::ONE
    }
}

impl From<u32> for SkillCount {
    fn from(value: u32) -> Self {
        Self(f64::from(value))
    }
}

// The value is never `NaN`, so the equality is total.
impl Eq for SkillCount {}

impl PartialOrd for SkillCount {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for SkillCount {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.total_cmp(&other.0)
    }
}

impl Hash for SkillCount {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.to_bits().hash(state);
    }
}

/// Formats the count as Lua `tostring` does, as upstream `PoB` saves it.
impl fmt::Display for SkillCount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&lua_format::num(self.0))
    }
}

/// The error of a text that is not a non-negative number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidSkillCount;

impl fmt::Display for InvalidSkillCount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a skill count must be a finite, non-negative number")
    }
}

impl std::error::Error for InvalidSkillCount {}

impl FromStr for SkillCount {
    type Err = InvalidSkillCount;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        text.trim()
            .parse::<f64>()
            .ok()
            .and_then(Self::new)
            .ok_or(InvalidSkillCount)
    }
}

#[cfg(test)]
mod tests {
    use super::SkillCount;

    #[test]
    fn parses_whole_and_fractional_counts() {
        assert_eq!("3".parse(), Ok(SkillCount::from(3)));
        assert_eq!(" 1.5 ".parse::<SkillCount>().map(SkillCount::get), Ok(1.5));
        assert_eq!("-0".parse(), Ok(SkillCount::from(0)));
        for invalid in ["-1", "abc", "inf", "NaN", ""] {
            assert!(invalid.parse::<SkillCount>().is_err(), "{invalid}");
        }
    }

    #[test]
    fn formats_like_lua() {
        let count = |value| SkillCount::new(value).unwrap_or_default();
        assert_eq!(count(2.0).to_string(), "2");
        assert_eq!(count(1.5).to_string(), "1.5");
        assert_eq!(count(0.1 + 0.2).to_string(), "0.3");
        assert_eq!(count(1.234_567_8).to_string(), "1.2345678");
        assert_eq!(count(1.234_567_8).short_text(), "1.23457");
        assert_eq!(count(2.0).short_text(), "2");
    }
}
