//! The damage of attacks with empty hands. The expected values are those of upstream.

use super::{Build, Group, num};

fn assert_average_damage(build: &Build, expected: f64) -> Result<(), String> {
    let damage = num(&build.calculate()?, "AverageDamage")?;
    assert!((damage - expected).abs() < 1e-6, "{damage} {expected}");
    Ok(())
}

#[test]
fn hollow_palm_technique_adds_damage_to_a_quarterstaff_skill() -> Result<(), String> {
    let build = Build::new(&[Group::new(&[("Ice Strike", 20)])])
        .class("Monk", 10, 0)
        .custom_mods(&["Hollow Palm Technique"]);
    assert_average_damage(&build, 38.80925)
}

#[test]
fn facebreaker_replaces_the_unarmed_damage_of_a_mace_skill() -> Result<(), String> {
    let gloves = "Rarity: UNIQUE\nFacebreaker\nStocky Mitts\nImplicits: 0\n\
        Has 8 to 12 Physical damage, +3 to +4 per Boss's Face Broken\n\
        40% increased Stun Buildup\n\
        1% more Unarmed Damage per 5 Strength\n\
        +1 to Armour per Strength\n\
        Can Attack as though using a One Handed Mace while both of your hand slots are empty\n\
        Unarmed Attacks that would use an Equipped One Hand Mace's damage use this Item's damage";
    let build = Build::new(&[Group::new(&[("Boneshatter", 20)])])
        .class("Warrior", 6, 0)
        .items(&[("Gloves", gloves)]);
    assert_average_damage(&build, 1.063_115_625)
}
