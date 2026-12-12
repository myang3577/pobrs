//! Typed lookup of the inputs of one config set.

use std::collections::HashMap;

use pob_core::build_xml::{ConfigInput, ConfigSet};

use super::normalize_boss_tier;

/// Typed lookup of the inputs of one config set.
#[derive(Debug, Clone, Default)]
pub(in crate::calc) struct ConfigView {
    pub(super) numbers: HashMap<String, f64>,
    pub(super) bools: HashMap<String, bool>,
    pub(super) strings: HashMap<String, String>,
    /// Custom modifier text by the source of its modifiers.
    pub(super) custom_mods: Vec<(String, String)>,
}

/// `count` and `countAllowZero` options (`ConfigOptions.lua`) whose inputs and placeholders
/// the view resolves.
fn uses_count_placeholder(name: &str) -> bool {
    name.starts_with("multiplier")
        || name == "conditionCorruptingCryStages"
        || ALLOW_ZERO_COUNTS.contains(&name)
}

/// `countAllowZero` inputs keep an explicit zero (`ConfigOptions.lua`).
const ALLOW_ZERO_COUNTS: [&str; 6] = [
    "multiplierBoltsReloadedPer6Seconds",
    "multiplierBoltsReloadedPer8Seconds",
    "multiplierImpalesOnEnemy",
    "multiplierNearbyRareOrUniqueEnemies",
    "multiplierWitheredStackCountSelf",
    "sigilOfPowerStages",
];

impl ConfigView {
    /// Reads the inputs of `set`.
    pub(in crate::calc) fn new(set: Option<&ConfigSet>) -> Self {
        let mut view = Self::default();
        for input in set.into_iter().flat_map(|set| &set.inputs) {
            match input {
                ConfigInput::Number { name, value } => {
                    view.numbers.insert(name.clone(), *value);
                }
                ConfigInput::Bool { name, value } => {
                    view.bools.insert(name.clone(), *value);
                }
                ConfigInput::Text { name, value } => {
                    let normalized = if name == "enemyIsBoss" {
                        normalize_boss_tier(value).to_owned()
                    } else {
                        value.clone()
                    };
                    view.strings.insert(name.clone(), normalized);
                }
            }
        }
        view.apply_placeholders(set);
        view.custom_mods = set.map_or_else(Vec::new, ConfigSet::custom_mod_sources);
        view
    }

    /// Resolves `count` options like `ConfigTab.lua:1183-1187`: a zero `count` input or
    /// placeholder does not apply, and a `countAllowZero` input or placeholder applies as is. A
    /// missing or skipped input takes the placeholder.
    fn apply_placeholders(&mut self, set: Option<&ConfigSet>) {
        let applies = |name: &str, value: f64| value != 0.0 || ALLOW_ZERO_COUNTS.contains(&name);
        self.numbers
            .retain(|name, value| !uses_count_placeholder(name) || applies(name, *value));
        for input in set.into_iter().flat_map(|set| &set.placeholders) {
            let ConfigInput::Number { name, value } = input else {
                continue;
            };
            if uses_count_placeholder(name) && applies(name, *value) {
                self.numbers.entry(name.clone()).or_insert(*value);
            }
        }
    }

    /// Returns a number input.
    pub(in crate::calc) fn number(&self, name: &str) -> Option<f64> {
        self.numbers.get(name).copied()
    }

    /// Sets the value of a number that has no input.
    pub(super) fn set_default(&mut self, name: &str, value: f64) {
        self.numbers.entry(name.to_owned()).or_insert(value);
    }

    /// Returns a boolean input. A missing input is `None`.
    pub(in crate::calc) fn flag(&self, name: &str) -> Option<bool> {
        self.bools.get(name).copied()
    }

    /// Returns a text input.
    pub(in crate::calc) fn text(&self, name: &str) -> Option<&str> {
        self.strings.get(name).map(String::as_str)
    }
}
