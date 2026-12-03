//! Regression tests for `rev-phase4-wave10` `PoE` 1 findings (`P1-1`, `P1-3`, `P2-6`..`P2-9`).

use pob_poe1::calc::calculate_build_with_constants;
use serde_json::{Value, json};

use super::buffs::{SkillSpec, add_skill, eval_bundle};
use crate::run_with_constants;
use crate::{Gear, Node, START, Spec, TestResult, build_xml, constants, data, item, run, tree};

const START_NODE: Node = Node(START, "Marauder", "class_start", &[]);

fn check_near(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-6,
        "expected {expected}, got {actual}"
    );
}

fn eval_cooldown_skill(
    id: &str,
    mod_name: &str,
    mod_type: &str,
    mod_val: Value,
    cooldown: f64,
    stored_uses: u32,
    nodes: &[Node],
) -> Result<f64, Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    add_skill(
        &mut bundle,
        &SkillSpec {
            id,
            is_support: false,
            types: &["Spell", "Cooldown"],
            req: &[],
            add: &[],
            excl: &[],
            stat_key: "dummy_stat",
            vals: [1.0, 1.0],
            mod_name,
            mod_type,
            mod_val,
            kw_flags: 0,
            tags: json!([]),
        },
    )?;
    let skill = bundle.skills.last_mut().ok_or("missing cooldown skill")?;
    skill.levels[0].cooldown = Some(cooldown);
    skill.levels[0].stored_uses = Some(stored_uses);

    let groups = format!(
        r#"<Skill enabled="true" mainActiveSkill="1" slot="">
            <Gem nameSpec="{id}" skillId="{id}" level="1" quality="0" enabled="true" count="1"/>
        </Skill>"#
    );
    let alloc: Vec<u32> = nodes.iter().skip(1).map(|n| n.0).collect();
    let out = eval_bundle(
        &Spec {
            nodes: &alloc,
            groups: &groups,
            ..Spec::default()
        },
        nodes,
        &bundle,
        false,
    )?;
    Ok(out.stat("Cooldown"))
}

#[test]
fn p1_1_minimum_fortification_applies_without_fortified_flag() -> TestResult {
    let min_node = Node(2, "MinFort", "notable", &["You have 10 Fortification"]);
    let plain = run_with_constants(&Spec::default(), &[START_NODE])?;
    let fort = run_with_constants(
        &Spec {
            nodes: &[2],
            ..Spec::default()
        },
        &[START_NODE, min_node],
    )?;
    assert_eq!(fort.stat("FortificationStacks"), 10.0);
    assert_eq!(fort.stat("MinimumFortification"), 10.0);
    assert_eq!(fort.stat("FortificationEffect"), 10.0);
    // -10% DamageTakenWhenHit MORE multiplies hit taken by 0.90.
    check_near(
        fort.stat("PhysicalTakenHit"),
        plain.stat("PhysicalTakenHit") * 0.9,
    );
    Ok(())
}

#[test]
fn p1_1_speedup_does_not_double_count_recoupable_damage() -> TestResult {
    // Large life pool (over 4000) with small incoming hit (~100) triggers speedup recursion.
    let big_life_and_recoup = Node(
        2,
        "BigRecoup",
        "notable",
        &[
            "+4000 to maximum Life",
            "10% of Damage Taken Recouped as Life",
        ],
    );
    let out = run_with_constants(
        &Spec {
            nodes: &[2],
            ..Spec::default()
        },
        &[START_NODE, big_life_and_recoup],
    )?;
    let pool = out.stat("Life");
    let taken = out.stat("PhysicalRecoupableDamageTaken");
    // Upstream tracks recoup only in the top-level run, so damage taken stays near the pool.
    assert!(taken > 0.0, "expected recoupable damage, got {taken}");
    assert!(
        taken <= pool * 1.5,
        "speedup sub-runs must not double count recoupable damage (<= {}), got {taken}",
        pool * 1.5
    );
    check_near(out.stat("TotalLifeRecoupRecovery"), taken * 0.10);
    Ok(())
}

