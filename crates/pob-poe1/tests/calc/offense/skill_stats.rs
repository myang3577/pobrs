//! Main skill offense.

use serde_json::json;

use crate::{Gear, Node, Spec, TestResult, aura_gem, base_json, constants, data, item, run};

use crate::calc::fixtures::{START_NODE, eval_main, make_spell_skill, rusted_sword};
use crate::calc::skill_fixtures::add_skill_types;

#[test]
fn attack_skill_speed_crit_and_damage() -> TestResult {
    let gear = [Gear {
        slot: "Weapon 1",
        text: item("Rusted Sword", &["Quality: 0", "Physical Damage: 15"]),
    }];
    let spec = Spec {
        gear: &gear,
        skill: true,
        ..Spec::default()
    };
    let out = run(&spec, &[START_NODE])?;
    assert_eq!(out.stat("Speed"), 1.5);
    assert_eq!(out.stat("CritChance"), 5.0);
    assert_eq!(out.stat("CritMultiplier"), 1.5);
    // 6 percent increased melee physical damage from 32 Strength.
    // The physical hit rounds to whole numbers: 15 * 1.06 = 15.9.
    let hit = 16.0 * (1.0 + 0.05 * 0.5);
    let chance = out.stat("AccuracyHitChance");
    assert!((5.0..=100.0).contains(&chance));
    assert!((out.stat("AverageDamage") - hit * chance / 100.0).abs() < 1e-9);
    assert!((out.stat("TotalDPS") - out.stat("AverageDamage") * 1.5).abs() < 1e-9);
    Ok(())
}

#[test]
fn lightning_luck_only_changes_non_critical_damage_rolls() -> TestResult {
    let gear = [Gear {
        slot: "Weapon 1",
        text: item(
            "Rusted Sword",
            &["Quality: 0", "Adds 30 to 90 Lightning Damage"],
        ),
    }];
    let nodes = [
        START_NODE,
        Node(
            2,
            "Lightning Luck",
            "notable",
            &["Lightning Damage with Non-Critical Strikes is Lucky"],
        ),
    ];
    let calc = |selected: &[u32]| {
        run(
            &Spec {
                gear: &gear,
                skill: true,
                nodes: selected,
                config: &[r#"<Input name="enemyLightningResist" number="0"/>"#],
                ..Spec::default()
            },
            &nodes,
        )
    };
    let plain = calc(&[])?;
    let lucky = calc(&[2])?;
    assert_eq!(plain.stat("MainHand.LightningHitAverage"), 60.0);
    assert_eq!(lucky.stat("MainHand.LightningHitAverage"), 70.0);
    assert_eq!(
        plain.stat("MainHand.LightningCritAverage"),
        lucky.stat("MainHand.LightningCritAverage")
    );
    Ok(())
}

#[test]
fn build_without_skill_has_no_offense_stats() -> TestResult {
    let out = run(&Spec::default(), &[START_NODE])?;
    assert!(!out.stats.contains_key("TotalDPS"));
    Ok(())
}

/// Main skill group with the spell `FireHit`.
const SPELL_GROUP: &str = "<Skill enabled=\"true\" mainActiveSkill=\"1\" slot=\"\">\
                           <Gem nameSpec=\"FireHit\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/>\
                           </Skill>";

/// Game data with the spell `FireHit` added.
fn spell_data() -> Result<pob_data_gen::game_data::GameDataBundle, Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    bundle
        .gems
        .push(serde_json::from_value(aura_gem("FireHit", false))?);
    bundle
        .skills
        .push(serde_json::from_value(make_spell_skill("FireHit", "Fire"))?);
    Ok(bundle)
}

