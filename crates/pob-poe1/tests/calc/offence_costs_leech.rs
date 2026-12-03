//! Skill costs, leech and on-hit recovery, timing, the default attack, and weapon requirements
//! (`CalcOffence.lua`; see `spec/System/TestAttacks_spec.lua` and `TestDefence_spec.lua`).

use pob_data_gen::game_data::{GameDataBundle, SkillDef};
use pob_poe1::calc::Poe1CalcOutput;
use serde_json::{Value, json};

use super::defences::run_with_mods;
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

fn assert_close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-9,
        "expected {expected}, got {actual}"
    );
}

/// Runs the sword attacker with one notable node and test aura modifiers.
fn attacker_with(
    bundle: GameDataBundle,
    stats: &'static [&'static str],
    mods: &[(&str, &str, Value)],
) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    let gear = sword();
    let spec = Spec {
        gear: &gear,
        skill: true,
        nodes: &[2],
        ..Spec::default()
    };
    run_with_mods(
        bundle,
        mods,
        &spec,
        &[START_NODE, Node(2, "Test", "notable", stats)],
    )
}

/// Bundle where every level of the test skill has the given costs.
fn bundle_with_costs(costs: &[(&str, f64)]) -> Result<GameDataBundle, Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    for skill in bundle.skills.iter_mut().filter(|s| s.id == "TestStrike") {
        for level in &mut skill.levels {
            for (name, cost) in costs {
                level.cost.insert((*name).to_owned(), *cost);
            }
        }
    }
    Ok(bundle)
}

fn bundle_with_types(types: &[&str]) -> Result<GameDataBundle, Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    for skill in bundle.skills.iter_mut().filter(|s| s.id == "TestStrike") {
        skill
            .skill_types
            .extend(types.iter().map(|t| (*t).to_owned()));
    }
    Ok(bundle)
}

const LIFE_LEECH: &str = "2% of Physical Attack Damage Leeched as Life";
const ENERGY_SHIELD: &str = "+100 to maximum Energy Shield";

#[test]
fn review7_ghost_reaver_leeches_energy_shield_up_to_the_doubled_cap() -> TestResult {
    let stats: &[&str] = &[
        LIFE_LEECH,
        ENERGY_SHIELD,
        "Leech Energy Shield instead of Life",
        "Maximum total Energy Shield Recovery per second from Leech is doubled",
    ];
    let out = attacker_with(data()?, stats, &[])?;
    assert_eq!(out.stat("LifeLeech"), 0.0);
    assert_eq!(out.stat("LifeLeechRate"), 0.0);
    assert!(out.stat("EnergyShieldLeech") > 0.0);
    assert!(out.stat("EnergyShieldLeechRate") > 0.0);
    assert_close(
        out.stat("MaxEnergyShieldLeechRate"),
        out.stat("EnergyShield") * 0.2,
    );
    let plain = attacker_with(data()?, &[LIFE_LEECH, ENERGY_SHIELD], &[])?;
    assert!(plain.stat("LifeLeech") > 0.0);
    assert_eq!(plain.stat("EnergyShieldLeech"), 0.0);
    assert_close(
        plain.stat("MaxEnergyShieldLeechRate"),
        plain.stat("EnergyShield") * 0.1,
    );
    Ok(())
}

#[test]
fn review7_leech_on_critical_strike_only_counts_the_critical_pass() -> TestResult {
    let out = attacker_with(
        data()?,
        &["2% of Physical Attack Damage Leeched as Life on Critical Strike"],
        &[],
    )?;
    let crit = out.stat("CritChance") / 100.0;
    assert!(crit > 0.0);
    assert_close(
        out.stat("LifeLeech"),
        out.stat("PhysicalCritAverage") * 0.02 * crit,
    );
    Ok(())
}

#[test]
fn review7_totems_only_leech_life_to_the_player() -> TestResult {
    let stats: &[&str] = &[
        LIFE_LEECH,
        "Gain 3 Mana per Enemy Hit with Attacks",
        "Gain 5 Life per Enemy Killed",
        "5% of Damage dealt by your Totems is Leeched to you as Life",
    ];
    let normal = attacker_with(data()?, stats, &[])?;
    assert_eq!(normal.stat("ManaOnHit"), 3.0);
    assert_eq!(normal.stat("LifeOnKill"), 5.0);
    let normal_leech = normal.stat("LifeLeech");
    assert!(normal_leech > 0.0);

    let out = attacker_with(bundle_with_types(&["SummonsTotem"])?, stats, &[])?;
    assert_eq!(out.stat("ManaOnHit"), 0.0);
    assert_eq!(out.stat("LifeOnKill"), 0.0);
    let crit = out.stat("CritChance") / 100.0;
    let average =
        out.stat("PhysicalCritAverage") * crit + out.stat("PhysicalHitAverage") * (1.0 - crit);
    // Only the totem leech applies, and not the 2% of the attacker.
    assert_close(out.stat("LifeLeech"), average * 0.05);
    Ok(())
}

