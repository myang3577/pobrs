//! Damage that depends on a single Rare or Unique enemy in your Presence, and added damage from the
//! Life Cost of Attacks.

use serde_json::{Value, json};

use super::eval_skill;
use crate::common::builders::{num, weapon_base};
use crate::common::{eval_build, fire_spell, gem_slot, skill_with_stat_map};

const PRESENCE_MODS: [&str; 2] = [
    "15% more Damage while a single Rare or Unique enemy is in your Presence",
    "15% less Damage taken while a single Rare or Unique enemy is in your Presence",
];

fn presence_hit(mods: &[&str], enemies: u32) -> Result<f64, String> {
    let config =
        format!(r#"<Input name="multiplierNearbyRareOrUniqueEnemies" number="{enemies}"/>"#);
    let out = eval_skill(&fire_spell("TestSpell", 100.0, 100.0), mods, &config)?;
    num(&out, "AverageHit")
}

#[test]
fn a_single_rare_or_unique_enemy_in_your_presence_needs_exactly_one() -> Result<(), String> {
    let base = presence_hit(&[], 1)?;
    assert!((presence_hit(&PRESENCE_MODS, 1)? - 1.15 * base).abs() < 1e-9);
    assert_eq!(presence_hit(&PRESENCE_MODS, 2)?, base);
    assert_eq!(presence_hit(&PRESENCE_MODS, 0)?, base);
    Ok(())
}

fn mace_attack() -> Value {
    let mut skill = skill_with_stat_map(
        "Slam",
        None,
        &["Attack", "Melee", "Damage"],
        &["attack", "hit", "melee"],
        &json!([]),
        &json!({}),
    );
    skill["levels"][0]["cost"] = json!({ "Mana": 100.0 });
    skill
}

fn attack_output(mods: &str) -> Result<pob_poe2::calc::CalcOutput, String> {
    let bases = json!([weapon_base("Club", "One Hand Mace", 50.0, 5.0, 1.0, None)]);
    let items = "<Items activeItemSet=\"1\"><Item id=\"1\">Rarity: RARE\nTest\nClub\nImplicits: 0\n</Item>\
         <ItemSet id=\"1\"><Slot name=\"Weapon 1\" itemId=\"1\"/></ItemSet></Items>";
    eval_build(
        &json!([mace_attack()]),
        &bases,
        items,
        &gem_slot("Slam", false),
        &format!(
            r#"<Input name="customMods" string="{mods}"/><Input name="enemyIsBoss" string="None"/>"#
        ),
    )
}

#[test]
fn attacks_gain_physical_damage_equal_to_a_percentage_of_their_life_cost() -> Result<(), String> {
    let converted = "Skill Mana Costs Converted to Life Costs";
    let before = attack_output(converted)?;
    let life_cost = num(&before, "LifeCost")?;
    assert!(life_cost > 0.0, "{life_cost}");

    let added = (life_cost * 15.0 / 100.0).floor();
    assert!(added > 0.0, "{added}");
    let line = "Attacks gain added Physical damage equal to 15% of their Life Cost";
    let after = attack_output(&format!("{converted}&#10;{line}"))?;
    assert_eq!(
        num(&after, "MainHand.PhysicalMinBase")?,
        num(&before, "MainHand.PhysicalMinBase")? + added
    );
    assert_eq!(
        num(&after, "MainHand.PhysicalMaxBase")?,
        num(&before, "MainHand.PhysicalMaxBase")? + added
    );
    Ok(())
}
