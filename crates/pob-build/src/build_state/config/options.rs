//! Config options of a game, for the controls of the Config tab.

use std::collections::BTreeMap;

use pob_core::Game;
use pob_data_gen::game_data::{
    BossSkillDef, ConfigHeading, ConfigOption, ConfigOptionKind, ConfigOptionValue, ConfigSection,
};

use super::limit::stated_limit;
use crate::BuildState;

/// A section of the Config tab, in upstream order.
#[derive(Debug, Clone, PartialEq)]
pub struct ConfigSectionView {
    /// Section heading.
    pub name: String,
    /// Preferred column, numbered from one.
    pub column: Option<u8>,
    /// Independently visible headings.
    pub headings: Vec<ConfigHeadingView>,
    /// Options in display order.
    pub options: Vec<ConfigOptionView>,
}

/// A label-only row in a configuration section.
#[derive(Debug, Clone, PartialEq)]
pub struct ConfigHeadingView {
    /// Position in the upstream list.
    pub id: String,
    /// Display label.
    pub label: String,
    /// Number of options before this heading.
    pub before: usize,
    /// Whether Show All leaves the heading hidden while the build does not use it.
    pub show_all_excluded: bool,
}

/// A control of the Config tab.
#[derive(Debug, Clone, PartialEq)]
pub struct ConfigOptionView {
    /// Id of the option. Several options can have the same name.
    pub id: String,
    /// Name of the config input.
    pub name: String,
    /// Display label.
    pub label: String,
    /// Control type.
    pub kind: ConfigOptionKind,
    /// Entries of a list.
    pub choices: Vec<ConfigChoiceView>,
    /// Value without an input. `None` for a list that does not have the effect of one of its
    /// choices without an input.
    pub default: Option<ConfigOptionValue>,
    /// Number that an empty field stands for.
    pub placeholder: Option<f64>,
    /// Largest number that has an effect, when the option states one.
    pub limit: Option<f64>,
    /// Help text.
    pub tooltip: Option<String>,
    /// Whether the option stays hidden when the build does not use it.
    pub hide_if_invalid: bool,
    /// Whether Show All leaves the option hidden in the Configuration tab while the build does not
    /// use it.
    pub show_all_excluded: bool,
    /// Whether Show All leaves the option hidden in the Compare tab.
    pub compare_show_all_excluded: bool,
}

/// An entry of a list control.
#[derive(Debug, Clone, PartialEq)]
pub struct ConfigChoiceView {
    /// Display label.
    pub label: String,
    /// Value of the config input.
    pub value: ConfigOptionValue,
    /// Help text.
    pub tooltip: Option<String>,
    /// Damage type locked by this boss skill preset.
    pub boss_damage_type: Option<String>,
}

impl ConfigSectionView {
    fn new(section: &ConfigSection, boss_skills: &BTreeMap<String, BossSkillDef>) -> Self {
        Self {
            name: section.name.clone(),
            column: section.column,
            headings: section
                .headings
                .iter()
                .map(ConfigHeadingView::new)
                .collect(),
            options: section
                .options
                .iter()
                .map(|option| ConfigOptionView::new(option, boss_skills))
                .collect(),
        }
    }
}

impl ConfigHeadingView {
    fn new(heading: &ConfigHeading) -> Self {
        Self {
            id: heading.id.clone(),
            label: heading.label.clone(),
            before: heading.before,
            show_all_excluded: !heading.show_all.in_configuration_tab(),
        }
    }
}

impl ConfigOptionView {
    fn new(option: &ConfigOption, boss_skills: &BTreeMap<String, BossSkillDef>) -> Self {
        Self {
            id: option.id.clone(),
            name: option.name.clone(),
            label: option.label.clone(),
            kind: option.kind,
            choices: option
                .choices
                .iter()
                .map(|choice| ConfigChoiceView {
                    label: choice.label.clone(),
                    value: choice.value.clone(),
                    tooltip: choice.tooltip.clone(),
                    boss_damage_type: boss_damage_type(option, &choice.value, boss_skills),
                })
                .collect(),
            default: default_of(option),
            placeholder: option.placeholder,
            limit: stated_limit(option),
            tooltip: option.tooltip.clone(),
            hide_if_invalid: option.hide_if_invalid,
            show_all_excluded: !option.show_all.in_configuration_tab(),
            compare_show_all_excluded: !option.show_all.in_compare_tab(),
        }
    }
}

fn boss_damage_type(
    option: &ConfigOption,
    value: &ConfigOptionValue,
    boss_skills: &BTreeMap<String, BossSkillDef>,
) -> Option<String> {
    if option.name == "presetBossSkills"
        && let ConfigOptionValue::Text(value) = value
    {
        return boss_skills
            .get(value)
            .map(|skill| skill.base.damage_type.clone());
    }
    None
}

fn default_of(option: &ConfigOption) -> Option<ConfigOptionValue> {
    option.default.clone().or_else(|| {
        let first = option.choices.first()?;
        first.effects.is_empty().then(|| first.value.clone())
    })
}

impl BuildState {
    /// Lists the config options of a game. The list is empty when no data of the game is loaded.
    #[must_use]
    pub fn list_config_options(&self, game: Game) -> Vec<ConfigSectionView> {
        self.game_data(game).map_or_default(|game_data| {
            let sections = game_data.data.config_options.iter();
            sections
                .map(|section| ConfigSectionView::new(section, &game_data.data.boss_skills))
                .collect()
        })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_first_choice_of_a_list_is_the_default_only_without_an_effect()
    -> Result<(), serde_json::Error> {
        let effect = json!({"enemy": false, "replaces": false, "source": "Config", "amount": null,
            "requires": null, "modifier": {"name": "EleOverload", "mod_type": "FLAG",
                "value": true, "flags": 0, "keyword_flags": 0, "tags": []}});
        let list = |choice_effects: serde_json::Value, default: serde_json::Value| {
            serde_json::from_value::<ConfigOption>(json!({
                "id": "1", "name": "list", "label": "List", "kind": "list",
                "choices": [{"label": "First", "value": "A", "tooltip": null,
                    "effects": choice_effects}],
                "default": default, "placeholder": null, "tooltip": null, "visibility": [],
                "implies": [], "hide_if_invalid": false, "show_all": "everywhere", "zero_applies": false,
                "has_apply": true, "effects": []}))
            .map(|option| ConfigOptionView::new(&option, &BTreeMap::new()).default)
        };
        let text = |value: &str| Some(ConfigOptionValue::Text(value.to_owned()));
        assert_eq!(list(json!([]), json!(null))?, text("A"));
        assert_eq!(list(json!([effect]), json!(null))?, None);
        assert_eq!(list(json!([effect]), json!("B"))?, text("B"));
        Ok(())
    }
}
