//! Regression tests of `rev-phase4-wave12` `PoE` 1 findings and non-damaging ailment sources.

use pob_data_gen::game_data::GameDataBundle;
use pob_poe1::calc::Poe1CalcOutput;
use serde_json::{Value, json};

use super::buffs::{
    SkillSpec, add_skill, enable_determination_stat_map, eval_bundle, mapping_entry,
};
use super::wave11::run_with_extra_bases;
use crate::calc::wave4_defence_cluster_fixes::eval_main;
use crate::{Gear, Node, START, Spec, TestResult, constants, data, item, stat_set};

const START_NODE: Node = Node(START, "Marauder", "class_start", &[]);
const DETERMINATION: &str = "<Skill enabled=\"true\" slot=\"\"><Gem nameSpec=\"Determination\" \
    skillId=\"Determination\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/></Skill>";

fn gloves_group(attrs: &str, gem: &str) -> String {
    format!(
        "<Skill enabled=\"true\" slot=\"Gloves\" {attrs}><Gem nameSpec=\"{gem}\" skillId=\"{gem}\" \
         level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/></Skill>"
    )
}

fn crit_reduction(sockets: &str, groups: &str) -> Result<f64, Box<dyn std::error::Error>> {
    let node = Node(
        2,
        "NoCrit",
        "notable",
        &[
            "Take no extra damage from Critical Strikes if you have equipped Gloves with no Socketed Gems",
        ],
    );
    let gear = [Gear {
        slot: "Gloves",
        text: format!(
            "Rarity: RARE\nTest Item\nTest Gloves\n{sockets}Item Level: 80\nImplicits: 0\n"
        ),
    }];
    let spec = Spec {
        nodes: &[2],
        gear: &gear,
        groups,
        ..Spec::default()
    };
    let out = run_with_extra_bases(&spec, &[START_NODE, node], &[("Test Gloves", "Gloves")])?;
    Ok(out.stat("CritExtraDamageReduction"))
}

#[test]
fn p2_4_socketed_gems_skip_disabled_generated_and_unknown_gems_and_cap_by_sockets() -> TestResult {
    let enabled = gloves_group("", "TestStrike");
    let disabled = enabled.replace("enabled=\"true\" slot", "enabled=\"false\" slot");
    let generated = gloves_group("source=\"Item:1:Test Gloves\"", "TestStrike");
    let unknown = gloves_group("", "NoSuchGem");
    let sockets = "Sockets: R-G-B\n";
    assert_eq!(crit_reduction(sockets, "")?, 100.0);
    assert_eq!(crit_reduction(sockets, &enabled)?, 0.0);
    assert_eq!(crit_reduction(sockets, &disabled)?, 100.0);
    assert_eq!(crit_reduction(sockets, &generated)?, 100.0);
    assert_eq!(crit_reduction(sockets, &unknown)?, 100.0);
    // Without sockets, no gem fits the item.
    assert_eq!(crit_reduction("", &enabled)?, 100.0);
    Ok(())
}

#[test]
fn p2_5_self_applied_aura_counts_as_a_buff_on_you() -> TestResult {
    let mut bundle = data()?;
    enable_determination_stat_map(&mut bundle)?;
    let node = Node(
        2,
        "PerBuff",
        "notable",
        &["Regenerate 16 Life per second per Buff on you"],
    );
    let regen = |groups: &str| -> Result<f64, Box<dyn std::error::Error>> {
        let spec = Spec {
            nodes: &[2],
            groups,
            ..Spec::default()
        };
        let nodes = [START_NODE, Node(node.0, node.1, node.2, node.3)];
        Ok(eval_bundle(&spec, &nodes, &bundle, true)?.stat("LifeRegen"))
    };
    let plain = regen("")?;
    assert!((regen(DETERMINATION)? - (plain + 16.0)).abs() < 1e-6);
    Ok(())
}

/// Test skill with `RepeatCount` 1 and an optional `RepeatFinalDamage` scaled per power charge.
fn repeat_output(final_damage: bool) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    let mut consts = constants()?;
    let plain = json!([]);
    let per_charge = json!([{"type": "Multiplier", "var": "PowerCharge"}]);
    consts.skill_stat_map.insert(
        "test_repeat_count".to_owned(),
        mapping_entry("RepeatCount", "BASE", &Value::Null, 0, &plain)?,
    );
    consts.skill_stat_map.insert(
        "test_repeat_final".to_owned(),
        mapping_entry("RepeatFinalDamage", "MORE", &Value::Null, 0, &per_charge)?,
    );
    let mut value = serde_json::to_value(data()?)?;
    let skills = value["skills"].as_array_mut().ok_or("missing skills")?;
    let skill = skills
        .iter_mut()
        .find(|s| s["id"] == "TestStrike")
        .ok_or("missing TestStrike")?;
    let mut sets = stat_set("test_repeat_count", [1.0, 1.0]);
    if final_damage {
        sets[0]["stat_keys"] = json!(["test_repeat_count", "test_repeat_final"]);
        sets[0]["levels"][0]["stat_interpolation"] = json!([1, 1]);
        sets[0]["levels"][0]["values"] = json!([1.0, 10.0]);
    }
    skill["stat_sets"] = sets;
    let bundle: GameDataBundle = serde_json::from_value(value)?;
    let gear = [Gear {
        slot: "Weapon 1",
        text: item("Rusted Sword", &["Quality: 0"]),
    }];
    let config = [
        r#"<Input name="usePowerCharges" boolean="true"/>"#,
        r#"<Input name="overridePowerCharges" number="3"/>"#,
    ];
    let spec = Spec {
        gear: &gear,
        skill: true,
        config: &config,
        ..Spec::default()
    };
    eval_main(&bundle, &consts, &spec, &[START_NODE])
}

