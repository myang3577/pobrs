//! Trigger rates of skills in meta gems and of skills that other skills trigger.

mod average;
mod breakdowns;
mod curse_and_plague_triggers;
mod full_dps;
mod messages;
mod support_fixtures;
mod support_triggers;

use pob_poe2::calc::CalcOutput;
use serde_json::{Value, json};

use crate::common::builders::{
    calcs_fixture, eval_fixture, mod_json, num, tree_and_constants, weapon_base,
};
use crate::common::skill_def;

const DODGE_SUPPORT: &str = "SupportMetaCastOnDodgePlayer";
const CRIT_SUPPORT: &str = "SupportMetaCastOnCritPlayer";

fn near(actual: f64, expected: f64) -> Result<(), String> {
    if (actual - expected).abs() < 1e-6 {
        Ok(())
    } else {
        Err(format!("expected {expected}, got {actual}"))
    }
}

fn skill_data(key: &str) -> Value {
    json!([mod_json(
        "SkillData",
        "LIST",
        &json!({ "key": key }),
        &json!([])
    )])
}

/// Spell that one second of cast time makes cost 100 Energy.
fn spell(id: &str) -> Value {
    skill_def(
        id,
        Some(1.0),
        &["Spell", "Damage", "Fire", "Triggerable"],
        &["spell", "hit"],
        &json!([{ "key": "min_fire", "value": 100.0 }, { "key": "max_fire", "value": 100.0 }]),
    )
}

fn with_level(mut skill: Value, key: &str, value: f64) -> Value {
    skill["levels"][0][key] = json!(value);
    skill
}

fn meta_support(id: &str) -> Value {
    let mut support = skill_def(
        id,
        None,
        &[],
        &[],
        &json!([{ "key": "energy_per_cast_time", "value": 10.0 }]),
    );
    support["is_support"] = json!(true);
    support["require_skill_types"] = json!(["Spell", "Triggerable", "AND"]);
    support["add_skill_types"] = json!(["Triggered"]);
    support["exclude_skill_types"] = json!(["InbuiltTrigger"]);
    support["supported_actor"] = json!("player");
    support
}

/// Evaluates a build with the meta gem `Meta`, the spells `First` and `Second` in it, and the
/// spell `Source` in another group. The main skill is `First`.
fn eval_meta(support: &str, socketed: &[&str], config: &str) -> Result<CalcOutput, String> {
    eval_meta_with(
        support,
        socketed,
        config,
        &spell("First"),
        &spell("Source"),
        false,
    )
}

