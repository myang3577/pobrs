//! Modifiers that config options add, recorded from the `apply` functions of upstream.

use std::borrow::Cow;
use std::collections::HashMap;

use pob_core::build_xml::{ConfigInput, ConfigSet, lua_tostring};
use pob_core::mod_db::{Mod, ModValue};
use serde::{Deserialize, Serialize};

use super::{ConfigChoice, ConfigOption, ConfigOptionKind, ConfigOptionValue, ConfigSection};
use crate::constants::StatModTemplate;

/// A modifier that a config option adds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConfigEffect {
    /// Whether the enemy gets the modifier instead of the player.
    pub enemy: bool,
    /// Whether the modifier replaces one of the same name, type, flags, and source
    /// (`ModList:ReplaceMod`). A `false` flag only removes it.
    pub replaces: bool,
    /// Source of the modifier.
    pub source: String,
    /// Number of the modifier, for an option that the user enters a number in.
    pub amount: Option<ConfigAmount>,
    /// Choice of another list that the effect needs.
    pub requires: Option<RequiredChoice>,
    /// The modifier. `null` in its value stands for the number.
    pub modifier: StatModTemplate,
}

/// The number `scale * input + offset`, limited to `min` and `max`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConfigAmount {
    /// Name of the option that holds the input.
    pub input: String,
    /// Multiplier of the input.
    pub scale: f64,
    /// Constant added after scaling.
    pub offset: f64,
    /// Lower limit of the number.
    pub min: Option<f64>,
    /// Upper limit of the number.
    pub max: Option<f64>,
    /// Lowest input that adds the modifier.
    pub from: Option<f64>,
    /// Highest input that adds the modifier.
    pub to: Option<f64>,
}

/// A choice of a list option.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequiredChoice {
    /// XML input name of the list.
    pub name: String,
    /// Value of the choice.
    pub value: String,
}

/// Modifiers that the options of a config set add.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ConfigMods {
    /// Modifiers of the player.
    pub player: Vec<Mod>,
    /// Modifiers of the enemy.
    pub enemy: Vec<Mod>,
}

impl ConfigMods {
    fn add(&mut self, effect: &ConfigEffect, modifier: Mod) {
        let mods = if effect.enemy {
            &mut self.enemy
        } else {
            &mut self.player
        };
        if effect.replaces
            && let Some(position) = mods.iter().position(|other| {
                other.name == modifier.name
                    && other.mod_type == modifier.mod_type
                    && other.flags == modifier.flags
                    && other.keyword_flags == modifier.keyword_flags
                    && other.source == modifier.source
            })
        {
            mods.remove(position);
        }
        if modifier.value != ModValue::Bool(false) {
            mods.push(modifier);
        }
    }
}

impl ConfigAmount {
    /// Returns the number for `input`, or `None` when the input adds no modifier.
    fn value(&self, input: f64) -> Option<f64> {
        if self.from.is_some_and(|from| input < from) || self.to.is_some_and(|to| input > to) {
            return None;
        }
        let value = self.scale * input + self.offset;
        let value = self.min.map_or(value, |min| value.max(min));
        Some(self.max.map_or(value, |max| value.min(max)))
    }
}

impl ConfigOptionKind {
    const fn is_number(self) -> bool {
        matches!(
            self,
            Self::Count | Self::Integer | Self::CountAllowZero | Self::Float
        )
    }
}

/// Inputs of a config set by name.
struct Inputs<'a> {
    inputs: HashMap<&'a str, &'a ConfigInput>,
    placeholders: HashMap<&'a str, &'a ConfigInput>,
}

fn number(input: &ConfigInput) -> Option<f64> {
    match input {
        ConfigInput::Number { value, .. } => Some(*value),
        // Older builds hold the number of seconds spent stationary as a checkbox.
        ConfigInput::Bool { value, .. } => Some(f64::from(u8::from(*value))),
        ConfigInput::Text { value, .. } => value.trim().parse().ok(),
    }
}

