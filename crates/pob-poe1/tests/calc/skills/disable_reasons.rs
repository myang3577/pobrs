//! Why a skill that the equipped weapons cannot use is disabled (`disableReason`,
//! `CalcActiveSkill.lua:303-381`).

use pob_data_gen::game_data::GameDataBundle;
use serde_json::Value;

use crate::calc::fixtures::{START_NODE, eval_bundle, group};
use crate::calc::skill_fixtures::bundle_with_types;
use crate::{Gear, Spec, TestResult, base_json, item};

type Res<T> = Result<T, Box<dyn std::error::Error>>;

/// `bundle` with a claw base, `Test Claw`, which has the weapon stats of `Rusted Sword`.
fn with_claw(bundle: &GameDataBundle) -> Res<GameDataBundle> {
    // The base lookup index is built when the bundle is deserialized.
    let mut value = serde_json::to_value(bundle)?;
    let bases = value["bases"].as_array_mut().ok_or("missing bases")?;
    let sword = bases.iter().find(|base| base["name"] == "Rusted Sword");
    let weapon = sword.map_or(Value::Null, |sword| sword["weapon"].clone());
    bases.push(base_json("Test Claw", "Claw", &Value::Null, &weapon));
    Ok(serde_json::from_value(value)?)
}

/// The disable reason of `TestStrike` with the skill types `types`, the weapon types
/// `weapon_types`, and the weapons `weapons` in the main hand and the off hand.
fn reason(types: &[&str], weapon_types: &[&str], weapons: &[&str]) -> Res<Option<String>> {
    let mut bundle = with_claw(&bundle_with_types(types)?)?;
    for skill in bundle.skills.iter_mut().filter(|s| s.id == "TestStrike") {
        skill.weapon_types = weapon_types.iter().map(|t| (*t).to_owned()).collect();
    }
    let gear: Vec<Gear> = ["Weapon 1", "Weapon 2"]
        .into_iter()
        .zip(weapons)
        .map(|(slot, name)| Gear {
            slot,
            text: item(name, &[]),
        })
        .collect();
    let spec = Spec {
        gear: &gear,
        groups: &group(&["TestStrike"]),
        ..Spec::default()
    };
    let out = eval_bundle(&spec, &[START_NODE], &bundle)?;
    assert_eq!(
        out.skill.has_flag("disable"),
        out.skill.disable_reason.is_some()
    );
    Ok(out.skill.disable_reason)
}

#[test]
fn each_weapon_rule_gives_its_reason() -> TestResult {
    let sword = ["One Handed Sword"];
    let two_swords = ["Rusted Sword", "Rusted Sword"];
    assert_eq!(reason(&[], &sword, &two_swords)?, None);
    assert_eq!(
        reason(&["DualWieldRequiresDifferentTypes"], &sword, &two_swords)?.as_deref(),
        Some("Weapon Types Need to be Different")
    );
    assert_eq!(
        reason(&["RequiresStaff"], &sword, &two_swords)?.as_deref(),
        Some("This skill requires a Staff")
    );
    // The main hand reason stays when the off hand cannot use the skill either.
    assert_eq!(
        reason(&[], &["Bow"], &two_swords)?.as_deref(),
        Some("Main Hand weapon is not usable with this skill")
    );
    assert_eq!(
        reason(&[], &sword, &["Rusted Sword", "Test Claw"])?.as_deref(),
        Some("Off Hand weapon is not usable with this skill")
    );
    Ok(())
}

#[test]
fn an_empty_off_hand_replaces_the_reason_of_a_disabled_skill() -> TestResult {
    // Upstream replaces the reason when the off hand has no weapon (`CalcActiveSkill.lua:376`),
    // also the reason of a skill that needs a shield.
    let sword = ["One Handed Sword"];
    assert_eq!(
        reason(&[], &["Bow"], &["Rusted Sword"])?.as_deref(),
        Some("No usable weapon equipped")
    );
    assert_eq!(
        reason(&["RequiresShield"], &sword, &["Rusted Sword"])?.as_deref(),
        Some("No usable weapon equipped")
    );
    assert_eq!(
        reason(&["DualWieldOnly"], &sword, &["Rusted Sword"])?.as_deref(),
        Some("Off Hand weapon is not usable with this skill")
    );
    Ok(())
}
