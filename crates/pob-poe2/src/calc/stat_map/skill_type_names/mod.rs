//! Reverse lookup from hashed `PoE` 2 skill type ids back to `ActiveSkillType` names
//! (`data.skill_types`) and parser-synthetic gem requirement tags.

use pob_data_gen::game_data::GameDataBundle;

use super::super::skill::skill_type_id;

/// Synthetic gem-requirement tags emitted by the `PoE` 2 modifier parser (not in
/// `ActiveSkillType`).
const SYNTHETIC_SKILL_TYPES: [&str; 3] = [
    "GemRequiresStrength",
    "GemRequiresDexterity",
    "GemRequiresIntelligence",
];

/// Returns the `PoE` 2 skill type name for a hashed skill type id, using `data.skill_types`
/// (exported from client `ActiveSkillType` rows) and the parser's synthetic gem-requirement tags.
#[must_use]
pub fn skill_type_name(id: u32, data: &GameDataBundle) -> Option<&str> {
    data.skill_types
        .iter()
        .map(String::as_str)
        .chain(SYNTHETIC_SKILL_TYPES)
        .find(|name| skill_type_id(name) == id)
}

#[cfg(test)]
mod tests;