#[test]
fn review7_immortal_ambition_turns_life_leech_into_energy_shield_leech() -> TestResult {
    let stats: &[&str] = &[LIFE_LEECH, ENERGY_SHIELD];
    let plain = attacker_with(data()?, stats, &[])?;
    let rate = plain.stat("LifeLeechRate");
    assert!(rate > 0.0);
    assert_eq!(plain.stat("EnergyShieldLeechRate"), 0.0);
    let out = attacker_with(data()?, stats, &[("ImmortalAmbition", "FLAG", json!(true))])?;
    assert_eq!(out.stat("LifeLeechRate"), 0.0);
    assert_eq!(out.stat("LifeLeechPerHit"), 0.0);
    assert!(out.stat("EnergyShieldLeechRate") > 0.0);
    Ok(())
}

#[test]
fn review7_unaffected_by_non_instant_life_leech_keeps_only_instant_leech() -> TestResult {
    let stats: &[&str] = &[LIFE_LEECH, "Life Leech from Melee Damage is Instant"];
    let flag = [("UnaffectedByNonInstantLifeLeech", "FLAG", json!(true))];
    let out = attacker_with(data()?, stats, &flag)?;
    assert!(out.stat("LifeLeechInstantRate") > 0.0);
    assert_eq!(out.stat("LifeLeechInstances"), 0.0);
    assert_close(out.stat("LifeLeechRate"), out.stat("LifeLeechInstantRate"));
    let plain = attacker_with(data()?, &[LIFE_LEECH], &flag)?;
    assert_eq!(plain.stat("LifeLeechRate"), 0.0);
    assert_eq!(plain.stat("LifeLeechInstances"), 0.0);
    Ok(())
}

#[test]
fn review7_chaos_based_life_leech_ignores_other_damage() -> TestResult {
    let flag = [("LifeLeechBasedOnChaosDamage", "FLAG", json!(true))];
    let out = attacker_with(data()?, &[LIFE_LEECH], &flag)?;
    assert_eq!(out.stat("LifeLeech"), 0.0);
    let plain = attacker_with(data()?, &[LIFE_LEECH], &[])?;
    assert!(plain.stat("LifeLeech") > 0.0);
    Ok(())
}

#[test]
fn review7_triple_damage_on_critical_strike_adds_to_the_triple_chance() -> TestResult {
    let mods = [("TripleDamageChanceOnCrit", "BASE", json!(50.0))];
    let out = attacker_with(data()?, &[], &mods)?;
    let crit = out.stat("CritChance");
    assert!(crit > 0.0);
    assert_close(out.stat("TripleDamageChanceOnCrit"), 50.0);
    assert_close(out.stat("TripleDamageChance"), 50.0 * crit / 100.0);
    assert_close(
        out.stat("TripleDamageEffect"),
        out.stat("TripleDamageChance") / 50.0,
    );
    let plain = attacker_with(data()?, &[], &[])?;
    assert_eq!(plain.stat("TripleDamageChance"), 0.0);
    assert!(out.stat("AverageHit") > plain.stat("AverageHit"));
    Ok(())
}

#[test]
fn review7_upfront_energy_shield_cost_is_not_blocked_by_the_mana_redirect() -> TestResult {
    let bundle = bundle_with_costs(&[("Mana", 20.0), ("ES", 10.0)])?;
    let out = attacker_with(
        bundle,
        &["Energy Shield protects Mana instead of Life"],
        &[],
    )?;
    assert_eq!(out.stat("ManaCost"), 20.0);
    assert_eq!(out.stat("ESCost"), 10.0);
    // The mana cost is paid from energy shield and adds to the energy shield cost.
    assert_close(out.stat("ESPerSecondCost"), 30.0 * out.stat("Speed"));
    Ok(())
}

#[test]
fn review7_flat_cost_reductions_do_not_make_the_soul_cost_negative() -> TestResult {
    let bundle = bundle_with_costs(&[("Soul", 5.0)])?;
    let out = attacker_with(bundle, &[], &[("SoulCost", "BASE", json!(-10.0))])?;
    assert_eq!(out.stat("SoulCost"), 0.0);
    Ok(())
}

