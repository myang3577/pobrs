//! Skill costs, leech and on-hit recovery, timing, the default attack, and weapon requirements
//! (`CalcOffence.lua`; see `spec/System/TestAttacks_spec.lua` and `TestDefence_spec.lua`).

use pob_data_gen::game_data::{GameDataBundle, SkillDef};
use pob_poe1::calc::Poe1CalcOutput;

use super::wave4_defence_cluster_fixes::eval_main;
use crate::{Gear, Node, START, Spec, TestResult, aura_gem, constants, data, item};

const START_NODE: Node = Node(START, "Marauder", "class_start", &[]);

fn sword() -> [Gear; 1] {
    [Gear {
        slot: "Weapon 1",
        text: item("Rusted Sword", &["Quality: 0", "Physical Damage: 15"]),
    }]
}

fn test_skill(bundle: &GameDataBundle) -> Result<SkillDef, &'static str> {
    bundle
        .skills
        .iter()
        .find(|s| s.id == "TestStrike")
        .cloned()
        .ok_or("missing TestStrike")
}

/// Adds a copy of the test attack skill under another id.
fn add_copy(bundle: &mut GameDataBundle, id: &str) -> TestResult {
    let mut skill = test_skill(bundle)?;
    id.clone_into(&mut skill.id);
    id.clone_into(&mut skill.name);
    bundle.skills.push(skill);
    bundle
        .gems
        .push(serde_json::from_value(aura_gem(id, false))?);
    Ok(())
}

fn run(
    bundle: &GameDataBundle,
    spec: &Spec<'_>,
    nodes: &[Node],
) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    eval_main(bundle, &constants()?, spec, nodes)
}

/// Spec of the sword-wielding attacker with the given allocated nodes.
fn attacker<'a>(gear: &'a [Gear], nodes: &'a [u32]) -> Spec<'a> {
    Spec {
        gear,
        skill: true,
        nodes,
        ..Spec::default()
    }
}

/// Runs `attacker` with one notable node that has the given stats.
fn with_node(
    bundle: &GameDataBundle,
    stats: &'static [&'static str],
) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    let gear = sword();
    let node = Node(2, "Test", "notable", stats);
    run(bundle, &attacker(&gear, &[2]), &[START_NODE, node])
}

/// Gives every level of the test skill a base mana cost of 20.
fn costly_bundle() -> Result<GameDataBundle, Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    for skill in bundle.skills.iter_mut().filter(|s| s.id == "TestStrike") {
        for level in &mut skill.levels {
            level.cost.insert("Mana".to_owned(), 20.0);
        }
    }
    Ok(bundle)
}

#[test]
fn mana_cost_scales_with_increased_cost_and_gives_cost_per_second() -> TestResult {
    let out = with_node(&costly_bundle()?, &["20% increased Mana Cost of Skills"])?;
    assert_eq!(out.stat("ManaCost"), 24.0);
    assert!((out.stat("ManaCostRaw") - 24.0).abs() < 1e-9);
    assert_eq!(out.flags.get("ManaHasCost"), Some(&true));
    assert_eq!(out.flags.get("LifeHasCost"), Some(&false));
    assert_eq!(out.stat("LifeCost"), 0.0);
    let per_second = out.stat("ManaPerSecondCost");
    assert!((per_second - 24.0 * out.stat("Speed")).abs() < 1e-9);
    assert_eq!(out.stat("ManaCostPayablePool"), out.stat("ManaUnreserved"));
    Ok(())
}

#[test]
fn life_instead_of_mana_moves_the_cost() -> TestResult {
    let out = with_node(
        &costly_bundle()?,
        &["Removes all mana. Spend Life instead of Mana for Skills"],
    )?;
    assert_eq!(out.stat("LifeCost"), 20.0);
    assert_eq!(out.stat("ManaCost"), 0.0);
    assert_eq!(out.flags.get("LifeHasCost"), Some(&true));
    assert_eq!(out.flags.get("ManaHasCost"), Some(&false));
    Ok(())
}

