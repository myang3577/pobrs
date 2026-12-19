//! Skills of minions that have effects on the minion, on its allies, and on the enemy.

use serde_json::{Value, json};

use super::fixtures::{
    SUMMON_GROUP, World, ZERO_ENEMY_MITIGATION, gem, group, modifier, skill_data, stat_sets,
};
use crate::calc::fixtures::{START_NODE, assert_close, rusted_sword};
use crate::{Spec, TestResult};
use pob_poe1::calc::Poe1CalcOutput;

/// A build whose minion also has the skill `MinionCry` with the skill data `data`, which gives
/// `given`.
fn cry(data: &[&str], given: Value) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    let mut world = World::new()?;
    world.with_cry("TestMinion", data, given);
    world.run(SUMMON_GROUP)
}

fn effect(name: &str, mod_type: &str, value: f64, effect_type: &str) -> Value {
    let tags = json!([{"type": "GlobalEffect", "effectType": effect_type}]);
    modifier(name, mod_type, &json!(value), &tags)
}

#[test]
fn a_minion_gives_a_buff_to_itself() -> TestResult {
    let out = cry(&["enable"], effect("Damage", "INC", 50.0, "Buff"))?;
    assert_close(out.stat("Minion.TotalDPS"), 152.25);
    Ok(())
}

#[test]
fn the_buff_of_a_minion_affects_the_player_only_with_the_skill_data() -> TestResult {
    let armor = effect("Armour", "BASE", 40.0, "Buff");
    assert_close(cry(&["enable"], armor.clone())?.stat("Armour"), 0.0);
    assert_close(
        cry(&["enable", "buffMinions"], armor.clone())?.stat("Armour"),
        0.0,
    );
    let shared = cry(&["enable", "buffAllies"], armor)?;
    assert_close(shared.stat("Armour"), 40.0);
    // The test minion has 100 armor.
    assert_close(shared.stat("Minion.Armour"), 140.0);
    Ok(())
}

#[test]
fn the_aura_of_a_minion_affects_the_player_and_the_minion() -> TestResult {
    let out = cry(&["enable"], effect("Armour", "BASE", 40.0, "Aura"))?;
    assert_close(out.stat("Armour"), 40.0);
    assert_close(out.stat("Minion.Armour"), 140.0);
    Ok(())
}

#[test]
fn the_debuff_of_a_minion_affects_the_enemy() -> TestResult {
    let out = cry(&["debuff"], effect("DamageTaken", "INC", 20.0, "Debuff"))?;
    assert_close(out.stat("Minion.TotalDPS"), 121.8);
    Ok(())
}

#[test]
fn the_curse_of_a_minion_affects_the_enemy() -> TestResult {
    let out = cry(&["enable"], effect("DamageTaken", "INC", 20.0, "Curse"))?;
    assert_close(out.stat("Minion.TotalDPS"), 121.8);
    Ok(())
}

#[test]
fn the_buff_of_a_minion_needs_to_be_enabled() -> TestResult {
    let out = cry(&["buffAllies"], effect("Damage", "INC", 50.0, "Buff"))?;
    assert_close(out.stat("Minion.TotalDPS"), 101.5);
    Ok(())
}

/// The DPS of the Nova of a Holy Relic, with a cooldown of 2 seconds, its trigger rate, and the
/// message of its trigger.
fn nova(player_skill: &str) -> Result<(f64, f64, Option<String>), Box<dyn std::error::Error>> {
    let mut world = World::new()?;
    let level = json!({"stat_interpolation": [], "level": 1, "level_requirement": 1,
        "cooldown": 2.0, "cost": {}, "reservation": {}, "vaal_stored_uses": null,
        "soul_prevention_duration": null, "pvp_damage_multiplier": null});
    world.skill("RelicNova", json!({"name": "Nova", "levels": [level]}));
    world.minion("TestMinion", json!({"skill_list": ["RelicNova"]}));
    let groups = group("SummonTestMinion", "", player_skill);
    let spec = Spec {
        groups: &groups,
        gear: &rusted_sword(),
        config: &ZERO_ENEMY_MITIGATION,
        ..Spec::default()
    };
    let out = world.run_edited(&spec, &[START_NODE], |_| {})?;
    let stat = |name: &str| out.stat(name);
    let message = out.minion_skill.info_message.clone();
    Ok((
        stat("Minion.TotalDPS"),
        stat("Minion.SkillTriggerRate"),
        message,
    ))
}

#[test]
fn the_attacks_of_the_player_trigger_the_nova_of_a_minion() -> TestResult {
    let (dps, rate, message) = nova(&gem("TestStrike", ""))?;
    // The cooldown ends after 61 server ticks of 33 ms.
    assert!(rate > 0.0 && rate <= 1.0 / (61.0 * 0.033), "{rate}");
    assert_close(dps, 101.5 * rate);
    // `CalcTriggers.lua:902`
    assert_eq!(
        message.as_deref(),
        Some("Summon Holy Relic's attack Trigger: TestStrike")
    );
    Ok(())
}

#[test]
fn a_nova_without_an_attack_of_the_player_has_no_trigger() -> TestResult {
    let (_, rate, message) = nova("")?;
    assert_close(rate, 0.0);
    assert_eq!(
        message.as_deref(),
        Some("No Summon Holy Relic Triggering Skill Found")
    );
    Ok(())
}

#[test]
fn a_minion_aura_is_merged_with_a_later_player_aura() -> TestResult {
    let mut world = World::new()?;
    world.skill(
        "MinionHatred",
        json!({
            "name": "Hatred",
            "skill_types": ["Aura", "Buff"],
            "base_mods": [skill_data("enable", &json!(true)), effect("Armour", "BASE", 40.0, "Aura")],
            "stat_sets": stat_sets(&[], effect("Damage", "INC", 50.0, "Aura"))
        }),
    );
    world.skill(
        "SummonAuraMinion",
        json!({"skill_types": ["Spell", "Minion", "CreatesMinion"], "minion_list": ["AuraMinion"]}),
    );
    world.minion(
        "AuraMinion",
        json!({"skill_list": ["MinionStrike", "MinionHatred"]}),
    );
    world.skill(
        "PlayerHatred",
        json!({
            "name": "Hatred",
            "skill_types": ["Aura", "Buff"],
            "stat_sets": stat_sets(&[], effect("Armour", "BASE", 60.0, "Aura"))
        }),
    );
    let caster = gem("SummonAuraMinion", "");
    let aura = gem("PlayerHatred", "");

    let groups = group("SummonTestMinion", "", &format!("{caster}{aura}"));
    let out = world.run(&groups)?;
    assert_close(out.stat("Minion.TotalDPS"), 152.25);
    assert_close(out.stat("Minion.Armour"), 160.0);

    let groups = group("SummonTestMinion", "", &format!("{aura}{caster}"));
    let out = world.run(&groups)?;
    assert_close(out.stat("Minion.TotalDPS"), 101.5);
    assert_close(out.stat("Minion.Armour"), 160.0);
    Ok(())
}
