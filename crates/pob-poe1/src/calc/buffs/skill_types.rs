//! `PoE` 1 skill type ids (FNV-1a hashes of `ActiveSkillType.Id` names) and reverse lookup from
//! `GameDataBundle::skill_types`.

use pob_data_gen::game_data::GameDataBundle;

/// Deterministic 32-bit FNV-1a id for a `PoE` 1 skill type name (`ActiveSkillType.Id`).
#[must_use]
pub const fn skill_type_id(name: &str) -> u32 {
    let bytes = name.as_bytes();
    let mut hash: u32 = 0x811c_9dc5;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u32;
        hash = hash.wrapping_mul(0x0100_0193);
        i += 1;
    }
    hash
}

/// Returns the `ActiveSkillType` name for a `PoE` 1 skill type id from `data.skill_types`.
#[must_use]
pub fn skill_type_name(id: u32, data: &GameDataBundle) -> Option<&str> {
    data.skill_types
        .iter()
        .find(|name| skill_type_id(name) == id)
        .map(String::as_str)
}

#[cfg(test)]
mod tests {
    use pob_data_gen::game_data::GameDataBundle;
    use serde_json::json;

    use super::*;

    #[test]
    fn skill_type_name_reads_exported_skill_types_and_changes_with_data() -> Result<(), String> {
        let mut bundle: GameDataBundle =
            serde_json::from_value(pob_fixtures::complete_game_data(json!({
                "game": "poe1",
                "upstream_commit": "test",
                "skill_types": ["Attack", "Spell", "Pact"]
            })))
            .map_err(|err| err.to_string())?;
        assert_eq!(
            skill_type_name(skill_type_id("Attack"), &bundle),
            Some("Attack")
        );
        assert_eq!(
            skill_type_name(skill_type_id("Pact"), &bundle),
            Some("Pact")
        );
        assert_eq!(skill_type_name(skill_type_id("CustomOrb"), &bundle), None);
        bundle.skill_types.push("CustomOrb".to_owned());
        assert_eq!(
            skill_type_name(skill_type_id("CustomOrb"), &bundle),
            Some("CustomOrb")
        );
        Ok(())
    }
}
