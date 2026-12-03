//! Result types of the calculation.

use std::collections::BTreeMap;

/// Calculated stats, keyed by the upstream `mainOutput` stat name.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CalcOutput {
    /// Numeric stats, for example `Life`.
    pub numbers: BTreeMap<String, f64>,
    /// Boolean stats, for example `ChaosInoculation`.
    pub flags: BTreeMap<String, bool>,
    /// Text stats.
    pub strings: BTreeMap<String, String>,
}

impl CalcOutput {
    /// Returns a numeric stat.
    #[must_use]
    pub fn number(&self, name: &str) -> Option<f64> {
        self.numbers.get(name).copied()
    }

    /// Returns a boolean stat.
    #[must_use]
    pub fn flag(&self, name: &str) -> Option<bool> {
        self.flags.get(name).copied()
    }

    /// Returns a text stat.
    #[must_use]
    pub fn text(&self, name: &str) -> Option<&str> {
        self.strings.get(name).map(String::as_str)
    }

    /// Sets a numeric stat, removing any previous entry if `value` is not finite.
    pub fn set(&mut self, name: &str, value: f64) {
        if value.is_finite() {
            self.numbers.insert(name.to_owned(), value);
        } else {
            self.numbers.remove(name);
        }
    }

    /// Sets a boolean stat.
    pub fn set_flag(&mut self, name: &str, value: bool) {
        self.flags.insert(name.to_owned(), value);
    }

    /// Sets a text stat.
    pub fn set_text(&mut self, name: &str, value: &str) {
        self.strings.insert(name.to_owned(), value.to_owned());
    }

    /// Returns the number of stats of every type.
    #[must_use]
    pub fn len(&self) -> usize {
        self.numbers.len() + self.flags.len() + self.strings.len()
    }

    /// Returns `true` when no stat is set.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Output of [`calculate_build`](super::calculate_build).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CalcResult {
    /// Calculated stats.
    pub output: CalcOutput,
    /// Messages about input that the calculation could not use.
    pub warnings: Vec<String>,
}