impl<'a> Inputs<'a> {
    fn new(set: &'a ConfigSet) -> Self {
        let by_name =
            |inputs: &'a [ConfigInput]| inputs.iter().map(|input| (input.name(), input)).collect();
        Self {
            inputs: by_name(&set.inputs),
            placeholders: by_name(&set.placeholders),
        }
    }

    fn number(&self, name: &str) -> Option<f64> {
        self.inputs.get(name).copied().and_then(number)
    }

    /// Number that the option applies (`ConfigTab:BuildModList`).
    fn applied_number(&self, option: &ConfigOption) -> Option<f64> {
        let name = option.name.as_str();
        let applies = |value: &f64| option.zero_applies || *value != 0.0;
        self.number(name)
            .filter(applies)
            .or_else(|| number(self.placeholders.get(name)?).filter(applies))
    }
}

impl ConfigOption {
    /// Returns the choice of the list that `input` selects.
    #[must_use]
    pub fn choice(&self, input: &ConfigInput) -> Option<&ConfigChoice> {
        self.choices
            .iter()
            .find(|choice| match (&choice.value, input) {
                (ConfigOptionValue::Bool(choice), ConfigInput::Bool { value, .. }) => {
                    choice == value
                }
                #[expect(clippy::float_cmp, reason = "Both hold the number of the same list.")]
                (ConfigOptionValue::Number(choice), ConfigInput::Number { value, .. }) => {
                    choice == value
                }
                // XML turns the line breaks of an attribute into spaces.
                (ConfigOptionValue::Text(choice), ConfigInput::Text { value, .. }) => {
                    choice.split_whitespace().eq(value.split_whitespace())
                }
                _ => false,
            })
    }
}

/// First choice of the list `name`, which applies until the user selects one.
fn first_choice<'a>(sections: &'a [ConfigSection], name: &str) -> Option<&'a ConfigOptionValue> {
    sections
        .iter()
        .flat_map(|section| &section.options)
        .find(|option| option.name == name)?
        .choices
        .first()
        .map(|choice| &choice.value)
}

impl RequiredChoice {
    fn is_met(&self, inputs: &Inputs<'_>, sections: &[ConfigSection]) -> bool {
        match inputs.inputs.get(self.name.as_str()) {
            Some(ConfigInput::Text { value, .. }) => *value == self.value,
            _ => matches!(
                first_choice(sections, &self.name),
                Some(ConfigOptionValue::Text(value)) if *value == self.value
            ),
        }
    }
}

/// Effects of the option that apply, with the raw input value and the number of each modifier.
/// An effect without an amount has the number 0.
fn applied_effects<'a>(
    option: &'a ConfigOption,
    inputs: &Inputs<'_>,
    sections: &[ConfigSection],
) -> Vec<(&'a ConfigEffect, f64, f64)> {
    let name = option.name.as_str();
    let (effects, input) = if option.kind.is_number() {
        let Some(input) = inputs.applied_number(option) else {
            return Vec::new();
        };
        (option.effects.as_slice(), input)
    } else if option.kind == ConfigOptionKind::List {
        let choice = inputs
            .inputs
            .get(name)
            .and_then(|input| option.choice(input));
        (choice.map_or(&[][..], |choice| &choice.effects), 0.0)
    } else if matches!(
        inputs.inputs.get(name),
        Some(ConfigInput::Bool { value: true, .. })
    ) {
        (option.effects.as_slice(), 0.0)
    } else {
        return Vec::new();
    };
    effects
        .iter()
        .filter(|effect| {
            effect
                .requires
                .as_ref()
                .is_none_or(|choice| choice.is_met(inputs, sections))
        })
        .filter_map(|effect| {
            let (raw_input, value) = match &effect.amount {
                Some(amount) if amount.input == name => (input, amount.value(input)?),
                Some(amount) => {
                    let raw = inputs.number(&amount.input).unwrap_or(0.0);
                    (raw, amount.value(raw)?)
                }
                None => (input, 0.0),
            };
            Some((effect, raw_input, value))
        })
        .collect()
}

