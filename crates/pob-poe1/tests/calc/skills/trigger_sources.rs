//! Trigger supports that take their rate from another skill or from damage taken: Cast when
//! Damage Taken and Manaforged Arrows.

use pob_data_gen::game_data::GameDataBundle;
use pob_poe1::calc::Poe1CalcOutput;
use serde_json::{Value, json};

use crate::calc::fixtures::{
    START_NODE, SkillSpec, add_skill, assert_close, assert_global_trigger, eval_bundle,
    eval_groups, gem, set_skill_data, ticks,
};
use crate::{Gear, Spec, TestResult, data, item};

type CalcResult = Result<Poe1CalcOutput, Box<dyn std::error::Error>>;

fn skill_mut<'a>(
    bundle: &'a mut GameDataBundle,
    id: &str,
) -> Result<&'a mut pob_data_gen::game_data::SkillDef, Box<dyn std::error::Error>> {
    Ok(bundle
        .skills
        .iter_mut()
        .find(|skill| skill.id == id)
        .ok_or("missing skill")?)
}

/// Adds a trigger support with the given name, cooldown, and stored uses.
fn add_trigger_support(
    bundle: &mut GameDataBundle,
    id: &str,
    name: &str,
    cooldown: f64,
    stored_uses: Option<u32>,
) -> TestResult {
    let support = SkillSpec {
        add: &["Triggered"],
        ..SkillSpec::support(id, &[], "unused_stat", [0.0, 0.0], "Unused", "BASE")
    };
    add_skill(bundle, &support)?;
    let skill = skill_mut(bundle, id)?;
    name.clone_into(&mut skill.name);
    for level in &mut skill.levels {
        level.cooldown = Some(cooldown);
        level.stored_uses = stored_uses;
    }
    Ok(())
}

