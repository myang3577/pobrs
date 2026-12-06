//! Typed lookup of the inputs of one config set.

use std::collections::HashMap;

use pob_core::build_xml::{ConfigInput, ConfigSet};

use super::normalize_boss_tier;

/// Typed lookup of the inputs of one config set.
#[derive(Debug, Default)]
pub(in crate::calc) struct ConfigView {
    pub(super) numbers: HashMap<String, f64>,
    pub(super) bools: HashMap<String, bool>,
    pub(super) strings: HashMap<String, String>,
}

fn uses_count_placeholder(name: &str) -> bool {
    name.starts_with("multiplier") || name == "conditionCorruptingCryStages"
}

/// `countAllowZero` inputs keep an explicit zero (`ConfigOptions.lua`).
const ALLOW_ZERO_COUNTS: [&str; 5] = [
    "multiplierBoltsReloadedPer6Seconds",
    "multiplierBoltsReloadedPer8Seconds",
    "multiplierImpalesOnEnemy",
    "multiplierNearbyRareOrUniqueEnemies",
    "multiplierWitheredStackCountSelf",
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
        if let Some(text) = set.and_then(ConfigSet::effective_custom_mods) {
            view.strings.insert("customMods".to_owned(), text);
        }
        view
    }

    /// Applies the placeholder of a missing input when it is non-zero. A zero `count` input
    /// takes it as well, but a zero `countAllowZero` input stays (`ConfigTab.lua:1183`).
    fn apply_placeholders(&mut self, set: Option<&ConfigSet>) {
        for input in set.into_iter().flat_map(|set| &set.placeholders) {
            let ConfigInput::Number { name, value } = input else {
                continue;
            };
            if !uses_count_placeholder(name) || *value == 0.0 {
                continue;
            }
            let entry = self.numbers.entry(name.clone()).or_insert(*value);
            if *entry == 0.0 && !ALLOW_ZERO_COUNTS.contains(&name.as_str()) {
                *entry = *value;
            }
        }
    }

    /// Returns a number input.
    pub(in crate::calc) fn number(&self, name: &str) -> Option<f64> {
        self.numbers.get(name).copied()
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
