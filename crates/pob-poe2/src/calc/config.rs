//! Config set inputs (`ConfigOptions.lua` upstream): quest rewards, conditions, and charges.

use std::collections::HashMap;

use pob_core::build_xml::{ConfigInput, ConfigSet};
use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModType};

use super::setup::Env;

/// Quest rewards that are on by default: config key and the reward line.
const DEFAULT_QUESTS: &[(&str, &str)] = &[
    ("questAct 1ClearfellBeira", "+10% to Cold Resistance"),
    ("questAct 1FreythornKing In The Mists", "+30 to Spirit"),
    ("questAct 1Ogham ManorCandlemass", "+20 to maximum Life"),
    (
        "questAct 2Spires of DesharSisters of Garukhan Shrine",
        "+10% to Lightning Resistance",
    ),
    ("questAct 3Azak BogIgnagduk", "+30 to Spirit"),
    (
        "questAct 3Jiquani's MachinariumBlackjaw",
        "+10% to Fire Resistance",
    ),
    (
        "questAct 4Eye of HinekoraSilent Hall",
        "5% increased Maximum Mana",
    ),
    (
        "questInterlude 2Khari CrossingMolten Shrine",
        "5% increased maximum Life",
    ),
    ("questInterlude 3Kriar VillageLythara", "+40 to Spirit"),
];

/// Charge types with a `use<Name>Charges` input: input name part, multiplier name.
const CHARGES: &[(&str, &str)] = &[
    ("Power", "PowerCharge"),
    ("Frenzy", "FrenzyCharge"),
    ("Endurance", "EnduranceCharge"),
];

/// Typed lookup of the inputs of one config set.
#[derive(Debug, Default)]
pub(super) struct ConfigView {
    numbers: HashMap<String, f64>,
    bools: HashMap<String, bool>,
    strings: HashMap<String, String>,
}

impl ConfigView {
    /// Reads the inputs of `set`.
    pub(super) fn new(set: Option<&ConfigSet>) -> Self {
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
                    view.strings.insert(name.clone(), value.clone());
                }
            }
        }
        view
    }

    /// Returns a number input.
    pub(super) fn number(&self, name: &str) -> Option<f64> {
        self.numbers.get(name).copied()
    }

    /// Returns a boolean input. A missing input is `None`.
    pub(super) fn flag(&self, name: &str) -> Option<bool> {
        self.bools.get(name).copied()
    }
}

/// Applies the config inputs to the player database.
pub(super) fn apply_config(env: &mut Env) {
    apply_quests(env);
    apply_conditions(env);
    apply_charges(env);
}

fn apply_quests(env: &mut Env) {
    for (key, line) in DEFAULT_QUESTS {
        if env.config.flag(key) != Some(false) {
            add_lines(env, line);
        }
    }
    let chosen: Vec<String> = env
        .config
        .strings
        .iter()
        .filter(|(name, _)| name.starts_with("quest"))
        .map(|(_, value)| value.clone())
        .collect();
    for value in chosen {
        add_lines(env, &value);
    }
}

/// Adds every line of a multi-line config value, except the `None` choice.
fn add_lines(env: &mut Env, text: &str) {
    for line in text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && *l != "None")
    {
        env.add_line(line, "Quest");
    }
}

/// Applies `condition<Name>` and `multiplier<Name>` inputs that name the player.
fn apply_conditions(env: &mut Env) {
    let mut conditions: Vec<(String, bool)> = Vec::new();
    for (name, value) in &env.config.bools {
        let Some(rest) = name.strip_prefix("condition") else {
            continue;
        };
        if !rest.starts_with("Enemy") {
            conditions.push((rest.to_owned(), *value));
        }
    }
    for (name, value) in conditions {
        env.db.state.set_condition(&name, value);
    }
    let multipliers: Vec<(String, f64)> = env
        .config
        .numbers
        .iter()
        .filter_map(|(name, value)| Some((name.strip_prefix("multiplier")?.to_owned(), *value)))
        .filter(|(rest, _)| !rest.starts_with("Nearby") && !rest.starts_with("Enemy"))
        .collect();
    for (name, value) in multipliers {
        env.db.state.set_multiplier(&name, value);
    }
}

/// Sets charge multipliers: the maximum, or the `override<Name>Charges` input.
fn apply_charges(env: &mut Env) {
    for (kind, multiplier) in CHARGES {
        let max = env.db.sum(
            ModType::Base,
            &[&format!("{kind}ChargesMax")],
            &EvalConfig::default(),
        );
        let used = env.config.flag(&format!("use{kind}Charges")) == Some(true);
        let forced = env.config.number(&format!("override{kind}Charges"));
        let count = forced.map_or(if used { max } else { 0.0 }, |n| n.min(max));
        env.db.state.set_multiplier(multiplier, count);
        env.db
            .state
            .set_condition(&format!("Have{kind}Charge"), count > 0.0);
        if count > 0.0 {
            env.db
                .add_mod(Mod::flag(&format!("Condition:Have{kind}Charge")));
        }
    }
}