/// Like [`eval_meta`], with the skills `first` and `source`. `calcs` is the calculation of the
/// Calcs tab, which records the breakdowns.
fn eval_meta_with(
    support: &str,
    socketed: &[&str],
    config: &str,
    first: &Value,
    source: &Value,
    calcs: bool,
) -> Result<CalcOutput, String> {
    let (tree, constants) = tree_and_constants(&[
        ("energy_per_cast_time", skill_data("energyPerCastTimeMs")),
        (
            "energy_from_skills",
            skill_data("maxEnergyFromSocketedSkills"),
        ),
        ("energy_per_metre", skill_data("energyPerMetreDodgeRolling")),
        ("energy_per_crit", skill_data("energyPerPowerOnCrit")),
        (
            "added_cast_time",
            json!([mod_json("TotalCastTime", "BASE", &Value::Null, &json!([]))]),
        ),
    ])?;
    let meta = skill_def(
        "Meta",
        Some(0.0),
        &["Buff", "Meta", "Triggers", "GeneratesEnergy"],
        &[],
        &json!([
            { "key": "energy_from_skills", "value": 1.0 },
            { "key": "energy_per_metre", "value": 2.0 },
            { "key": "energy_per_crit", "value": 1.0 }
        ]),
    );
    let skills = json!([meta, meta_support(support), first, spell("Second"), source]);
    let gems = json!([{
        "id": "G/Meta", "name": "Meta", "granted_effect_id": "Meta", "is_support": false,
        "natural_max_level": 20, "req_str": 0, "req_dex": 0, "req_int": 0,
        "additional_granted_effect_ids": [support], "secondary_granted_effect_id": null,
        "tags": []
    }]);
    let gem =
        |id: &str| format!(r#"<Gem nameSpec="{id}" skillId="{id}" level="1" enabled="true"/>"#);
    let group: String = socketed.iter().map(|id| gem(id)).collect();
    let xml = format!(
        r#"<Skill mainActiveSkill="2" enabled="true" includeInFullDPS="true">{}{group}</Skill><Skill enabled="true">{}</Skill>"#,
        gem("Meta"),
        gem("Source"),
    );
    let none = json!([]);
    let bundle = (&gems, &none, &skills);
    if calcs {
        calcs_fixture(&tree, &constants, bundle, ("", &xml, config))
    } else {
        eval_fixture(&tree, &constants, bundle, "", &xml, config)
    }
}

fn mods(lines: &str) -> String {
    format!(r#"<Input name="customMods" string="{lines}"/>"#)
}

#[test]
fn energy_costs_100_per_second_of_cast_time() -> Result<(), String> {
    let out = eval_meta(DODGE_SUPPORT, &["First"], "")?;
    near(num(&out, "MaxEnergy")?, 100.0)?;
    let both = eval_meta(DODGE_SUPPORT, &["First", "Second"], "")?;
    near(num(&both, "MaxEnergy")?, 200.0)?;
    // Modifiers to the total cast time count twice.
    let mut slow = spell("First");
    slow["stat_sets"][0]["constant_stats"] = json!([{ "key": "added_cast_time", "value": 0.5 }]);
    let slow = eval_meta_with(
        DODGE_SUPPORT,
        &["First"],
        "",
        &slow,
        &spell("Source"),
        false,
    )?;
    near(num(&slow, "MaxEnergy")?, 200.0)
}

#[test]
fn dodge_rolls_give_energy_for_each_whole_meter() -> Result<(), String> {
    // A roll covers 4 whole meters of 4.6 in one second, and each meter gives 2 Energy.
    let out = eval_meta(DODGE_SUPPORT, &["First"], "")?;
    near(num(&out, "EnergyPerSecond")?, 8.0)?;
    near(num(&out, "SkillTriggerRate")?, 4.0 / 50.0)?;
    near(num(&out, "Speed")?, 4.0 / 50.0)?;
    near(num(&out, "TriggerTime")?, 50.0 / 4.0)?;
    assert!(out.number("CastRate").is_none());
    assert!(out.number("TriggerRateCap").is_none());

    let farther = mods("+1 metre to Dodge Roll distance");
    let out = eval_meta(DODGE_SUPPORT, &["First"], &farther)?;
    near(num(&out, "EnergyPerSecond")?, 10.0)?;
    let faster = mods("44% faster Dodge Roll");
    let out = eval_meta(DODGE_SUPPORT, &["First"], &faster)?;
    near(num(&out, "EnergyPerSecond")?, 8.0 * 1.2)
}

#[test]
fn energy_modifiers_round_down_and_discard_the_excess() -> Result<(), String> {
    let more = mods("Meta Skills gain 33% increased Energy");
    let out = eval_meta(DODGE_SUPPORT, &["First"], &more)?;
    near(num(&out, "EnergyPerSecond")?, 2.66 * 4.0)?;
    // 38 meters give 101.08 Energy.
    near(num(&out, "SkillTriggerRate")?, 4.0 / 38.0)
}

#[test]
fn each_skill_rolls_to_refund_its_energy() -> Result<(), String> {
    let always = mods("Trigger Skills refund half of Energy spent");
    let out = eval_meta(DODGE_SUPPORT, &["First"], &always)?;
    near(num(&out, "SkillTriggerRate")?, 4.0 / 25.0)?;
    let half = mods("50% chance for Trigger Skills to refund half of Energy spent");
    let out = eval_meta(DODGE_SUPPORT, &["First", "Second"], &half)?;
    // 200 Energy minus no, one, or two refunds of 50 Energy.
    let events = 0.25 * 100.0 + 0.5 * 75.0 + 0.25 * 50.0;
    near(num(&out, "SkillTriggerRate")?, 4.0 / events)
}

#[test]
fn critical_hits_give_energy_up_to_the_monster_power() -> Result<(), String> {
    let source = || with_level(spell("Source"), "crit_chance", 10.0);
    let eval = |config: &str| {
        eval_meta_with(
            CRIT_SUPPORT,
            &["First"],
            config,
            &spell("First"),
            &source(),
            false,
        )
    };
    // One hit per second with 10% critical hit chance. The critical hit deals twice the Ailment
    // Threshold, and the Energy is capped at the 20 Monster Power of a unique enemy.
    let out = eval("")?;
    near(num(&out, "EnergyPerSecond")?, 2.0)?;
    near(num(&out, "SkillTriggerRate")?, 0.1 / 5.0)?;
    let out = eval(r#"<Input name="monsterPower" number="10"/>"#)?;
    near(num(&out, "SkillTriggerRate")?, 0.1 / 10.0)
}

#[test]
fn a_source_without_critical_hits_never_triggers() -> Result<(), String> {
    let out = eval_meta(CRIT_SUPPORT, &["First"], "")?;
    near(num(&out, "SkillTriggerRate")?, 0.0)?;
    near(num(&out, "Speed")?, 0.0)?;
    near(num(&out, "TotalDPS")?, 0.0)
}

#[test]
fn unsupported_meta_gems_and_missing_sources_use_self_cast() -> Result<(), String> {
    let out = eval_meta("SupportMetaCastOnMinionDeathPlayer", &["First"], "")?;
    assert!(out.number("SkillTriggerRate").is_none());
    near(num(&out, "Speed")?, 1.0)?;
    let warcry = skill_def("Source", Some(1.0), &["Warcry"], &["warcry"], &json!([]));
    let out = eval_meta_with(
        CRIT_SUPPORT,
        &["First"],
        "",
        &spell("First"),
        &warcry,
        false,
    )?;
    assert!(out.number("SkillTriggerRate").is_none());
    Ok(())
}

/// Evaluates a triggered skill, with a spell that other skills use as the source.
fn eval_triggered(id: &str, cooldown: Option<f64>, crit_chance: f64) -> Result<CalcOutput, String> {
    let (skills, xml) = triggered_skills(id, cooldown, crit_chance);
    let (tree, constants) = tree_and_constants(&[])?;
    let none = json!([]);
    let config = r#"<Input name="enemyFireResist" number="0"/>"#;
    eval_fixture(&tree, &constants, (&none, &none, &skills), "", &xml, config)
}

/// The skills of [`eval_triggered`], and the XML of their groups.
fn triggered_skills(id: &str, cooldown: Option<f64>, crit_chance: f64) -> (Value, String) {
    let mut triggered = skill_def(
        id,
        Some(1.0),
        &["Spell", "Damage", "InbuiltTrigger", "Triggered"],
        &["spell", "hit"],
        &json!([{ "key": "min_fire", "value": 10.0 }, { "key": "max_fire", "value": 10.0 }]),
    );
    if let Some(cooldown) = cooldown {
        triggered = with_level(triggered, "cooldown", cooldown);
    }
    let source = with_level(spell("Source"), "crit_chance", crit_chance);
    let xml = format!(
        r#"<Skill mainActiveSkill="1" enabled="true" includeInFullDPS="true"><Gem nameSpec="{id}" skillId="{id}" level="1" enabled="true"/></Skill>
        <Skill enabled="true"><Gem nameSpec="Source" skillId="Source" level="1" enabled="true"/></Skill>"#
    );
    (json!([triggered, source]), xml)
}

#[test]
fn critical_hits_trigger_after_the_cooldown() -> Result<(), String> {
    let out = eval_triggered("HollowResonancePlayer", Some(0.5), 10.0)?;
    near(num(&out, "EffectiveSourceRate")?, 1.0)?;
    // The expected wait for a 10% critical hit of one hit per second.
    near(num(&out, "SkillTriggerRate")?, 0.1)?;
    // The cooldown rounds up to 16 server ticks, and 0.1 triggers per second deal 10 damage each.
    near(num(&out, "TriggerRateCap")?, 30.303_030_303_030_3 / 16.0)?;
    near(num(&out, "TotalDPS")?, 1.0)?;
    let long = eval_triggered("HollowResonancePlayer", Some(2.5), 10.0)?;
    // The source wastes two hits during the cooldown of three hits.
    near(num(&long, "SkillTriggerRate")?, 1.0 / 12.0)
}

#[test]
fn every_use_of_a_spell_triggers_the_skill_of_dusk_vigil() -> Result<(), String> {
    let out = eval_triggered("UniqueDuskVigilTriggeredBlazingClusterPlayer", None, 0.0)?;
    near(num(&out, "SkillTriggerRate")?, 1.0)
}

#[test]
fn an_item_grants_the_triggered_version_of_a_skill() -> Result<(), String> {
    const UNIQUE_BOLT: &str = "UniqueBreachLightningBoltPlayer";
    let named = |mut skill: Value| {
        skill["name"] = json!("Lightning Bolt");
        skill
    };
    let mut version = named(spell(UNIQUE_BOLT));
    version["skill_types"] = json!(["Spell", "Damage", "InbuiltTrigger", "Triggered"]);
    let gem = |id: &str, skill: &str| {
        json!({
            "id": id, "name": "Lightning Bolt", "granted_effect_id": skill, "is_support": false,
            "natural_max_level": 20, "req_str": 0, "req_dex": 0, "req_int": 0,
            "additional_granted_effect_ids": [], "secondary_granted_effect_id": null, "tags": []
        })
    };
    let gems = json!([gem("G/Bolt", "Bolt"), gem("G/UniqueBolt", UNIQUE_BOLT)]);
    let source = with_level(spell("Source"), "crit_chance", 10.0);
    let skills = json!([named(spell("Bolt")), version, source]);
    let eval = |line: &str, skill: &str| {
        let xml = format!(
            r#"<Skill mainActiveSkill="1" enabled="true" source="Item:4:Choir of the Storm, Amulet" slot="Amulet"><Gem nameSpec="Lightning Bolt" skillId="{skill}" level="1" enabled="true"/></Skill>
            <Skill enabled="true"><Gem nameSpec="Source" skillId="Source" level="1" enabled="true"/></Skill>"#
        );
        let items = format!(
            "<Items activeItemSet=\"1\"><Item id=\"4\">Rarity: UNIQUE\nChoir of the Storm\nAmulet\nGrants Skill: Level 1 Lightning Bolt\n{line}</Item><ItemSet id=\"1\"><Slot name=\"Amulet\" itemId=\"4\"/></ItemSet></Items>"
        );
        let (tree, constants) = tree_and_constants(&[])?;
        eval_fixture(
            &tree,
            &constants,
            (&gems, &json!([]), &skills),
            &items,
            &xml,
            "",
        )
    };
    let triggered = eval("Trigger Lightning Bolt Skill on Critical Hit", UNIQUE_BOLT)?;
    near(num(&triggered, "SkillTriggerRate")?, 0.1)?;
    let used = eval("10% increased Cast Speed", "Bolt")?;
    assert!(used.number("SkillTriggerRate").is_none());
    Ok(())
}

#[test]
fn fake_hits_only_ignite() -> Result<(), String> {
    let mut wall = spell("Wall");
    wall["stat_sets"][0]["base_flags"] = json!(["spell", "hit", "fakeHit"]);
    let (tree, constants) = tree_and_constants(&[])?;
    let none = json!([]);
    let xml = r#"<Skill mainActiveSkill="1" enabled="true"><Gem nameSpec="Wall" skillId="Wall" level="1" enabled="true"/></Skill>"#;
    let skills = json!([wall]);
    let config = r#"<Input name="enemyFireResist" number="0"/>"#;
    let out = eval_fixture(&tree, &constants, (&none, &none, &skills), "", xml, config)?;
    near(num(&out, "AverageHit")?, 0.0)?;
    near(num(&out, "TotalDPS")?, 0.0)?;
    near(num(&out, "HeavyStunBuildupAvg")?, 0.0)?;
    assert!(num(&out, "IgniteDPS")? > 0.0);
    Ok(())
}

/// Evaluates the one skill of a build without equipped items.
fn eval_alone(skill: &Value, config: &str) -> Result<CalcOutput, String> {
    let (tree, constants) = tree_and_constants(&[])?;
    let none = json!([]);
    let id = skill["id"].as_str().unwrap_or_default();
    let xml = format!(
        r#"<Skill mainActiveSkill="1" enabled="true"><Gem nameSpec="{id}" skillId="{id}" level="1" enabled="true"/></Skill>"#
    );
    let skills = json!([skill]);
    let bundle = (&none, &none, &skills);
    eval_fixture(&tree, &constants, bundle, "", &xml, config)
}

#[test]
fn fake_hits_of_attacks_cannot_miss() -> Result<(), String> {
    let cloud = |flags: &[&str]| skill_def("Cloud", None, &["Attack"], flags, &json!([]));
    let config = r#"<Input name="enemyEvasion" number="100000"/>"#;
    let hit = eval_alone(&cloud(&["attack", "hit"]), config)?;
    assert!(num(&hit, "HitChance")? < 100.0);
    let fake = eval_alone(&cloud(&["attack", "hit", "fakeHit"]), config)?;
    near(num(&fake, "HitChance")?, 100.0)
}

#[test]
fn a_triggered_skill_without_a_source_has_the_speed_of_its_cooldown() -> Result<(), String> {
    let mut triggered = skill_def(
        "ElementalExpressionTriggeredPlayer",
        Some(0.0),
        &["Spell", "Damage"],
        &["spell", "hit"],
        &json!([]),
    );
    triggered["name"] = json!("Elemental Expression");
    let triggered = with_level(triggered, "cooldown", 0.2);
    let line = mods("Trigger Elemental Expression on Melee Critical Hit");
    // The cooldown rounds up to 7 server ticks.
    let out = eval_alone(&triggered, &line)?;
    near(num(&out, "Speed")?, 30.303_030_303_030_3 / 7.0)?;
    let untriggered = eval_alone(&triggered, "")?;
    near(num(&untriggered, "Speed")?, 0.0)
}

#[test]
fn the_default_attack_of_the_weapon_triggers_skills() -> Result<(), String> {
    let mut blade = skill_def(
        "RainOfBladesTriggeredPlayer",
        Some(1.0),
        &["Attack", "Damage", "InbuiltTrigger", "Triggered"],
        &["attack", "hit"],
        &json!([]),
    );
    blade["name"] = json!("Falling Blade");
    let shot = skill_def(
        "MeleeBowPlayer",
        None,
        &["Attack", "Projectile"],
        &["attack", "hit", "projectile"],
        &json!([]),
    );
    let (tree, constants) = tree_and_constants(&[])?;
    let none = json!([]);
    let skills = json!([blade, shot]);
    let bases = json!([weapon_base("Test Bow", "Bow", 10.0, 5.0, 1.5, None)]);
    let items = "<Items activeItemSet=\"1\"><Item id=\"1\">Rarity: NORMAL\nTest Bow</Item><ItemSet id=\"1\"><Slot name=\"Weapon 1\" itemId=\"1\"/></ItemSet></Items>";
    let rate = |group: &str| -> Result<Option<f64>, String> {
        let xml = format!(
            r#"<Skill mainActiveSkill="1" enabled="true"><Gem nameSpec="Falling Blade" skillId="RainOfBladesTriggeredPlayer" level="1" enabled="true"/></Skill>{group}"#
        );
        let bundle = (&none, &bases, &skills);
        let out = eval_fixture(&tree, &constants, bundle, items, &xml, "")?;
        Ok(out.number("SkillTriggerRate"))
    };
    assert!(rate("")?.is_some_and(|rate| rate > 0.0));
    // A saved group that the player disabled does not trigger.
    let disabled = r#"<Skill source="Default Attack" slot="Weapon 1" mainActiveSkill="1" enabled="false"><Gem nameSpec="Bow Shot" skillId="MeleeBowPlayer" level="1" enabled="true"/></Skill>"#;
    assert_eq!(rate(disabled)?, None);
    Ok(())
}
