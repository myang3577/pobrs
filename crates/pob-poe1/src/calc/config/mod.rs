//! Active `ConfigSet` inputs (`ConfigTab` variables).

pub(in crate::calc) mod usage;

use std::collections::HashMap;

use pob_core::build_xml::{ConfigInput, ConfigSet};

/// Resistance penalty at the end of the campaign (`resistancePenalty` default).
const DEFAULT_RESISTANCE_PENALTY: f64 = -60.0;

/// Title-cases `enemyIsBoss` and maps the legacy tiers to current ones (`ConfigTab.lua:855`).
fn normalize_boss_tier(value: &str) -> String {
    let value = value.trim();
    let mut title = String::with_capacity(value.len());
    let mut word_start = true;
    for c in value.chars() {
        if word_start && c.is_alphanumeric() {
            title.extend(c.to_uppercase());
        } else if c.is_alphanumeric() {
            title.extend(c.to_lowercase());
        } else {
            title.push(c);
        }
        word_start = !c.is_alphanumeric();
    }
    title
        .replace("Uber Atziri", "Boss")
        .replace("Shaper", "Pinnacle")
        .replace("Sirus", "Pinnacle")
}

/// Values of the active config set.
#[derive(Debug, Clone, Default)]
pub(in crate::calc) struct Config {
    numbers: HashMap<String, f64>,
    bools: HashMap<String, bool>,
    texts: HashMap<String, String>,
    /// Numeric placeholders, used when a variable has no input (`ConfigTab` `apply`).
    placeholders: HashMap<String, f64>,
    /// Custom modifier text by the source of its modifiers.
    custom_mods: Vec<(String, String)>,
}

impl Config {
    /// Reads the inputs of `set`.
    pub(in crate::calc) fn new(set: Option<&ConfigSet>) -> Self {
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
                    let value = if name == "enemyIsBoss" {
                        normalize_boss_tier(value)
                    } else {
                        value.clone()
                    };
                    config.texts.insert(name.clone(), value);
                }
            }
        }
        for input in set.map_or(&[][..], |set| set.placeholders.as_slice()) {
            if let ConfigInput::Number { name, value } = input {
                config.placeholders.insert(name.clone(), *value);
            }
        }
        config.custom_mods = set.map_or_else(Vec::new, ConfigSet::custom_mod_sources);
        config
    }

    /// Returns a number from the input, or else its placeholder. A numeric text value is
    /// accepted.
    pub(in crate::calc) fn number(&self, name: &str) -> Option<f64> {
        self.input_number(name)
            .or_else(|| self.placeholders.get(name).copied())
    }

    /// Returns a number that the user entered, ignoring placeholders.
    pub(in crate::calc) fn input_number(&self, name: &str) -> Option<f64> {
        self.numbers
            .get(name)
            .copied()
            .or_else(|| self.texts.get(name)?.trim().parse().ok())
    }

    /// Sets the value of a number that the user did not enter.
    pub(in crate::calc) fn set_default(&mut self, name: &str, value: f64) {
        if self.input_number(name).is_none() {
            self.numbers.insert(name.to_owned(), value);
        }
    }

    /// Removes the number that the user entered.
    pub(in crate::calc) fn clear_number(&mut self, name: &str) {
        self.numbers.remove(name);
        self.texts.remove(name);
    }

    /// Sets a text value.
    pub(in crate::calc) fn set_text(&mut self, name: &str, value: &str) {
        self.texts.insert(name.to_owned(), value.to_owned());
    }

    /// Returns a boolean.
    pub(in crate::calc) fn flag(&self, name: &str) -> bool {
        self.flag_or(name, false)
    }

    /// Returns a boolean input, or `default` when omitted.
    pub(in crate::calc) fn flag_or(&self, name: &str, default: bool) -> bool {
        self.bools.get(name).copied().unwrap_or(default)
    }

    /// Returns a text value.
    pub(in crate::calc) fn text(&self, name: &str) -> Option<&str> {
        self.texts.get(name).map(String::as_str)
    }

    /// Resistance penalty added to every resistance (`resistancePenalty`).
    pub(in crate::calc) fn resistance_penalty(&self) -> f64 {
        self.number("resistancePenalty")
            .unwrap_or(DEFAULT_RESISTANCE_PENALTY)
    }

    /// Enemy level override (`enemyLevel`). The caller caps it at the maximum enemy level.
    pub(in crate::calc) fn enemy_level(&self) -> Option<u32> {
        let level = self
            .input_number("enemyLevel")
            .filter(|level| *level >= 1.0)?;
        Some(super::enemy::whole_level(level))
    }

    /// Custom modifier lines with their source, with colour escapes stripped and comments
    /// removed.
    pub(in crate::calc) fn custom_mods(&self) -> Vec<(&str, String)> {
        self.custom_mods
            .iter()
            .flat_map(|(source, text)| text.lines().map(move |line| (source.as_str(), line)))
            .map(|(source, line)| (source, strip_escapes(line)))
            .filter(|(_, line)| {
                !line.is_empty() && !line.starts_with('#') && !line.starts_with("//")
            })
            .collect()
    }
}

/// Removes `^7` and `^xRRGGBB` colour codes (`StripEscapes`) and surrounding spaces.
fn strip_escapes(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(pos) = rest.find('^') {
        out.push_str(&rest[..pos]);
        let code = &rest[pos + 1..];
        let skip = match code.as_bytes() {
            [b'x', hex @ ..] if hex.len() >= 6 && hex[..6].iter().all(u8::is_ascii_hexdigit) => 7,
            [digit, ..] if digit.is_ascii_digit() => 1,
            _ => {
                out.push('^');
                0
            }
        };
        rest = &code[skip..];
    }
    out.push_str(rest);
    out.trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::normalize_boss_tier;

    #[test]
    fn legacy_boss_names_map_to_current_tiers() {
        assert_eq!(normalize_boss_tier("Shaper"), "Pinnacle");
        assert_eq!(normalize_boss_tier("  shaper "), "Pinnacle");
        assert_eq!(normalize_boss_tier("sirus"), "Pinnacle");
        assert_eq!(normalize_boss_tier("Uber Atziri"), "Boss");
        assert_eq!(normalize_boss_tier("uber atziri"), "Boss");
        assert_eq!(normalize_boss_tier("Pinnacle"), "Pinnacle");
        assert_eq!(normalize_boss_tier("None"), "None");
    }
}