#[test]
fn review7_no_cost_efficiency_gives_no_finite_cost() -> TestResult {
    let bundle = bundle_with_costs(&[("Mana", 20.0)])?;
    let out = attacker_with(bundle, &[], &[("CostEfficiency", "INC", json!(-100.0))])?;
    assert_eq!(out.flags.get("ManaHasCost"), Some(&true));
    assert!(!out.stats.contains_key("ManaCost"));
    assert!(!out.stats.contains_key("ManaCostRaw"));
    assert!(!out.stats.contains_key("ManaPerSecondCost"));
    Ok(())
}

#[test]
fn review7_no_repeats_gives_no_cost_per_second() -> TestResult {
    let bundle = bundle_with_costs(&[("Mana", 20.0)])?;
    let out = attacker_with(bundle, &[], &[("RepeatCount", "BASE", json!(-1.0))])?;
    assert_eq!(out.stat("Repeats"), 0.0);
    assert_eq!(out.stat("ManaCost"), 20.0);
    assert_eq!(out.stat("ManaPerSecondCost"), 0.0);
    Ok(())
}

#[test]
fn review7_cooldown_never_ends_without_cooldown_recovery() -> TestResult {
    let mut bundle = data()?;
    for skill in bundle.skills.iter_mut().filter(|s| s.id == "TestStrike") {
        for level in &mut skill.levels {
            level.cooldown = Some(1.0);
        }
    }
    let out = attacker_with(bundle.clone(), &[], &[])?;
    assert!(out.stat("Cooldown") >= 1.0);
    let never = attacker_with(bundle, &[], &[("CooldownRecovery", "INC", json!(-100.0))])?;
    assert!(!never.stats.contains_key("Cooldown"));
    Ok(())
}

/// Runs a sword-wielding main hand with the given off hand and a dual wield only attack.
fn dual_wield_only(off_hand: Option<Gear>) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    let mut gear = sword().into_iter().collect::<Vec<_>>();
    gear.extend(off_hand);
    let spec = Spec {
        gear: &gear,
        skill: true,
        ..Spec::default()
    };
    run_with_mods(
        bundle_with_types(&["DualWieldOnly"])?,
        &[],
        &spec,
        &[START_NODE],
    )
}

#[test]
fn review7_dual_wield_only_skills_need_a_weapon_in_each_hand() -> TestResult {
    let offhand = |base: &str| Gear {
        slot: "Weapon 2",
        text: item(base, &["Quality: 0", "Physical Damage: 15"]),
    };
    assert_eq!(dual_wield_only(None)?.stat("CombinedDPS"), 0.0);
    let shield = dual_wield_only(Some(offhand("Buckler")))?;
    assert_eq!(shield.stat("CombinedDPS"), 0.0);
    let dual = dual_wield_only(Some(offhand("Rusted Sword")))?;
    assert!(dual.stat("TotalDPS") > 0.0);
    Ok(())
}

#[test]
fn review7_weapons_that_count_as_all_one_handed_types_use_those_skills() -> TestResult {
    let mut bundle = data()?;
    let mut bow = bundle
        .bases
        .iter()
        .find(|base| base.name == "Rusted Sword")
        .cloned()
        .ok_or("missing Rusted Sword")?;
    "Crude Bow".clone_into(&mut bow.name);
    "Bow".clone_into(&mut bow.item_type);
    bundle.bases.push(bow);
    add_copy(&mut bundle, "HeavyStrike")?;
    let group = "<Skill enabled=\"true\" mainActiveSkill=\"1\" slot=\"\">\
                 <Gem nameSpec=\"HeavyStrike\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/>\
                 </Skill>";
    let run_bow = |extra: &[&str]| {
        let mut lines = vec!["Quality: 0"];
        lines.extend_from_slice(extra);
        let gear = [Gear {
            slot: "Weapon 1",
            text: item("Crude Bow", &lines),
        }];
        run(
            &bundle,
            &Spec {
                gear: &gear,
                groups: group,
                ..Spec::default()
            },
            &[START_NODE],
        )
    };
    // Heavy Strike cannot use a bow, unless the bow counts as every one handed melee weapon.
    assert_eq!(run_bow(&[])?.stat("CombinedDPS"), 0.0);
    let counted = run_bow(&["Counts as all One Handed Melee Weapon Types"])?;
    assert!(counted.stat("TotalDPS") > 0.0);
    Ok(())
}