#[test]
fn leech_rates_follow_the_hit_rate_and_caps() -> TestResult {
    let out = with_node(&data()?, &["2% of Physical Attack Damage Leeched as Life"])?;
    let hit_rate = out.stat("HitChance") / 100.0 * out.stat("Speed");
    let life = out.stat("Life");
    assert!((out.stat("LifeLeechInstanceRate") - life * 0.02).abs() < 1e-9);
    let duration = out.stat("LifeLeechDuration");
    assert!(duration > 0.0);
    assert!((out.stat("LifeLeechInstances") - duration * hit_rate).abs() < 1e-9);
    let rate = out.stat("LifeLeechRate");
    assert!(rate > 0.0 && rate <= out.stat("MaxLifeLeechRate") * out.stat("LifeRecoveryRateMod"));
    assert_eq!(
        out.stat("LifeLeechGainRate"),
        rate + out.stat("LifeOnHitRate")
    );
    assert_eq!(out.stat("ManaLeechRate"), 0.0);
    Ok(())
}

#[test]
fn on_hit_and_on_kill_recovery() -> TestResult {
    let out = with_node(
        &data()?,
        &[
            "Gain 3 Mana per Enemy Hit with Attacks",
            "Gain 5 Life per Enemy Killed",
        ],
    )?;
    let hit_rate = out.stat("HitChance") / 100.0 * out.stat("Speed");
    assert_eq!(out.stat("ManaOnHit"), 3.0);
    assert!((out.stat("ManaOnHitRate") - 3.0 * hit_rate).abs() < 1e-9);
    assert_eq!(out.stat("LifeOnKill"), 5.0);
    assert_eq!(out.stat("EnergyShieldOnKill"), 0.0);
    assert!((out.stat("ManaLeechGainRate") - 3.0 * hit_rate).abs() < 1e-9);
    Ok(())
}

#[test]
fn timing_and_hit_stats() -> TestResult {
    let gear = sword();
    let out = run(&data()?, &attacker(&gear, &[]), &[START_NODE])?;
    assert_eq!(out.stat("Repeats"), 1.0);
    assert_eq!(out.stat("DurationMod"), 1.0);
    assert!((out.stat("Time") - 1.0 / out.stat("Speed")).abs() < 1e-9);
    let crit = out.stat("CritChance") / 100.0;
    let effect = 1.0 - crit + crit * out.stat("CritMultiplier");
    assert!((out.stat("CritEffect") - effect).abs() < 1e-9);
    assert_eq!(out.stat("PreEffectiveCritChance"), 5.0);
    assert_eq!(out.stat("AverageBurstHits"), 1.0);
    assert_eq!(out.stat("AverageBurstDamage"), out.stat("AverageDamage"));
    assert_eq!(out.flags.get("ShowBurst"), Some(&false));
    Ok(())
}

#[test]
fn build_without_skill_uses_the_default_attack() -> TestResult {
    let mut bundle = data()?;
    add_copy(&mut bundle, "Melee")?;
    let out = run(&bundle, &Spec::default(), &[START_NODE])?;
    // Unarmed attack rate of 1.2 per second.
    assert_eq!(out.stat("Speed"), 1.2);
    assert!(out.stat("TotalDPS") > 0.0);
    assert_eq!(out.stat("CombinedDPS"), out.stat("TotalDPS"));
    Ok(())
}

#[test]
fn skill_without_a_usable_weapon_is_disabled() -> TestResult {
    let mut bundle = data()?;
    add_copy(&mut bundle, "HeavyStrike")?;
    let group = "<Skill enabled=\"true\" mainActiveSkill=\"1\" slot=\"\">\
                 <Gem nameSpec=\"HeavyStrike\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/>\
                 </Skill>";
    let spec = Spec {
        groups: group,
        ..Spec::default()
    };
    // Heavy Strike requires a mace, axe, sword, or staff, so it cannot attack unarmed.
    let unarmed = run(&bundle, &spec, &[START_NODE])?;
    assert_eq!(unarmed.stat("CombinedDPS"), 0.0);
    assert_eq!(unarmed.stat("FullDotDPS"), 0.0);
    assert!(!unarmed.stats.contains_key("Speed"));
    let gear = sword();
    let armed = run(
        &bundle,
        &Spec {
            gear: &gear,
            ..spec
        },
        &[START_NODE],
    )?;
    assert!(armed.stat("TotalDPS") > 0.0);
    Ok(())
}
