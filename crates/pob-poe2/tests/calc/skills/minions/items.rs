//! Minions that use the items of an item set (`CalcActiveSkill.lua:995-1060`).

use crate::common::builders::{num, weapon_base};
use crate::common::{eval_build_with_data, skill_def};
use serde_json::json;

/// Output of a minion that uses the main hand weapon. The minion without a weapon hits for 1.
fn eval(
    selects_set: bool,
    active_set: u32,
    gem: &str,
) -> Result<pob_poe2::calc::CalcOutput, String> {
    let mut summon = skill_def(
        "SummonTest",
        Some(1.0),
        &["Minion"],
        &["minion"],
        &json!([]),
    );
    summon["minion_list"] = json!(["Weapon"]);
    summon["minion_uses"] = json!(["Weapon 1"]);
    summon["minion_item_source"] = json!(if selects_set { "item_set" } else { "player" });
    let strike = skill_def(
        "Strike",
        Some(1.0),
        &["Attack"],
        &["attack", "hit"],
        &json!([]),
    );
    let data = json!({
        "skills": [summon, strike],
        "bases": [
            weapon_base("Club", "One Hand Mace", 100.0, 5.0, 1.5, None),
            weapon_base("Bat", "One Hand Mace", 200.0, 5.0, 1.5, None),
            weapon_base("Maul", "One Hand Mace", 300.0, 5.0, 1.5, None),
        ],
        "minions": { "Weapon": {
            "fire_resist": 0, "cold_resist": 0, "lightning_resist": 0, "chaos_resist": 0,
            "hostile": false, "name": "Weapon", "life": 1.0, "damage": 0.1, "damage_spread": 0.0,
            "attack_time": 1.0, "base_damage_ignores_attack_speed": true, "crit_chance": 7.0,
            "skill_list": ["Strike"]
        } }
    });
    let items = format!(
        r#"<Items activeItemSet="{active_set}">
        <Item id="1">Rarity: RARE
Hero Club
Club
Implicits: 0
+40 to Strength
100% increased Physical Damage</Item>
        <Item id="2">Rarity: NORMAL
Bat</Item>
        <Item id="3">Rarity: NORMAL
Maul</Item>
        <ItemSet id="1" useSecondWeaponSet="false"><Slot name="Weapon 1" itemId="1"/></ItemSet>
        <ItemSet id="2" useSecondWeaponSet="true"><Slot name="Weapon 1" itemId="2"/><Slot name="Weapon 1 Swap" itemId="3"/></ItemSet>
        <ItemSet id="3" useSecondWeaponSet="false"/></Items>"#
    );
    let group = format!(
        r#"<Skill mainActiveSkill="1" enabled="true" includeInFullDPS="true"><Gem nameSpec="SummonTest" skillId="SummonTest" level="1" enabled="true" {gem}/></Skill>"#
    );
    eval_build_with_data(&data, &items, &group, "")
}

fn hit(selects_set: bool, active_set: u32, gem: &str) -> Result<f64, String> {
    num(
        &eval(selects_set, active_set, gem)?,
        "Minion.MainHand.PhysicalMinBase",
    )
}

#[test]
fn the_gem_selects_the_item_set_of_the_minion() -> Result<(), String> {
    // The weapon of the first set, with its local modifier.
    assert_eq!(hit(true, 2, "")?, 200.0);
    assert_eq!(hit(true, 2, r#"skillMinionItemSet="9""#)?, 200.0);
    // The second weapon set of the second item set.
    assert_eq!(hit(true, 1, r#"skillMinionItemSet="2""#)?, 300.0);
    // No weapon: the minion uses its own one.
    assert_eq!(hit(true, 1, r#"skillMinionItemSet="3""#)?, 1.0);
    Ok(())
}

#[test]
fn a_minion_without_an_item_set_uses_the_items_of_the_player() -> Result<(), String> {
    assert_eq!(hit(false, 1, r#"skillMinionItemSet="2""#)?, 200.0);
    assert_eq!(hit(false, 2, "")?, 300.0);
    Ok(())
}

#[test]
fn a_minion_has_the_modifiers_and_the_speed_of_its_weapon() -> Result<(), String> {
    let out = eval(true, 2, "")?;
    assert_eq!(num(&out, "Minion.Str")?, 40.0);
    assert_eq!(num(&out, "Minion.Speed")?, 1.5);
    assert_eq!(num(&out, "Minion.PhysicalMinOnWeapon 1")?, 200.0);
    let own = eval(true, 2, r#"skillMinionItemSet="3""#)?;
    assert_eq!(num(&own, "Minion.Speed")?, 1.0);
    assert!(own.number("Minion.PhysicalMinOnWeapon 1").is_none());
    Ok(())
}
