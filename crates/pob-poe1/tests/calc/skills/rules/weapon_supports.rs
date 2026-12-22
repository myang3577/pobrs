//! Supports that need a weapon type, such as Nightblade.

use pob_data_gen::game_data::GameDataBundle;
use pob_poe1::calc::compatible_support_skill_ids;
use serde_json::{Value, json};

use crate::calc::fixtures::{START_NODE, SkillSpec, add_skill, eval_bundle};
use crate::{Gear, Spec, TestResult, build_xml, data, item};

/// The line of Varunastra.
const ALL_ONE_HANDED: &str = "Counts as all One Handed Melee Weapon Types";

const GEM: &str =
    r#"<Gem nameSpec="Blades" skillId="Blades" level="1" quality="0" enabled="true" count="1"/>"#;

/// The test attack, which costs 10 mana and uses the weapons `active`, and the support `Blades`,
/// which needs a weapon of `support` and has a 40% more cost multiplier.
fn bundle(
    active: &[&str],
    support: &[&str],
    extra_type: Option<&str>,
) -> Result<GameDataBundle, Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    let names = |list: &[&str]| list.iter().map(|name| (*name).to_owned()).collect();
    for skill in bundle.skills.iter_mut().filter(|s| s.id == "TestStrike") {
        skill.weapon_types = names(active);
        skill.skill_types.extend(extra_type.map(str::to_owned));
        for level in &mut skill.levels {
            level.cost.insert("Mana".to_owned(), 10.0);
        }
    }
    add_skill(
        &mut bundle,
        &SkillSpec {
            id: "Blades",
            is_support: true,
            types: &[],
            req: &["Attack"],
            add: &[],
            excl: &[],
            stat_key: "blades_speed",
            vals: [0.0, 0.0],
            mod_name: "Speed",
            mod_type: "INC",
            mod_val: Value::Null,
            kw_flags: 0,
            tags: json!([]),
        },
    )?;
    if let Some(skill) = bundle.skills.last_mut() {
        skill.weapon_types = names(support);
        for level in &mut skill.levels {
            level.mana_multiplier = Some(40.0);
        }
    }
    Ok(bundle)
}

fn sword(slot: &'static str, lines: &[&str]) -> Gear {
    Gear {
        slot,
        text: item("Rusted Sword", lines),
    }
}

/// Mana cost of the test attack with `Blades`: 14 with the cost multiplier of the support, and 0
/// when the attack cannot be used. Checks that the support ranking agrees.
fn cost(bundle: &GameDataBundle, gear: &[Gear]) -> Result<f64, Box<dyn std::error::Error>> {
    let spec = |gems| Spec {
        gear,
        skill: true,
        gems,
        ..Spec::default()
    };
    let cost = eval_bundle(&spec(GEM), &[START_NODE], bundle)?.stat("ManaCost");
    // The round trip adds the support to the lookup indexes.
    let indexed = serde_json::from_value(serde_json::to_value(bundle)?)?;
    let ranked = compatible_support_skill_ids(&build_xml(&spec(""))?, 0, &indexed, crate::parser());
    assert_eq!(
        ranked.contains(&"Blades".to_owned()),
        (cost - 10.0).abs() > 1e-9
    );
    Ok(cost)
}

#[test]
fn a_weapon_that_counts_as_all_types_lets_the_support_support_the_skill() -> TestResult {
    let all = [sword("Weapon 1", &[ALL_ONE_HANDED])];
    let smite = bundle(&["One Handed Sword"], &["Claw", "Dagger"], None)?;
    assert_eq!(cost(&smite, &[sword("Weapon 1", &[])])?, 10.0);
    assert_eq!(cost(&smite, &all)?, 14.0);
    // In the off hand it also adds the support, which the main hand weapon cannot use.
    let off_hand = [sword("Weapon 1", &[]), sword("Weapon 2", &[ALL_ONE_HANDED])];
    assert_eq!(cost(&smite, &off_hand)?, 0.0);
    // It is not a wand, and a skill without a weapon type stays without one.
    assert_eq!(
        cost(&bundle(&["One Handed Sword"], &["Wand"], None)?, &all)?,
        10.0
    );
    assert_eq!(cost(&bundle(&[], &["Claw", "Dagger"], None)?, &all)?, 10.0);
    Ok(())
}

#[test]
fn a_skill_that_a_support_grants_uses_the_wielded_weapons() -> TestResult {
    let granted = |support| bundle(&[], &[support], Some("SkillGrantedBySupport"));
    let sword = [sword("Weapon 1", &[])];
    assert_eq!(cost(&granted("One Handed Sword")?, &sword)?, 14.0);
    assert_eq!(cost(&granted("Wand")?, &sword)?, 10.0);
    assert_eq!(cost(&granted("One Handed Sword")?, &[])?, 10.0);
    Ok(())
}

#[test]
fn an_off_hand_weapon_that_the_main_hand_does_not_allow_adds_no_support() -> TestResult {
    let mut shot = bundle(&["Bow"], &["Claw", "Dagger"], None)?;
    let sword_base = shot.bases.iter().find(|base| base.name == "Rusted Sword");
    let mut bow = sword_base.cloned().ok_or("missing Rusted Sword")?;
    "Short Bow".clone_into(&mut bow.name);
    "Bow".clone_into(&mut bow.item_type);
    shot.bases.push(bow);
    let shot = serde_json::from_value(serde_json::to_value(&shot)?)?;
    let gear = [
        Gear {
            slot: "Weapon 1",
            text: item("Short Bow", &[]),
        },
        sword("Weapon 2", &[ALL_ONE_HANDED]),
    ];
    assert_eq!(cost(&shot, &gear)?, 10.0);
    Ok(())
}
