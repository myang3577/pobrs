//! Active `ConfigSet` inputs (`ConfigTab` variables).

use std::collections::HashMap;

use pob_core::build_xml::{BuildDocument, ConfigInput};

/// Resistance penalty at the end of the campaign (`resistancePenalty` default).
/// Highest enemy level accepted from the config.
const MAX_ENEMY_LEVEL: u32 = 100;
const DEFAULT_RESISTANCE_PENALTY: f64 = -60.0;

/// Values of the active config set.
#[derive(Debug, Clone, Default)]
pub(super) struct Config {
    numbers: HashMap<String, f64>,
    bools: HashMap<String, bool>,
    texts: HashMap<String, String>,
}

impl Config {
    /// Reads the active config set. A missing set gives defaults.
    pub(super) fn from_document(doc: &BuildDocument) -> Self {
        let set = doc
            .config_sets
            .iter()
            .find(|set| set.id == doc.active_config_set)
            .or_else(|| doc.config_sets.first());
        let mut config = Self::default();
        for input in set.map_or(&[][..], |set| set.inputs.as_slice()) {
            match input {
                ConfigInput::Bool { name, value } => {
                    config.bools.insert(name.clone(), *value);
                }
                ConfigInput::Number { name, value } => {
                    config.numbers.insert(name.clone(), *value);
                }
                ConfigInput::Text { name, value } => {
                    config.texts.insert(name.clone(), value.clone());
                }
            }
        }
        config
    }

    /// Returns a number. A numeric text value is accepted.
    pub(super) fn number(&self, name: &str) -> Option<f64> {
        self.numbers
            .get(name)
            .copied()
            .or_else(|| self.texts.get(name)?.trim().parse().ok())
    }

    /// Returns a boolean.
    pub(super) fn flag(&self, name: &str) -> bool {
        self.bools.get(name).copied().unwrap_or(false)
    }

    /// Returns a text value.
    pub(super) fn text(&self, name: &str) -> Option<&str> {
        self.texts.get(name).map(String::as_str)
    }

    /// Resistance penalty added to every resistance (`resistancePenalty`).
    pub(super) fn resistance_penalty(&self) -> f64 {
        self.number("resistancePenalty")
            .unwrap_or(DEFAULT_RESISTANCE_PENALTY)
    }

    /// Enemy level override (`enemyLevel`).
    pub(super) fn enemy_level(&self) -> Option<u32> {
        let level = self.number("enemyLevel").filter(|level| *level >= 1.0)?;
        Some(
            (1..=MAX_ENEMY_LEVEL)
                .find(|n| f64::from(*n) >= level)
                .unwrap_or(MAX_ENEMY_LEVEL),
        )
    }

    /// Condition names and values from `condition*` inputs.
    pub(super) fn conditions(&self) -> impl Iterator<Item = (&str, bool)> {
        self.bools
            .iter()
            .filter_map(|(name, value)| Some((name.strip_prefix("condition")?, *value)))
    }

    /// Multiplier names and values from `multiplier*` inputs.
    pub(super) fn multipliers(&self) -> impl Iterator<Item = (&str, f64)> {
        self.numbers
            .iter()
            .filter_map(|(name, value)| Some((name.strip_prefix("multiplier")?, *value)))
    }
}