fn group(slot: &str, gems: &[&str]) -> String {
    let gems: String = gems.iter().map(|name| gem(name)).collect();
    format!(r#"<Skill enabled="true" mainActiveSkill="1" slot="{slot}">{gems}</Skill>"#)
}

fn cwdt_output(threshold: f64) -> CalcResult {
    let mut bundle = data()?;
    add_skill(
        &mut bundle,
        &SkillSpec::spell("GuardSpell", "spell_min_fire", [100.0, 100.0], "FireMin"),
    )?;
    set_skill_data(
        &mut bundle,
        "GuardSpell",
        "triggeredByDamageTaken",
        &json!(threshold),
    )?;
    add_trigger_support(
        &mut bundle,
        "SupportDamageTakenTrigger",
        "Cast when Damage Taken",
        0.25,
        Some(1),
    )?;
    let groups = group("", &["GuardSpell", "SupportDamageTakenTrigger"]);
    eval_groups(&groups, &bundle)
}

#[test]
fn cast_when_damage_taken_triggers_at_the_support_cooldown() -> TestResult {
    let out = cwdt_output(1980.0)?;
    // 0.25 seconds rounds up to 8 server ticks.
    assert_global_trigger(&out, ticks(0.25));
    assert_close(out.stat("CWDTThreshold"), 1980.0);
    // The support's stored uses apply when the spell has none.
    assert_close(out.stat("StoredUses"), 1.0);
    Ok(())
}

/// Adds a bow attack copied from `TestStrike` with a mana cost and an attack speed bonus.
fn add_bow_attack(value: &mut Value, id: &str, extra_types: &[&str], cost: f64, speed: f64) {
    let Some(base) = value["skills"]
        .as_array()
        .and_then(|skills| skills.iter().find(|s| s["id"] == "TestStrike"))
        .cloned()
    else {
        return;
    };
    let mut skill = base;
    skill["id"] = json!(id);
    skill["name"] = json!(id);
    let mut types = vec![json!("Attack"), json!("Projectile"), json!("RangedAttack")];
    types.extend(extra_types.iter().map(|t| json!(t)));
    skill["skill_types"] = json!(types);
    skill["levels"][0]["cost"] = json!({"Mana": cost});
    skill["levels"][0]["attack_speed_multiplier"] = json!(speed);
    let mut gem = json!({"additional_granted_effect_ids": [], "id": format!("Metadata/Items/Gems/{id}"), "name": id,
        "granted_effect_id": id, "secondary_granted_effect_id": null, "tags": [],
        "req_str": 0, "req_dex": 0, "req_int": 0, "natural_max_level": 20, "is_support": false});
    if let Some(gems) = value["gems"].as_array_mut() {
        gems.push(gem.take());
    }
    if let Some(skills) = value["skills"].as_array_mut() {
        skills.push(skill);
    }
}

/// A bow build: `ForgedShot` (cost 25) supported by Manaforged Arrows, a plain `SourceShot`
/// (cost 10), and two faster bow attacks that cannot trigger it: a totem and a triggered skill.
fn manaforged_output(main: &str, trigger_cooldown: f64) -> CalcResult {
    let mut value = serde_json::to_value(data()?)?;
    for (id, types, cost, speed) in [
        ("ForgedShot", &[][..], 25.0, 0.0),
        ("SourceShot", &[][..], 10.0, 0.0),
        ("TotemShot", &["SummonsTotem"][..], 10.0, 200.0),
        ("TriggeredShot", &[][..], 10.0, 200.0),
        ("InbuiltTriggeredShot", &["InbuiltTrigger"][..], 10.0, 200.0),
        ("UniqueTriggeredShot", &[][..], 10.0, 200.0),
    ] {
        add_bow_attack(&mut value, id, types, cost, speed);
    }
    let bases = value["bases"].as_array_mut().ok_or("missing bases")?;
    let mut bow = bases
        .iter()
        .find(|b| b["name"] == "Rusted Sword")
        .cloned()
        .ok_or("missing weapon base")?;
    bow["name"] = json!("Short Bow");
    bow["item_type"] = json!("Bow");
    bases.push(bow);
    let mut bundle: GameDataBundle = serde_json::from_value(value)?;
    set_skill_data(
        &mut bundle,
        "ForgedShot",
        "ManaForgedArrowsPercentThreshold",
        &json!(1.0),
    )?;
    set_skill_data(
        &mut bundle,
        "ForgedShot",
        "triggeredByManaforged",
        &json!(true),
    )?;
    set_skill_data(&mut bundle, "TriggeredShot", "triggered", &json!(true))?;
    set_skill_data(
        &mut bundle,
        "UniqueTriggeredShot",
        "triggeredByUnique",
        &json!(true),
    )?;
    add_trigger_support(
        &mut bundle,
        "SupportForgedTrigger",
        "Manaforged Arrows",
        trigger_cooldown,
        None,
    )?;
    let groups = [
        group("Weapon 1", &[main, "SupportForgedTrigger"]),
        group("", &["SourceShot"]),
        group("", &["TotemShot"]),
        group("", &["TriggeredShot"]),
        group("", &["InbuiltTriggeredShot"]),
        group("", &["UniqueTriggeredShot"]),
    ]
    .concat();
    let gear = [Gear {
        slot: "Weapon 1",
        text: item("Short Bow", &["Quality: 0"]),
    }];
    let spec = Spec {
        gear: &gear,
        groups: &groups,
        ..Spec::default()
    };
    eval_bundle(&spec, &[START_NODE], &bundle)
}

#[test]
fn manaforged_arrows_uses_the_fastest_plain_bow_attack_as_source() -> TestResult {
    let source_speed = manaforged_output("SourceShot", 0.0)?.stat("Speed");
    assert!(source_speed > 0.0);
    let out = manaforged_output("ForgedShot", 0.0)?;
    // Totem and triggered attacks are faster but cannot trigger it. The source spends 10 mana
    // per attack, so it needs ceil(25 / 10) = 3 attacks per trigger.
    let expected = source_speed / 3.0;
    assert!(
        (out.stat("EffectiveSourceRate") - expected).abs() < 1e-9,
        "{} != {expected}",
        out.stat("EffectiveSourceRate")
    );
    // The simulation fits one more trigger into its last interval.
    assert_close(out.stat("SkillTriggerRate"), expected * 1.001);
    Ok(())
}

#[test]
fn manaforged_arrows_trigger_rate_is_capped_by_the_support_cooldown() -> TestResult {
    let out = manaforged_output("ForgedShot", 10.0)?;
    let cap = 1.0 / ticks(10.0);
    assert!((out.stat("TriggerRateCap") - cap).abs() < 1e-9);
    assert!(out.stat("SkillTriggerRate") <= cap + 1e-9);
    assert!(out.stat("SkillTriggerRate") > 0.0);
    Ok(())
}