/// Resolves `{input}` placeholders in a config-effect source using Lua's number formatting.
fn effect_source(source: &str, raw_input: f64) -> Cow<'_, str> {
    if source.contains("{input}") {
        Cow::Owned(source.replace("{input}", &lua_tostring(raw_input)))
    } else {
        Cow::Borrowed(source)
    }
}

/// Returns the modifiers of the config set `set`, which must hold the defaults (see
/// [`super::config_with_defaults`]). The engine calculates the options that `is_calculated`
/// accepts. `convert` makes a modifier from its template and number.
#[must_use]
pub fn config_mods(
    set: &ConfigSet,
    sections: &[ConfigSection],
    is_calculated: impl Fn(&str) -> bool,
    convert: impl Fn(&StatModTemplate, f64) -> Option<Mod>,
) -> ConfigMods {
    let inputs = Inputs::new(set);
    let mut mods = ConfigMods::default();
    for option in sections.iter().flat_map(|section| &section.options) {
        if is_calculated(&option.name) {
            continue;
        }
        for (effect, raw_input, value) in applied_effects(option, &inputs, sections) {
            if let Some(modifier) = convert(&effect.modifier, value) {
                let source = effect_source(&effect.source, raw_input);
                mods.add(effect, modifier.with_source(&source));
            }
        }
    }
    mods
}

#[cfg(test)]
mod tests {
    use pob_core::build_xml::{ConfigInput, ConfigSet, Unmodelled};
    use pob_core::mod_db::{Mod, ModType};
    use serde_json::json;

    use super::{ConfigAmount, ConfigEffect, config_mods};
    use crate::constants::StatModTemplate;
    use crate::game_data::{
        ConfigOption, ConfigOptionKind, ConfigOptionValue, ConfigSection, ConfigShowAll,
    };

    #[test]
    fn numeric_config_effect_formats_input_in_source() -> Result<(), Box<dyn std::error::Error>> {
        let modifier: StatModTemplate = serde_json::from_value(json!({
            "name": "DamageTaken",
            "mod_type": "INC",
            "value": null,
            "flags": 0,
            "keyword_flags": 0,
            "tags": []
        }))?;
        let sections = vec![ConfigSection {
            name: "Enemy".to_owned(),
            column: None,
            headings: Vec::new(),
            options: vec![ConfigOption {
                id: "1".to_owned(),
                name: "maniaDebuffsCount".to_owned(),
                label: "# of Mania Stacks".to_owned(),
                kind: ConfigOptionKind::CountAllowZero,
                choices: Vec::new(),
                default: Some(ConfigOptionValue::Number(15.0)),
                placeholder: None,
                tooltip: None,
                visibility: Vec::new(),
                implies: Vec::new(),
                hide_if_invalid: false,
                show_all: ConfigShowAll::Everywhere,
                zero_applies: true,
                has_apply: true,
                effects: vec![ConfigEffect {
                    enemy: true,
                    replaces: false,
                    source: "{input} Mania Stacks".to_owned(),
                    amount: Some(ConfigAmount {
                        input: "maniaDebuffsCount".to_owned(),
                        scale: 4.0,
                        offset: 0.0,
                        min: None,
                        max: None,
                        from: None,
                        to: Some(15.0),
                    }),
                    requires: None,
                    modifier,
                }],
            }],
        }];
        let set = ConfigSet {
            id: 1,
            title: None,
            inputs: vec![ConfigInput::Number {
                name: "maniaDebuffsCount".to_owned(),
                value: 15.0,
            }],
            placeholders: Vec::new(),
            custom_modifier_blocks: Vec::new(),
            unmodelled: Unmodelled::default(),
        };
        let mods = config_mods(
            &set,
            &sections,
            |_| false,
            |tpl, value| Some(Mod::number(&tpl.name, ModType::Inc, value)),
        );
        assert_eq!(mods.enemy.len(), 1);
        assert_eq!(mods.enemy[0].source.as_deref(), Some("15 Mania Stacks"));
        assert_eq!(mods.enemy[0].value.as_number(), Some(60.0));
        Ok(())
    }
}