#[test]
fn p2_6_cooldown_rounds_overrides_and_skips_rounding_for_multi_use() -> TestResult {
    let tick_05 = (0.5_f64 / 0.033).ceil() * 0.033;

    // Single-use skill with cooldown override 0.5 -> rounded to server tick (0.528).
    let cd_single = eval_cooldown_skill(
        "SingleUseCd",
        "CooldownRecovery",
        "OVERRIDE",
        json!(0.5),
        1.0,
        1,
        &[START_NODE],
    )?;
    check_near(cd_single, tick_05);

    // Multi-use skill (storedUses = 2) with 0.5s cooldown -> NOT rounded (0.5).
    let cd_multi = eval_cooldown_skill(
        "MultiUseCd",
        "Dummy",
        "BASE",
        json!(0.0),
        0.5,
        2,
        &[START_NODE],
    )?;
    check_near(cd_multi, 0.5);

    // AdditionalCooldownUses > 0 also skips rounding.
    let extra_use = Node(2, "ExtraUse", "notable", &["+1 Cooldown Use"]);
    let cd_extra = eval_cooldown_skill(
        "SingleBaseCd",
        "Dummy",
        "BASE",
        json!(0.0),
        0.5,
        1,
        &[START_NODE, extra_use],
    )?;
    check_near(cd_extra, 0.5);
    Ok(())
}

#[test]
fn p2_7_weapon_range_takes_minimum_across_dual_wielded_hands() -> TestResult {
    let bundle = data()?;
    // Add a MeleeSingleTarget skill and a shorter off-hand weapon (range 9 vs Rusted Sword 11).
    let mut bundle_val = serde_json::to_value(&bundle)?;
    let mut short_sword = bundle_val["bases"][5].clone();
    short_sword["name"] = json!("Short Claw");
    short_sword["item_type"] = json!("Claw");
    short_sword["weapon"]["range"] = json!(9);
    bundle_val["bases"]
        .as_array_mut()
        .ok_or("bases array")?
        .push(short_sword);
    for skill in bundle_val["skills"].as_array_mut().ok_or("skills array")? {
        if skill["id"] == "TestStrike" {
            skill["skill_types"]
                .as_array_mut()
                .ok_or("skill_types")?
                .push(json!("MeleeSingleTarget"));
        }
    }
    let bundle: pob_data_gen::game_data::GameDataBundle = serde_json::from_value(bundle_val)?;

    let gear = [
        Gear {
            slot: "Weapon 1",
            text: item("Rusted Sword", &[]),
        },
        Gear {
            slot: "Weapon 2",
            text: item("Short Claw", &[]),
        },
    ];
    let spec = Spec {
        gear: &gear,
        skill: true,
        ..Spec::default()
    };
    let out = calculate_build_with_constants(
        &build_xml(&spec)?,
        &tree(&[START_NODE])?,
        &bundle,
        Some(&constants()?),
    )?;
    // min(100, 11, 9) + 2 = 11.
    check_near(out.stat("WeaponRange"), 11.0);
    check_near(out.stat("WeaponRangeMetre"), 1.1);
    Ok(())
}

#[test]
fn p2_8_fortify_adds_buff_on_self_and_preserves_negative_over_20() -> TestResult {
    let fort_node = Node(
        2,
        "FortBuff",
        "notable",
        &[
            "You have 10 Fortification",
            "Regenerate 16 Life per second per Buff on you",
        ],
    );
    let plain = run(&Spec::default(), &[START_NODE])?;
    let fort = run(
        &Spec {
            nodes: &[2],
            config: &[r#"<Input name="customMods" string="-10 to Maximum Fortification"/>"#],
            ..Spec::default()
        },
        &[START_NODE, fort_node],
    )?;
    // Max stacks = 20 - 10 = 10 -> FortificationStacksOver20 = -10.
    assert_eq!(fort.stat("MaximumFortification"), 10.0);
    assert_eq!(fort.stat("FortificationStacksOver20"), -10.0);
    // Fortification adds 1 to BuffOnSelf -> +16 LifeRegen over plain.
    check_near(fort.stat("LifeRegen"), plain.stat("LifeRegen") + 16.0);
    Ok(())
}

#[test]
fn p2_9_pious_path_skips_transfer_when_source_recovery_rate_is_zero() -> TestResult {
    let pious = Node(
        2,
        "Pious",
        "notable",
        &[
            "Physical Damage Mitigated by Armour is Recouped as Life",
            "Life Regeneration is applied to Energy Shield instead",
            "100% reduced Life Recovery rate",
            "+1000 to Armour",
            "+100 to maximum Energy Shield",
        ],
    );
    // Verify finite ES recoup output when source life recovery rate is 0.
    let out = run_with_constants(
        &Spec {
            nodes: &[2],
            config: &[
                r#"<Input name="customMods" string="Life Regeneration applies to Energy Shield instead&#10;100% reduced Life Recovery rate&#10;10% of Damage Taken Recouped as Life&#10;Physical Damage Mitigated by Hits grants 10% Life Recoup"/>"#,
            ],
            ..Spec::default()
        },
        &[START_NODE, pious],
    )?;
    assert!(out.stat("EnergyShieldRecoupRecoveryMax").is_finite());
    assert!(out.stat("EnergyShieldRecoupRecoveryAvg").is_finite());
    Ok(())
}
