//! Calculation errors.

use std::fmt;

use super::Poe1CalcOutput;

/// Result of [`calculate_build`](super::calculate_build).
pub type CalcResult = Result<Poe1CalcOutput, CalcError>;

/// Reason a build cannot be calculated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CalcError {
    /// The document belongs to another game.
    WrongGame,
    /// The build has no passive tree spec.
    NoTreeSpec,
    /// No class in the passive tree matches the build.
    UnknownClass(String),
    /// The lookup table of a timeless jewel of the build cannot be read.
    TimelessTable(String),
}

impl fmt::Display for CalcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WrongGame => f.write_str("build is not a PoE 1 build"),
            Self::NoTreeSpec => f.write_str("build has no passive tree spec"),
            Self::UnknownClass(name) => write!(f, "unknown class '{name}'"),
            Self::TimelessTable(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for CalcError {}
