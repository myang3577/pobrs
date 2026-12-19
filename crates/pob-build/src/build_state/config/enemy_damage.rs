//! The enemy damage type that a boss skill preset controls.

use pob_core::build_xml::{BuildDocument, ConfigInput};

use crate::GameData;

pub(super) const PRESET: &str = "presetBossSkills";
const DAMAGE_TYPE: &str = "enemyDamageType";
const NO_PRESET: &str = "None";
const AVERAGE: &str = "Average";

/// The `presetBossSkills` input of the active config set.
pub(super) fn preset(doc: &BuildDocument) -> Option<&str> {
    doc.active_config()?
        .inputs
        .iter()
        .find_map(|input| match input {
            ConfigInput::Text { name, value } if name == PRESET => Some(value.as_str()),
            _ => None,
        })
}

/// The `enemyDamageType` input that upstream writes when the preset changes from `previous` to
/// `next`: the damage type of the boss skill, or Average when the preset returns to None.
pub(super) fn damage_type_input(
    game_data: Option<&GameData>,
    previous: Option<&str>,
    next: Option<&str>,
) -> Option<ConfigInput> {
    let previous = previous.unwrap_or(NO_PRESET);
    let value = match next.unwrap_or(NO_PRESET) {
        NO_PRESET if previous == NO_PRESET => return None,
        NO_PRESET => AVERAGE.to_owned(),
        skill => game_data?
            .data
            .boss_skills
            .get(skill)?
            .base
            .damage_type
            .clone(),
    };
    Some(ConfigInput::Text {
        name: DAMAGE_TYPE.to_owned(),
        value,
    })
}
