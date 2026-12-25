//! Values of weapons and armor, and the conditions that the weapons set.

use pob_poe2::calc::CalcOutput;
use serde_json::{Value, json};

use crate::common::builders::{num, weapon_base};
use crate::common::{eval_build, gem_slot, map_entry, skill_with_stat_map};

fn mace_attack() -> Value {
    skill_with_stat_map(
        "Slam",
        None,
        &["Attack", "Melee", "Damage"],
        &["attack", "hit", "melee"],
        &json!([{ "key": "double_hits", "value": 1 }]),
        &json!({ "double_hits": map_entry("SkillData", "LIST", Some("doubleHitsWhenDualWielding"), 0) }),
    )
}

/// Calculates a character that holds a weapon of the type `item_type` with `lines`.
fn eval_weapon(item_type: &str, lines: &str, mods: &str) -> Result<CalcOutput, String> {
    let bases = json!([weapon_base("Club", item_type, 50.0, 5.0, 1.0, None)]);
    let items = format!(
        "<Items activeItemSet=\"1\"><Item id=\"1\">Rarity: RARE\nTest\nClub\nImplicits: 0\n{lines}</Item>\
         <ItemSet id=\"1\"><Slot name=\"Weapon 1\" itemId=\"1\"/></ItemSet></Items>"
    );
    let config = format!(
        r#"<Input name="enemyIsBoss" string="None"/><Input name="customMods" string="{mods}"/>"#
    );
    let skills = json!([mace_attack()]);
    eval_build(&skills, &bases, &items, &gem_slot("Slam", false), &config)
}

#[test]
fn weapon_types_set_conditions() -> Result<(), String> {
    let mods = "+10 to Strength while wielding a Quarterstaff&#10;+100 to Strength while Unarmed";
    let strength = |kind| num(&eval_weapon(kind, "", mods)?, "Str");
    assert_eq!(strength("Quarterstaff")?, 17.0);
    assert_eq!(strength("One Hand Mace")?, 7.0);
    Ok(())
}

#[test]
fn a_fishing_rod_is_a_two_handed_fishing_weapon() -> Result<(), String> {
    // No `PoE` 2 mod names fishing rods; `while holding a (%w+)` reads `UsingFishing`.
    let mods = "+10 to Strength while holding a Fishing&#10;\
                +100 to Strength while wielding a Two Handed Weapon";
    let strength = |kind| num(&eval_weapon(kind, "", mods)?, "Str");
    assert_eq!(strength("Fishing Rod")?, 117.0);
    assert_eq!(strength("One Hand Mace")?, 7.0);
    Ok(())
}

#[test]
fn lines_replace_the_values_of_a_weapon() -> Result<(), String> {
    let out = eval_weapon("One Hand Mace", "No Physical Damage", "")?;
    assert_eq!(num(&out, "PhysicalMaxOnWeapon 1")?, 0.0);
    let out = eval_weapon(
        "One Hand Mace",
        "This Weapon's Critical Hit Chance is 100%",
        "",
    )?;
    assert_eq!(num(&out, "PreEffectiveCritChance")?, 100.0);
    Ok(())
}

#[test]
fn weapon_damage_increases_before_quality() -> Result<(), String> {
    // 50 to 100, +25: 75 * 2.25 * 1.2 is 202.5, which rounds up.
    let lines = "Quality: 20\nAdds 25 to 25 Physical Damage\n125% increased Physical Damage";
    let out = eval_weapon("One Hand Mace", lines, "")?;
    assert_eq!(num(&out, "PhysicalMinOnWeapon 1")?, 203.0);
    Ok(())
}

#[test]
fn skills_that_hit_with_both_weapons_deal_twice_the_damage() -> Result<(), String> {
    let single = eval_weapon("Two Hand Mace", "", "")?;
    assert_eq!(num(&single, "DpsMultiplier")?, 1.0);
    let dual = eval_weapon("Two Hand Mace", "Counts as Dual Wielding", "")?;
    assert_eq!(num(&dual, "DpsMultiplier")?, 2.0);
    let ratio = num(&dual, "TotalDPS")? / num(&single, "TotalDPS")?;
    assert!((ratio - 2.0).abs() < 1e-9, "{ratio}");
    Ok(())
}

#[test]
fn lines_replace_the_energy_shield_of_armor() -> Result<(), String> {
    let bases = json!([{
        "implicit_mod_types": [],
        "name": "Silk Robe", "item_type": "Body Armour", "tags": [], "req_level": 1,
        "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false,
        "armour": { "armour_min": 0, "armour_max": 0, "evasion_min": 0, "evasion_max": 0,
            "energy_shield_min": 76, "energy_shield_max": 76, "ward_min": 0, "ward_max": 0,
            "block_chance": 0, "movement_penalty": 0 }
    }]);
    let shield = |name: &str, line: &str| {
        let items = format!(
            "<Items activeItemSet=\"1\"><Item id=\"1\">Rarity: UNIQUE\n{name}\nSilk Robe\nImplicits: 0\n{line}</Item>\
             <ItemSet id=\"1\"><Slot name=\"Body Armour\" itemId=\"1\"/></ItemSet></Items>"
        );
        num(
            &eval_build(&json!([]), &bases, &items, "", "")?,
            "Gear:EnergyShield",
        )
    };
    assert_eq!(shield("Test Robe", "")?, 76.0);
    assert_eq!(shield("Test Robe", "Has no Energy Shield")?, 0.0);
    // Upstream removes the energy shield of this item without a line.
    assert_eq!(shield("Geofri's Sanctuary", "")?, 0.0);
    Ok(())
}
