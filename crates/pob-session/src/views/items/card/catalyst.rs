//! The catalyst line of an item card.

use std::fmt;

/// The catalyst of an item card and its quality.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayCatalyst {
    /// Name of the catalyst, for example `Fertile`. The calculation names the catalyst of a
    /// `Quality (<descriptor> Modifiers)` line from the game data. Without it, the descriptor is
    /// the name.
    pub name: String,
    /// Quality with its sign, for example `+20%`. `None` when the text gives no quality.
    pub quality: Option<String>,
}

impl fmt::Display for DisplayCatalyst {
    /// The catalyst and its quality, for example `Fertile (+20%)`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.quality {
            Some(quality) => write!(f, "{} ({quality})", self.name),
            None => f.write_str(&self.name),
        }
    }
}