#[test]
fn p2_3_repeat_damage_uses_the_raw_mod_value_so_tags_apply_once() -> TestResult {
    let base = repeat_output(false)?.stat("AverageDamage");
    let with_final = repeat_output(true)?.stat("AverageDamage");
    // 10% per charge, averaged over 2 repeats: 5% x 3 charges = about +15%. Tags applied twice
    // would give about +45%. Per-type damage rounding keeps the ratio from being exact.
    let ratio = with_final / base;
    assert!(
        (1.1..1.2).contains(&ratio),
        "expected about x1.15, got x{ratio}"
    );
    Ok(())
}

fn skitterbot_bundle() -> Result<GameDataBundle, Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    for (id, types) in [
        ("Summon Skitterbots", &["Aura", "Spell"][..]),
        ("TestChillArea", &["Spell", "ChillingArea"][..]),
    ] {
        let mut spec = SkillSpec::spell(id, "dummy_stat", [1.0, 1.0], "Armour");
        spec.types = types;
        add_skill(&mut bundle, &spec)?;
    }
    Ok(bundle)
}

fn ailments(
    skill: &str,
    stats: &'static [&'static str],
) -> Result<(f64, f64), Box<dyn std::error::Error>> {
    let groups = format!(
        "<Skill enabled=\"true\" slot=\"\"><Gem nameSpec=\"{skill}\" skillId=\"{skill}\" \
         level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/></Skill>"
    );
    let spec = Spec {
        nodes: &[2],
        groups: &groups,
        ..Spec::default()
    };
    let nodes = [START_NODE, Node(2, "Bots", "notable", stats)];
    let out = eval_bundle(&spec, &nodes, &skitterbot_bundle()?, true)?;
    Ok((out.stat("CurrentChill"), out.stat("CurrentShock")))
}

#[test]
fn skitterbots_guarantee_chill_and_shock_scaled_by_ailment_effect() -> TestResult {
    assert_eq!(ailments("Summon Skitterbots", &[])?, (10.0, 15.0));
    let stats =
        &["30% increased effect of Non-Damaging Ailments inflicted by Summoned Skitterbots"];
    // 10 x 1.3 = 13 and 15 x 1.3 = 19.5, floored to 19.
    assert_eq!(ailments("Summon Skitterbots", stats)?, (13.0, 19.0));
    Ok(())
}

#[test]
fn chilling_area_skills_guarantee_chill() -> TestResult {
    assert_eq!(ailments("TestChillArea", &[])?, (10.0, 0.0));
    Ok(())
}

#[test]
fn dot_damage_uses_enemy_damage_taken_modifiers() -> TestResult {
    let gear = [Gear {
        slot: "Weapon 1",
        text: item(
            "Rusted Sword",
            &["Quality: 0", "Adds 100 to 100 Fire Damage"],
        ),
    }];
    let nodes = [
        START_NODE,
        Node(
            2,
            "Ignite",
            "notable",
            &[
                "Hits can't be Evaded",
                "Your Hits always Ignite",
                "Never deal Critical Strikes",
            ],
        ),
    ];
    let dps = |config: &[&str]| -> Result<f64, Box<dyn std::error::Error>> {
        let spec = Spec {
            gear: &gear,
            skill: true,
            nodes: &[2],
            config,
            ..Spec::default()
        };
        Ok(eval_main(&data()?, &constants()?, &spec, &nodes)?.stat("IgniteDPS"))
    };
    let resist = r#"<Input name="enemyFireResist" number="0"/>"#;
    let shocked = [
        resist,
        r#"<Input name="conditionEnemyShocked" boolean="true"/>"#,
        r#"<Input name="conditionShockEffect" number="50"/>"#,
    ];
    let plain = dps(&[resist])?;
    assert!(plain > 0.0);
    assert!((dps(&shocked)? / plain - 1.5).abs() < 1e-6);
    Ok(())
}
