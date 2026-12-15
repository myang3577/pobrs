//! Rows of the compare power report, and the names that upstream `CompareTab.lua` gives them.

use pob_core::build_xml::{ConfigInput, SkillGroup};
use pob_data_gen::game_data::{ConfigOption, ConfigOptionKind, ConfigOptionValue, GameDataBundle};
use serde::{Deserialize, Serialize};

use crate::state::gems::gem_skill;

/// Kind of change of a power report row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComparePowerCategory {
    /// A passive node that only the compared build allocates.
    Tree,
    /// An item or jewel of the compared build.
    Item,
    /// A socket group that only the compared build has.
    SkillGem,
    /// A support gem of the main skill of the compared build.
    SupportGem,
    /// A config option that the compared build sets to another value.
    Config,
}

/// A change from the compared build and its effect on the active build.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ComparePowerRow {
    /// Kind of the change.
    pub category: ComparePowerCategory,
    /// Name, as upstream shows it. An item has its slot after the name.
    pub name: String,
    /// Change of the stat when the active build takes the change.
    pub impact: f64,
    /// `impact` as a percentage of the stat of the active build. 0 when that stat is 0.
    pub percent: f64,
    /// Points that the active build needs to reach a passive node.
    pub points: Option<u32>,
    /// `impact` divided by `points`.
    pub per_point: Option<f64>,
    /// Passive node of a tree row.
    pub node_id: Option<u32>,
    /// Item ID in the compared build of an item row.
    pub item_id: Option<u32>,
    /// Item rarity of an item row, for example `UNIQUE`.
    pub rarity: Option<String>,
}

/// The stat of the report and its rows, in the order of the calculation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ComparePowerReport {
    /// Output name of the stat, as `data.powerStatList` has it.
    pub stat: String,
    /// Rows whose impact is not 0.
    pub rows: Vec<ComparePowerRow>,
}

/// The name of a gem: its granted effect, else the name of the gem.
fn gem_name(data: &GameDataBundle, gem: &pob_core::build_xml::GemSpec) -> String {
    gem_skill(data, gem).map_or_else(|| gem.name_spec.clone(), |skill| skill.name.clone())
}

fn is_support(data: &GameDataBundle, gem: &pob_core::build_xml::GemSpec) -> bool {
    gem_skill(data, gem).is_some_and(|skill| skill.is_support)
}

/// Sorted gem names joined with `+` (`GetSocketGroupSignature`).
pub(super) fn group_signature(data: &GameDataBundle, group: &SkillGroup) -> String {
    let mut names: Vec<String> = group.gems.iter().map(|gem| gem_name(data, gem)).collect();
    names.sort();
    names.join("+")
}

/// The active skills of a group joined with ` + `, else all its gems (`GetSocketGroupLabel`).
pub(super) fn group_label(data: &GameDataBundle, group: &SkillGroup) -> String {
    let active: Vec<String> = group
        .gems
        .iter()
        .filter(|gem| !is_support(data, gem))
        .map(|gem| gem_name(data, gem))
        .collect();
    let names = if active.is_empty() {
        group.gems.iter().map(|gem| gem_name(data, gem)).collect()
    } else {
        active
    };
    if names.is_empty() {
        return "(empty group)".to_owned();
    }
    names.join(" + ")
}

/// The granted effect name of a support gem. `None` for an active skill gem.
pub(super) fn support_name(
    data: &GameDataBundle,
    gem: &pob_core::build_xml::GemSpec,
) -> Option<String> {
    is_support(data, gem).then(|| gem_name(data, gem))
}

/// A config value with the absent value of its kind, so that equal states compare equal
/// (`NormalizeConfigVals`). A list and a `countAllowZero` keep the absent value.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum NormalizedValue {
    Bool(bool),
    Number(Option<f64>),
    Text(Option<String>),
}

pub(super) fn normalized(option: &ConfigOption, input: Option<&ConfigInput>) -> NormalizedValue {
    match (option.kind, input) {
        (ConfigOptionKind::Check, Some(ConfigInput::Bool { value, .. })) => {
            NormalizedValue::Bool(*value)
        }
        (ConfigOptionKind::Check, _) => NormalizedValue::Bool(false),
        (ConfigOptionKind::List, Some(ConfigInput::Text { value, .. })) => {
            NormalizedValue::Text(Some(value.clone()))
        }
        (ConfigOptionKind::List, Some(ConfigInput::Number { value, .. })) => {
            NormalizedValue::Text(Some(value.to_string()))
        }
        (ConfigOptionKind::List, _) => NormalizedValue::Text(None),
        (_, Some(ConfigInput::Number { value, .. })) => NormalizedValue::Number(Some(*value)),
        (ConfigOptionKind::CountAllowZero, _) => NormalizedValue::Number(None),
        (_, _) => NormalizedValue::Number(Some(0.0)),
    }
}

/// How upstream `FormatConfigValue` shows a config value, without colours.
pub(super) fn config_value_text(option: &ConfigOption, input: Option<&ConfigInput>) -> String {
    let Some(input) = input else {
        return "(not set)".to_owned();
    };
    match input {
        ConfigInput::Bool { value, .. } => if *value { "Yes" } else { "No" }.to_owned(),
        ConfigInput::Number { value, .. } => list_label(option, &ConfigOptionValue::Number(*value))
            .unwrap_or_else(|| value.to_string()),
        ConfigInput::Text { value, .. } => {
            list_label(option, &ConfigOptionValue::Text(value.clone()))
                .unwrap_or_else(|| value.clone())
        }
    }
}

fn list_label(option: &ConfigOption, value: &ConfigOptionValue) -> Option<String> {
    option
        .choices
        .iter()
        .find(|choice| choice.value == *value)
        .map(|choice| choice.label.clone())
}