#[test]
fn weapon_flags_do_not_leak_to_spells_and_cover_1h_unarmed() -> TestResult {
    let mut bundle = spell_data()?;
    let consts = constants()?;
    bundle.bases.push(serde_json::from_value(base_json(
        "Driftwood Wand",
        "Wand",
        &json!(null),
        &json!({
            "phys_min": 5, "phys_max": 10, "fire_min": 0, "fire_max": 0,
            "cold_min": 0, "cold_max": 0, "lightning_min": 0, "lightning_max": 0,
            "chaos_min": 0, "chaos_max": 0, "crit_chance_base": 7.0,
            "attack_rate_base": 1.4, "range": 120, "reload_time_base": null
        }),
    ))?);
    let nodes = [
        START_NODE,
        Node(
            2,
            "WeaponMods",
            "notable",
            &[
                "Hits can't be Evaded",
                "100% increased Damage with Wands",
                "100% increased Damage with One Handed Weapons",
                "100% increased Damage with Unarmed Attacks",
            ],
        ),
    ];
    let wand_gear = [Gear {
        slot: "Weapon 1",
        text: item("Driftwood Wand", &["Quality: 0"]),
    }];
    let spell_out = eval_main(
        &bundle,
        &consts,
        &Spec {
            gear: &wand_gear,
            nodes: &[2],
            groups: SPELL_GROUP,
            config: &[r#"<Input name="enemyFireResist" number="0"/>"#],
            ..Spec::default()
        },
        &nodes,
    )?;
    // Spell with a Wand does NOT get "+100% increased Damage with Wands" -> stays at base 10.0.
    assert_eq!(spell_out.stat("FireHitAverage"), 10.0);

    let sword_gear = [Gear {
        slot: "Weapon 1",
        text: item(
            "Rusted Sword",
            &["Quality: 0", "Adds 90 to 80 Physical Damage"],
        ),
    }];
    let sword_out = eval_main(
        &bundle,
        &consts,
        &Spec {
            gear: &sword_gear,
            skill: true,
            nodes: &[2],
            ..Spec::default()
        },
        &nodes,
    )?;
    assert_eq!(sword_out.stat("MainHand.PhysicalHitAverage"), 206.0);

    let unarmed_out = eval_main(
        &bundle,
        &consts,
        &Spec {
            skill: true,
            nodes: &[2],
            ..Spec::default()
        },
        &nodes,
    )?;
    // Marauder unarmed: 2..8 * 2.06 = round(4.12)..round(16.48) = 4..16 -> avg 10.0.
    assert_eq!(unarmed_out.stat("MainHand.PhysicalHitAverage"), 10.0);
    Ok(())
}

/// Evaluates the main attack with a `Rusted Sword` that deals 15 physical damage.
fn sword_attack(
    config: &[&str],
) -> Result<pob_poe1::calc::Poe1CalcOutput, Box<dyn std::error::Error>> {
    let gear = rusted_sword();
    let spec = Spec {
        gear: &gear,
        skill: true,
        config,
        ..Spec::default()
    };
    run(&spec, &[START_NODE])
}

#[test]
fn lucky_critical_strike_chance_rolls_twice() -> TestResult {
    let crit = |config: &[&str]| -> Result<(f64, f64), Box<dyn std::error::Error>> {
        let out = sword_attack(config)?;
        Ok((out.stat("PreEffectiveCritChance"), out.stat("CritChance")))
    };
    let (plain_pre, plain) = crit(&[])?;
    let lucky = [r#"<Input name="customMods" string="Your Critical Strike Chance is Lucky"/>"#];
    let (lucky_pre, lucky_chance) = crit(&lucky)?;
    // The pre-effective chance ignores luck: 5 percent becomes 1 - 0.95^2 = 9.75 percent.
    assert_eq!(lucky_pre, plain_pre);
    let accuracy_chance = plain / plain_pre;
    assert!((lucky_chance - 9.75 * accuracy_chance).abs() < 1e-9);
    Ok(())
}

const BIFURCATE: &str = r#"<Input name="customMods" string="Spell Critical Strike Chance bifurcates&#10;+50% to Global Critical Strike Chance"/>"#;

/// Evaluates the spell skill `FireHit` (no base critical strike chance) with config inputs.
fn spell_crit(
    config: &[&str],
) -> Result<pob_poe1::calc::Poe1CalcOutput, Box<dyn std::error::Error>> {
    let bundle = spell_data()?;
    let consts = constants()?;
    eval_main(
        &bundle,
        &consts,
        &Spec {
            config,
            groups: SPELL_GROUP,
            ..Spec::default()
        },
        &[START_NODE],
    )
}

#[test]
fn bifurcated_spell_crit_adds_the_second_roll_to_chance_and_multiplier() -> TestResult {
    let plain = spell_crit(&[
        r#"<Input name="customMods" string="+50% to Global Critical Strike Chance"/>"#,
    ])?;
    assert_eq!(plain.stat("CritChance"), 50.0);
    let base_multiplier = plain.stat("CritMultiplier");
    let out = spell_crit(&[BIFURCATE])?;
    assert_eq!(out.stat("PreBifurcateCritChance"), 50.0);
    assert_eq!(out.stat("CritChance"), 75.0);
    // Both rolls succeed 25% of the time, which is a third of the 75% effective crits
    // (`CritBifurcates` = 4/3), so the extra damage grows by a third.
    let extra = base_multiplier - 1.0;
    assert!((out.stat("CritMultiplier") - (1.0 + extra * 4.0 / 3.0)).abs() < 1e-9);
    Ok(())
}

#[test]
fn bifurcation_is_limited_to_spells() -> TestResult {
    let gear = [Gear {
        slot: "Weapon 1",
        text: item("Rusted Sword", &["Quality: 0", "Physical Damage: 15"]),
    }];
    let run_attack = |config: &[&str]| {
        let spec = Spec {
            gear: &gear,
            skill: true,
            config,
            ..Spec::default()
        };
        run(&spec, &[START_NODE])
    };
    let plain = run_attack(&[])?;
    let bifurcated = run_attack(&[
        r#"<Input name="customMods" string="Spell Critical Strike Chance bifurcates"/>"#,
    ])?;
    assert_eq!(bifurcated.stat("CritChance"), plain.stat("CritChance"));
    assert_eq!(
        bifurcated.stat("CritMultiplier"),
        plain.stat("CritMultiplier")
    );
    Ok(())
}

#[test]
fn brittle_adds_to_the_critical_strike_chance_of_hits() -> TestResult {
    let gear = [Gear {
        slot: "Weapon 1",
        text: item("Rusted Sword", &["Quality: 0", "Physical Damage: 15"]),
    }];
    let pre_effective = |config: &[&str]| -> Result<f64, Box<dyn std::error::Error>> {
        let spec = Spec {
            gear: &gear,
            skill: true,
            config,
            ..Spec::default()
        };
        Ok(run(&spec, &[START_NODE])?.stat("PreEffectiveCritChance"))
    };
    let brittle = [
        r#"<Input name="conditionEnemyBrittle" boolean="true"/>"#,
        r#"<Input name="conditionBrittleEffect" number="4"/>"#,
    ];
    // The sword has 5 percent base critical strike chance, and Brittle adds 4.
    assert_eq!(pre_effective(&[])?, 5.0);
    assert_eq!(pre_effective(&brittle)?, 9.0);
    Ok(())
}

#[test]
fn luck_variants_and_every_sixth_spell_crit_parse_from_item_text() -> TestResult {
    let custom = |lines: &str| {
        format!(
            r#"<Input name="customMods" string="+20% to Global Critical Strike Chance&#10;Your Critical Strike Chance is Lucky&#10;{lines}"/>"#
        )
    };
    let pre = |lines: &str| -> Result<f64, Box<dyn std::error::Error>> {
        Ok(spell_crit(&[&custom(lines)])?.stat("PreBifurcateCritChance"))
    };
    assert!((pre("")? - 36.0).abs() < 1e-9);
    assert!((pre("Your Lucky or Unlucky effects are instead Unexciting")? - 10.4).abs() < 1e-9);
    let extreme =
        "Your Lucky or Unlucky effects use the best or worst from three rolls instead of two";
    assert!((pre(extreme)? - 48.8).abs() < 1e-9);
    let sixth = "Every sixth time you cast each Spell, All Hits are Critically Strikes These effects do not apply to Reservation, Duration or Channelling Spells";
    let out = spell_crit(&[&custom(sixth)])?;
    assert!((out.stat("CritChance") - (5.0 * 36.0 + 100.0) / 6.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn always_critical_override_ignores_other_critical_strike_chance_modifiers() -> TestResult {
    let out = spell_crit(&[
        r#"<Input name="customMods" string="+10% to Global Critical Strike Chance&#10;Your Hits are always Critical Strikes"/>"#,
    ])?;
    assert_eq!(out.stat("PreEffectiveCritChance"), 100.0);
    assert_eq!(out.stat("CritChance"), 100.0);
    Ok(())
}

/// Sword attack with zero accuracy rating and the given extra custom modifier lines.
fn zero_accuracy_attack(
    extra_mods: &str,
) -> Result<pob_poe1::calc::Poe1CalcOutput, Box<dyn std::error::Error>> {
    let gear = [Gear {
        slot: "Weapon 1",
        text: item("Rusted Sword", &["Quality: 0", "Physical Damage: 15"]),
    }];
    let custom =
        format!(r#"<Input name="customMods" string="100% less Accuracy Rating{extra_mods}"/>"#);
    run(
        &Spec {
            gear: &gear,
            skill: true,
            config: &[custom.as_str()],
            ..Spec::default()
        },
        &[START_NODE],
    )
}

#[test]
fn always_critical_override_is_not_reduced_by_attack_accuracy() -> TestResult {
    let out = zero_accuracy_attack("&#10;Your Hits are always Critical Strikes")?;
    assert_eq!(out.stat("AccuracyHitChance"), 5.0);
    assert_eq!(out.stat("PreEffectiveCritChance"), 100.0);
    assert_eq!(out.stat("CritChance"), 100.0);
    Ok(())
}

#[test]
fn attack_critical_chance_is_reduced_by_accuracy_without_an_always_critical_override() -> TestResult
{
    let out = zero_accuracy_attack("")?;
    assert_eq!(out.stat("AccuracyHitChance"), 5.0);
    assert_eq!(out.stat("PreEffectiveCritChance"), 5.0);
    assert_eq!(out.stat("CritChance"), 5.0 * 5.0 / 100.0);
    Ok(())
}

#[test]
fn enemy_unnerved_increases_spell_damage_taken_only() -> TestResult {
    let hit = |config: &[&str]| -> Result<f64, Box<dyn std::error::Error>> {
        let neutral = [
            r#"<Input name="enemyIsBoss" string="None"/>"#,
            r#"<Input name="enemyFireResist" number="0"/>"#,
        ];
        let config: Vec<&str> = neutral.iter().chain(config).copied().collect();
        Ok(spell_crit(&config)?.stat("FireHitAverage"))
    };
    let plain = hit(&[])?;
    let unnerved = hit(&[r#"<Input name="conditionEnemyUnnerved" boolean="true"/>"#])?;
    let intimidated = hit(&[r#"<Input name="conditionEnemyIntimidated" boolean="true"/>"#])?;
    assert!((unnerved / plain - 1.1).abs() < 1e-9);
    assert_eq!(intimidated, plain);
    Ok(())
}

#[test]
fn critical_strike_chance_scales_with_the_lower_of_strength_and_intelligence() -> TestResult {
    let out = spell_crit(&[
        r#"<Input name="customMods" string="+50% to Global Critical Strike Chance&#10;1% increased Critical Strike Chance per point of Strength or Intelligence, whichever is lower"/>"#,
    ])?;
    let lower = out.stat("Str").min(out.stat("Int"));
    assert!(lower > 0.0);
    assert!((out.stat("CritChance") - 50.0 * (1.0 + lower / 100.0)).abs() < 0.01);
    Ok(())
}

/// Average hit of `FireHit` with the skill `base_mods` and extra skill types.
fn fire_hit_with(
    base_mods: &serde_json::Value,
    types: &[&str],
) -> Result<pob_poe1::calc::Poe1CalcOutput, Box<dyn std::error::Error>> {
    let mut bundle = spell_data()?;
    let skill = bundle
        .skills
        .iter_mut()
        .find(|skill| skill.id == "FireHit")
        .ok_or("missing skill")?;
    skill.base_mods = serde_json::from_value(base_mods.clone())?;
    add_skill_types(skill, types);
    eval_main(
        &bundle,
        &constants()?,
        &Spec {
            groups: SPELL_GROUP,
            config: &[r#"<Input name="enemyFireResist" number="0"/>"#],
            ..Spec::default()
        },
        &[START_NODE],
    )
}

#[test]
fn dps_modifiers_scale_total_dps_but_not_the_hit() -> TestResult {
    let plain = fire_hit_with(&json!([]), &[])?;
    let scaled = fire_hit_with(
        &json!([{"name": "DPS", "mod_type": "MORE", "value": 50, "flags": 0,
            "keyword_flags": 0, "tags": []}]),
        &[],
    )?;
    assert_eq!(scaled.stat("FireHitAverage"), plain.stat("FireHitAverage"));
    let ratio = scaled.stat("TotalDPS") / plain.stat("TotalDPS");
    assert!((ratio - 1.5).abs() < 1e-9, "ratio {ratio}");
    Ok(())
}

#[test]
fn skill_modifiers_scale_with_the_chain_count() -> TestResult {
    let chains = json!([
        {"name": "ChainCountMax", "mod_type": "BASE", "value": 2, "flags": 0,
            "keyword_flags": 0, "tags": []},
        {"name": "Damage", "mod_type": "INC", "value": 10, "flags": 0, "keyword_flags": 0,
            "tags": [{"type": "PerStat", "stat": "ChainMax"}]},
    ]);
    let plain = fire_hit_with(&json!([]), &["Chains"])?;
    let out = fire_hit_with(&chains, &["Chains"])?;
    assert_eq!(out.stat("ChainMax"), 2.0);
    // 10% increased Damage for each of the 2 chains.
    let ratio = out.stat("FireHitAverage") / plain.stat("FireHitAverage");
    assert!((ratio - 1.2).abs() < 1e-9, "ratio {ratio}");
    Ok(())
}

#[test]
fn a_skill_with_critical_strike_chance_counts_as_having_crit_in_the_past_8_seconds() -> TestResult {
    let hit = |mods: &str| -> Result<(f64, f64), Box<dyn std::error::Error>> {
        let input = format!(r#"<Input name="customMods" string="{mods}"/>"#);
        let out = sword_attack(&[&input])?;
        Ok((
            out.stat("CritChance"),
            out.stat("MainHand.PhysicalHitAverage"),
        ))
    };
    let conditional =
        "100% increased Physical Damage if you've dealt a Critical Strike in the past 8 seconds";
    let plain = sword_attack(&[])?.stat("MainHand.PhysicalHitAverage");
    let (chance, boosted) = hit(conditional)?;
    assert!(chance > 0.0);
    assert!(boosted > plain * 1.5);
    let (chance, never) = hit(&format!("Never deal Critical Strikes&#10;{conditional}"))?;
    assert_eq!(chance, 0.0);
    assert_eq!(never, plain);
    Ok(())
}

#[test]
fn critical_strikes_without_damage_do_not_freeze() -> TestResult {
    let freezes = |lines: &'static [&'static str]| -> Result<bool, Box<dyn std::error::Error>> {
        let spec = Spec {
            gear: &rusted_sword(),
            skill: true,
            nodes: &[2],
            ..Spec::default()
        };
        let out = run(&spec, &[START_NODE, Node(2, "Lines", "normal", lines)])?;
        Ok(out.stats.contains_key("FreezeDurationMod"))
    };
    assert!(freezes(&["Adds 100 to 100 Cold Damage"])?);
    assert!(!freezes(&[
        "Adds 100 to 100 Cold Damage",
        "Critical Strikes deal no Damage",
    ])?);
    Ok(())
}
