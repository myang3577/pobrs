//! Active `ConfigSet` inputs (`ConfigTab` variables).

use std::collections::HashMap;

use pob_core::build_xml::{BuildDocument, ConfigInput, ConfigSet};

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
pub(super) struct Config {
    numbers: HashMap<String, f64>,
    bools: HashMap<String, bool>,
    texts: HashMap<String, String>,
    /// Numeric placeholders, used when a variable has no input (`ConfigTab` `apply`).
    placeholders: HashMap<String, f64>,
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
        if let Some(text) = set.and_then(ConfigSet::effective_custom_mods) {
            config.texts.insert("customMods".to_owned(), text);
        }
        config
    }

    /// Returns a number from the input, or else its placeholder. A numeric text value is
    /// accepted.
    pub(super) fn number(&self, name: &str) -> Option<f64> {
        self.input_number(name)
            .or_else(|| self.placeholders.get(name).copied())
    }

    /// Reads an upstream `count` input, where zero falls back to the placeholder.
    pub(super) fn count(&self, name: &str) -> Option<f64> {
        self.input_number(name)
            .filter(|&value| value != 0.0)
            .or_else(|| {
                self.placeholders
                    .get(name)
                    .copied()
                    .filter(|&value| value != 0.0)
            })
    }

    /// Returns a number that the user entered, ignoring placeholders.
    pub(super) fn input_number(&self, name: &str) -> Option<f64> {
        self.numbers
            .get(name)
            .copied()
            .or_else(|| self.texts.get(name)?.trim().parse().ok())
    }

    /// Returns a boolean.
    pub(super) fn flag(&self, name: &str) -> bool {
        self.flag_or(name, false)
    }

    /// Returns a boolean input, or `default` when omitted.
    pub(super) fn flag_or(&self, name: &str, default: bool) -> bool {
        self.bools.get(name).copied().unwrap_or(default)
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

    /// Enemy level override (`enemyLevel`). The caller caps it at the maximum enemy level.
    pub(super) fn enemy_level(&self) -> Option<u32> {
        let level = self.number("enemyLevel").filter(|level| *level >= 1.0)?;
        Some(super::enemy::whole_level(level))
    }

    /// Condition names and values from `condition*` inputs. A few inputs set a condition with a
    /// different name (`ConfigOptions.lua`).
    pub(super) fn conditions(&self) -> impl Iterator<Item = (&str, bool)> {
        self.bools.iter().filter_map(|(name, value)| {
            let name = name.strip_prefix("condition")?;
            let renamed = RENAMED_CONDITIONS
                .iter()
                .find_map(|(input, condition)| (*input == name).then_some(*condition));
            Some((renamed.unwrap_or(name), *value))
        })
    }

    /// Keystones that unique items grant while their config check is set (`mergeKeystones`).
    pub(super) fn granted_keystones(&self) -> impl Iterator<Item = &'static str> {
        GRANTED_KEYSTONES
            .iter()
            .filter(|(input, _)| self.flag(input))
            .map(|(_, keystone)| *keystone)
    }

    /// Multiplier names and values from `multiplier*` inputs, the Frost Shield stage count, and
    /// the seconds spent stationary (`ConfigOptions.lua:158,471`).
    pub(super) fn multipliers(&self) -> impl Iterator<Item = (&str, f64)> {
        let counts = [
            ("frostShieldStages", "FrostShieldStage"),
            ("conditionStationary", "StationarySeconds"),
        ]
        .into_iter()
        .filter_map(|(input, name)| Some((name, self.numbers.get(input)?.max(0.0))));
        self.numbers
            .iter()
            .filter_map(|(name, value)| Some((name.strip_prefix("multiplier")?, *value)))
            .chain(counts)
    }

    /// Seconds spent stationary (`conditionStationary`). A boolean input counts as one second.
    pub(super) fn stationary_seconds(&self) -> f64 {
        match self.numbers.get("conditionStationary") {
            Some(seconds) => seconds.max(0.0),
            None => f64::from(self.flag("conditionStationary")),
        }
    }

    /// Enemy `DamageTaken` multiplier and `Damage` increase of `deliriousPercentage`
    /// (`ConfigOptions.lua:2253-2270`).
    pub(super) fn delirious(&self) -> (f64, f64) {
        match self.text("deliriousPercentage") {
            Some("20Percent") => (0.84, 6.0),
            Some("40Percent") => (0.68, 12.0),
            Some("60Percent") => (0.52, 18.0),
            Some("80Percent") => (0.36, 24.0),
            Some("100Percent") => (0.20, 30.0),
            _ => (1.0, 0.0),
        }
    }

    /// Custom modifier lines from `customMods`, with colour escapes stripped and comments removed.
    pub(super) fn custom_mods(&self) -> Vec<String> {
        self.text("customMods")
            .unwrap_or_default()
            .lines()
            .map(strip_escapes)
            .filter(|line| !line.is_empty() && !line.starts_with('#') && !line.starts_with("//"))
            .collect()
    }
}

/// `condition*` inputs whose condition has another name: input name without the prefix, then
/// the condition.
const RENAMED_CONDITIONS: [(&str, &str); 7] = [
    ("ChangedStanceLastSecond", "StanceChangeLastSecond"),
    (
        "TotemsNotSummonedInPastTwoSeconds",
        "NoSummonedTotemsInPastTwoSeconds",
    ),
    ("KilledAffectedByDoT", "KilledAffectedByDotRecently"),
    ("SacrificeMinion", "SacrificeMinionOnAttack"),
    ("ThrownTrapOrMineRecently", "TrapOrMineThrownRecently"),
    ("HaveArborix", "HaveIronReflexes"),
    ("HaveVulconus", "HaveAvatarOfFire"),
];

/// Config checks that add a keystone: input, keystone (`ConfigOptions.lua:1696,1709`).
const GRANTED_KEYSTONES: [(&str, &str); 2] = [
    ("conditionHaveArborix", "Iron Reflexes"),
    ("conditionHaveVulconus", "Avatar of Fire"),
];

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
    use super::{Config, normalize_boss_tier};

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

    #[test]
    fn arborix_and_vulconus_checks_grant_keystones() {
        let mut config = Config::default();
        assert_eq!(config.granted_keystones().count(), 0);
        config.bools.insert("conditionHaveArborix".to_owned(), true);
        config
            .bools
            .insert("conditionHaveVulconus".to_owned(), true);
        let keystones: Vec<_> = config.granted_keystones().collect();
        assert_eq!(keystones, ["Iron Reflexes", "Avatar of Fire"]);
    }
}
