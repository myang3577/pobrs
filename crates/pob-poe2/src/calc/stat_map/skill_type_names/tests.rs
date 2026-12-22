//! Skill type ids and reverse lookup against exported `ActiveSkillType` rows and
//! `RENAMED_SKILL_TYPES`.

use pob_data_gen::game_data::GameDataBundle;
use serde_json::json;

use super::skill_type_name;
use crate::calc::skill::skill_type_id;

#[test]
fn renamed_skill_types_share_the_id_of_their_older_name() {
    for (renamed, older) in [
        ("Hit", "Damage"),
        ("ShieldSkill", "RequiresShield"),
        ("Strike", "MeleeSingleTarget"),
        ("TriggersOtherSkill", "Triggers"),
        ("TriggeredByTrap", "Trapped"),
    ] {
        assert_eq!(skill_type_id(renamed), skill_type_id(older));
    }
}

#[test]
fn skill_type_name_reads_exported_skill_types_and_changes_with_data() -> Result<(), String> {
    let mut bundle: GameDataBundle =
        serde_json::from_value(pob_fixtures::complete_game_data(json!({
            "game": "poe2",
            "upstream_commit": "test",
            "skill_types": ["Attack", "Hit", "Wyvern"]
        })))
        .map_err(|err| err.to_string())?;
    assert_eq!(
        skill_type_name(skill_type_id("Attack"), &bundle),
        Some("Attack")
    );
    assert_eq!(
        skill_type_name(skill_type_id("Damage"), &bundle),
        Some("Hit")
    );
    assert_eq!(skill_type_name(skill_type_id("Hit"), &bundle), Some("Hit"));
    assert_eq!(
        skill_type_name(skill_type_id("Wyvern"), &bundle),
        Some("Wyvern")
    );
    assert_eq!(
        skill_type_name(skill_type_id("GemRequiresStrength"), &bundle),
        Some("GemRequiresStrength")
    );
    assert_eq!(skill_type_name(skill_type_id("CustomBeam"), &bundle), None);
    bundle.skill_types.push("CustomBeam".to_owned());
    assert_eq!(
        skill_type_name(skill_type_id("CustomBeam"), &bundle),
        Some("CustomBeam")
    );
    Ok(())
}
