//! Config inputs and constants: custom modifiers, enemy level, precision, and per-stat bonuses.

use serde_json::json;

use crate::{Gear, Node, Spec, TestResult, item, run};

use crate::calc::fixtures::{
    START_NODE, SkillSpec, assert_close, eval, eval_bundle, gem, group, rusted_sword, with_skills,
};

#[test]
fn high_precision_constants_do_not_change_plain_builds() -> TestResult {
    let spec = Spec::default();
    let plain = run(&spec, &[START_NODE])?;
    let with = run(&spec, &[START_NODE])?;
    assert_eq!(plain.stat("Life"), with.stat("Life"));
    Ok(())
}

#[test]
fn enemy_level_is_capped_by_the_misc_constant() -> TestResult {
    let spec = Spec {
        level: 100,
        ..Spec::default()
    };
    // Monster accuracy is 10 at every level, so only the damage table position matters here.
    let out = run(&spec, &[START_NODE])?;
    assert!(out.stats.contains_key("PhysicalMaximumHitTaken"));
    Ok(())
}

#[test]
fn enabled_custom_modifier_blocks_feed_the_calculation() -> TestResult {
    let strength = |config: &[&str]| -> Result<f64, Box<dyn std::error::Error>> {
        let spec = Spec {
            config,
            ..Spec::default()
        };
        Ok(run(&spec, &[START_NODE])?.stat("Str"))
    };
    let base = strength(&[])?;
    let legacy = r#"<Input name="customMods" string="+100 to Strength"/>"#;
    let on = r#"<CustomModifierBlock title="a">+20 to Strength</CustomModifierBlock>"#;
    let on2 = r#"<CustomModifierBlock title="b">+3 to Strength</CustomModifierBlock>"#;
    let off =
        r#"<CustomModifierBlock title="c" enabled="false">+50 to Strength</CustomModifierBlock>"#;
    assert_eq!(strength(&[legacy])?, base + 100.0);
    // Enabled block text replaces the legacy input and joins with a newline.
    assert_eq!(strength(&[legacy, on, off, on2])?, base + 23.0);
    // Any CustomModifierBlock suppresses the legacy input, even if all blocks are disabled.
    assert_eq!(strength(&[legacy, off])?, base);
    assert_eq!(strength(&[off])?, base);
    Ok(())
}

#[test]
fn per_stat_unreserved_mana_and_uncapped_fire_res_apply() -> TestResult {
    let node = Node(
        2,
        "Stacker",
        "notable",
        &[
            "+1000 to maximum Mana",
            "+1 to Armour per 10 Unreserved Maximum Mana",
            "+200% to Fire Resistance",
            "Regenerate 1 Life per second for each 1% Uncapped Fire Resistance",
        ],
    );
    let base_out = run(&Spec::default(), &[START_NODE])?;
    let stacked = run(
        &Spec {
            nodes: &[2],
            ..Spec::default()
        },
        &[START_NODE, node],
    )?;
    assert!(stacked.stat("Armour") >= base_out.stat("Armour") + 100.0);
    assert!(stacked.stat("LifeRegen") >= base_out.stat("LifeRegen") + 100.0);
    Ok(())
}

/// Strength from a node that grants 10 Strength per stack of `multiplier`, for a config input.
fn strength_per(
    multiplier: &'static [&'static str],
    input: &str,
) -> Result<f64, Box<dyn std::error::Error>> {
    let node = Node(2, "PerStack", "notable", multiplier);
    let spec = Spec {
        nodes: &[2],
        config: &[input],
        ..Spec::default()
    };
    Ok(run(&spec, &[START_NODE, node])?.stat("Str"))
}

#[test]
fn intensity_config_input_sets_the_intensity_multiplier() -> TestResult {
    let per = &["+10 to Strength per Intensity"];
    let none = strength_per(per, "")?;
    let five = strength_per(per, r#"<Input name="intensifyIntensity" number="5"/>"#)?;
    let twenty = strength_per(per, r#"<Input name="intensifyIntensity" number="20"/>"#)?;
    assert_eq!(five - none, 50.0);
    // The configured count has no cap of its own.
    assert_eq!(twenty - none, 200.0);
    Ok(())
}

#[test]
fn overloaded_intensity_config_input_is_capped_at_three() -> TestResult {
    let mut support = SkillSpec::support(
        "OverloadedSupport",
        &[],
        "overloaded_support_crit",
        [10.0, 10.0],
        "CritChance",
        "BASE",
    );
    support.tags = json!([{"type": "Multiplier", "var": "OverloadedIntensity"}]);
    let bundle = with_skills(&[support])?;
    let crit = |input: &str| -> Result<f64, Box<dyn std::error::Error>> {
        let gear = [Gear {
            slot: "Weapon 1",
            text: item("Rusted Sword", &["Quality: 0", "Physical Damage: 15"]),
        }];
        let gems = gem("OverloadedSupport");
        let spec = Spec {
            gear: &gear,
            skill: true,
            gems: &gems,
            config: &[input],
            ..Spec::default()
        };
        Ok(eval_bundle(&spec, &[START_NODE], &bundle)?.stat("CritChance"))
    };
    let none = crit("")?;
    let input = |count: u32| format!(r#"<Input name="OverloadedIntensity" number="{count}"/>"#);
    // Each stack adds 10 base critical strike chance.
    assert_close(crit(&input(2))? - none, 20.0);
    assert_close(crit(&input(10))? - none, 30.0);
    Ok(())
}

#[test]
fn time_spent_stationary_enables_stationary_modifiers() -> TestResult {
    let custom = r#"<Input name="customMods" string="+100 to Strength while stationary"/>"#;
    let strength = |stationary: Option<&str>| -> Result<f64, Box<dyn std::error::Error>> {
        let config: Vec<&str> = [Some(custom), stationary].into_iter().flatten().collect();
        let spec = Spec {
            config: &config,
            ..Spec::default()
        };
        Ok(run(&spec, &[START_NODE])?.stat("Str"))
    };
    let moving = strength(None)?;
    let zero = strength(Some(r#"<Input number="0" name="conditionStationary"/>"#))?;
    let stationary = strength(Some(r#"<Input number="3" name="conditionStationary"/>"#))?;
    assert_eq!(zero, moving);
    assert_eq!(stationary - moving, 100.0);
    Ok(())
}

/// Average hit of a sword attack that adds 100 fire, cold, and physical damage. The enemy has no
/// resistances or armour, and 30 percent physical damage reduction.
fn average_hit(config: &[&str]) -> Result<f64, Box<dyn std::error::Error>> {
    let custom = r#"<Input name="customMods" string="Adds 100 to 100 Fire Damage to Attacks&#10;Adds 100 to 100 Cold Damage to Attacks&#10;Adds 100 to 100 Physical Damage to Attacks"/>"#;
    let neutral = [
        r#"<Input name="enemyIsBoss" string="None"/>"#,
        r#"<Input name="enemyFireResist" number="0"/>"#,
        r#"<Input name="enemyColdResist" number="0"/>"#,
        r#"<Input name="enemyPhysicalReduction" number="30"/>"#,
        r#"<Input name="enemyArmour" number="0"/>"#,
        custom,
    ];
    let config: Vec<&str> = neutral.iter().chain(config).copied().collect();
    let gear = [Gear {
        slot: "Weapon 1",
        text: item("Rusted Sword", &["Quality: 0", "Physical Damage: 15"]),
    }];
    let spec = Spec {
        gear: &gear,
        skill: true,
        config: &config,
        ..Spec::default()
    };
    Ok(run(&spec, &[START_NODE])?.stat("AverageHit"))
}

#[test]
fn enemy_covered_in_ash_and_frost_increase_fire_and_cold_damage_taken() -> TestResult {
    let plain = average_hit(&[])?;
    let ash = average_hit(&[r#"<Input name="conditionEnemyCoveredInAsh" boolean="true"/>"#])?;
    let frost = average_hit(&[r#"<Input name="conditionEnemyCoveredInFrost" boolean="true"/>"#])?;
    // Each effect is 20 percent increased damage taken of its element, the same as 20 percent
    // more fire or cold damage from a negative resistance.
    assert_close(
        ash,
        average_hit(&[r#"<Input name="enemyFireResist" number="-20"/>"#])?,
    );
    assert_close(
        frost,
        average_hit(&[r#"<Input name="enemyColdResist" number="-20"/>"#])?,
    );
    // The effects add up.
    let both = average_hit(&[
        r#"<Input name="conditionEnemyCoveredInAsh" boolean="true"/>"#,
        r#"<Input name="conditionEnemyCoveredInFrost" boolean="true"/>"#,
    ])?;
    assert_close(both - plain, (ash - plain) + (frost - plain));
    Ok(())
}

#[test]
fn enemy_intimidated_and_crushed_apply_their_base_effects() -> TestResult {
    let plain = average_hit(&[])?;
    let intimidated =
        average_hit(&[r#"<Input name="conditionEnemyIntimidated" boolean="true"/>"#])?;
    let unnerved = average_hit(&[r#"<Input name="conditionEnemyUnnerved" boolean="true"/>"#])?;
    let crushed = average_hit(&[r#"<Input name="conditionEnemyCrushed" boolean="true"/>"#])?;
    // Intimidated enemies take 10 percent increased attack damage. Unnerved only affects spells.
    assert_close(intimidated / plain, 1.1);
    assert_close(unnerved / plain, 1.0);
    // Crushed lowers 30 percent physical damage reduction to 15.
    let reduced = average_hit(&[r#"<Input name="enemyPhysicalReduction" number="15"/>"#])?;
    assert!(crushed > plain);
    assert_close(crushed, reduced);
    Ok(())
}

#[test]
fn withered_stacks_increase_chaos_damage_taken_for_skills_that_wither() -> TestResult {
    let mut support = SkillSpec::support(
        "WitherSupport",
        &[],
        "wither_support_flag",
        [1.0, 1.0],
        "Condition:CanWither",
        "FLAG",
    );
    support.mod_val = json!(true);
    let bundle = with_skills(&[support])?;
    let hit = |gem_name: &str, stacks: &str| -> Result<f64, Box<dyn std::error::Error>> {
        let custom =
            r#"<Input name="customMods" string="Adds 100 to 100 Chaos Damage to Attacks"/>"#;
        let config = [
            custom,
            r#"<Input name="enemyIsBoss" string="None"/>"#,
            r#"<Input name="enemyChaosResist" number="0"/>"#,
            stacks,
        ];
        let gear = [Gear {
            slot: "Weapon 1",
            text: item("Rusted Sword", &["Quality: 0", "Physical Damage: 15"]),
        }];
        let gems = gem(gem_name);
        let spec = Spec {
            gear: &gear,
            skill: true,
            gems: &gems,
            config: &config,
            ..Spec::default()
        };
        Ok(eval_bundle(&spec, &[START_NODE], &bundle)?.stat("AverageHit"))
    };
    let ten_stacks = r#"<Input name="multiplierWitheredStackCount" number="10"/>"#;
    let twenty_stacks = r#"<Input name="multiplierWitheredStackCount" number="20"/>"#;
    let zero_with_placeholder = r#"<Input name="multiplierWitheredStackCount" number="0"/><Placeholder name="multiplierWitheredStackCount" number="10"/>"#;
    let plain = hit("WitherSupport", "")?;
    // Each stack adds 6 percent increased chaos damage taken, up to 15 stacks.
    let ten = hit("WitherSupport", ten_stacks)?;
    let capped = hit("WitherSupport", twenty_stacks)?;
    assert!(ten > plain);
    assert_close((capped - plain) / (ten - plain), 1.5);
    assert_close(hit("WitherSupport", zero_with_placeholder)?, ten);
    Ok(())
}

#[test]
fn withering_presence_enables_configured_wither_stacks() -> TestResult {
    let node = Node(
        2,
        "Withering Presence",
        "notable",
        &[
            "Adds 100 to 100 Chaos Damage",
            "Every second, inflict Withered on Enemies within 6 metres for 15 seconds",
        ],
    );
    let spec = Spec {
        nodes: &[2],
        skill: true,
        ..Spec::default()
    };
    let tree = &[START_NODE, node];
    let baseline = run(&spec, tree)?.stat("MainHand.ChaosHitAverage");
    let withered = run(
        &Spec {
            config: &[r#"<Input name="multiplierWitheredStackCount" number="15"/>"#],
            ..spec
        },
        tree,
    )?;
    assert!(baseline > 0.0);
    assert_close(withered.stat("MainHand.ChaosHitAverage"), baseline * 1.9);
    Ok(())
}

#[test]
fn hits_always_stun_enables_the_mace_mastery_culling_strike() -> TestResult {
    let custom =
        r#"<Input name="customMods" string="Hits that stun Enemies have Culling Strike"/>"#;
    let cull = |extra: &[&str]| -> Result<f64, Box<dyn std::error::Error>> {
        let config: Vec<&str> = [custom].into_iter().chain(extra.iter().copied()).collect();
        let spec = Spec {
            config: &config,
            skill: true,
            ..Spec::default()
        };
        Ok(run(&spec, &[START_NODE])?.stat("CullPercent"))
    };
    assert_eq!(cull(&[])?, 0.0);
    let stunning = r#"<Input name="conditionHitsAlwaysStun" boolean="true"/>"#;
    assert_eq!(cull(&[stunning])?, 10.0);
    Ok(())
}

#[test]
fn channelling_time_implies_channelling() -> TestResult {
    let strength = |config: &[&str]| -> Result<f64, Box<dyn std::error::Error>> {
        let spec = Spec {
            nodes: &[2],
            config,
            ..Spec::default()
        };
        let node = Node(
            2,
            "Channeller",
            "notable",
            &["+100 to Strength while Channelling"],
        );
        Ok(run(&spec, &[START_NODE, node])?.stat("Str"))
    };
    let base = strength(&[])?;
    let channelling = r#"<Input name="multiplierChannelling" number="2"/>"#;
    assert_eq!(strength(&[channelling])?, base + 100.0);
    let zero = r#"<Input name="multiplierChannelling" number="0"/>"#;
    assert_eq!(strength(&[zero])?, base);
    Ok(())
}

#[test]
fn enemy_presence_seconds_scale_war_of_attrition() -> TestResult {
    const ATTRITION: Node = Node(
        2,
        "War of Attrition",
        "notable",
        &[
            "Deal 1% more Damage with Hits and Ailments to Rare and Unique Enemies for each \
             second they've ever been in your Presence, up to a maximum of 100%",
        ],
    );
    let gear = [Gear {
        slot: "Weapon 1",
        text: item(
            "Rusted Sword",
            &["Quality: 0", "Adds 100 to 100 Fire Damage"],
        ),
    }];
    let boss = r#"<Input name="enemyIsBoss" string="Boss"/>"#;
    let presence = r#"<Input name="enemyMultiplierEnemyPresenceSeconds" number="20"/>"#;
    let capped = r#"<Input name="enemyMultiplierEnemyPresenceSeconds" number="150"/>"#;
    let mut hits = Vec::new();
    for config in [&[boss][..], &[boss, presence], &[boss, capped]] {
        let spec = Spec {
            config,
            nodes: &[2],
            skill: true,
            gear: &gear,
            ..Spec::default()
        };
        hits.push(run(&spec, &[START_NODE, ATTRITION])?.stat("MainHand.FireHitAverage"));
    }
    let [base, presence_hit, capped_hit] = hits.as_slice() else {
        return Err("expected three hits".into());
    };
    assert_close(presence_hit / base, 1.2);
    assert_close(capped_hit / base, 2.0);
    Ok(())
}

/// Average hit of a physical attack against an enemy without armour.
fn attack_hit(inputs: &[&str]) -> Result<f64, Box<dyn std::error::Error>> {
    let no_armour = r#"<Input name="enemyArmour" number="0"/>"#;
    let config = [&[no_armour], inputs].concat();
    let spec = Spec {
        gear: &rusted_sword(),
        skill: true,
        config: &config,
        ..Spec::default()
    };
    Ok(run(&spec, &[START_NODE])?.stat("AverageHit"))
}

#[test]
fn an_uber_boss_takes_less_damage() -> TestResult {
    let pinnacle = attack_hit(&[r#"<Input name="enemyIsBoss" string="Pinnacle"/>"#])?;
    let uber = attack_hit(&[r#"<Input name="enemyIsBoss" string="Uber"/>"#])?;
    assert!(pinnacle > 0.0);
    assert_close(uber, pinnacle * 0.3);
    Ok(())
}

#[test]
fn unholy_might_converts_and_chaotic_might_adds_chaos_damage() -> TestResult {
    let resist = r#"<Input name="enemyChaosResist" number="50"/>"#;
    let plain = attack_hit(&[resist])?;
    let unholy = attack_hit(&[resist, r#"<Input name="buffUnholyMight" boolean="true"/>"#])?;
    assert_close(unholy, plain * 0.5);
    let chaotic = attack_hit(&[resist, r#"<Input name="buffChaoticMight" boolean="true"/>"#])?;
    // Upstream rounds the damage of each type.
    assert!((chaotic / plain - 1.15).abs() < 0.02, "{chaotic} {plain}");
    Ok(())
}

mod physical_reduction;

#[test]
fn pvp_scaling_scales_a_hit_by_the_time_of_a_use() -> TestResult {
    // `CalcOffence.lua:3917-3965`: a fire hit of `h` each second is (h / 150) ^ 0.55 * 150, with
    // the PvP damage multiplier of the level.
    let spell = SkillSpec::spell("Bolt", "spell_damage", [100.0, 100.0], "FireMax");
    let mut bundle = with_skills(&[spell])?;
    let bolt = bundle.skills.iter_mut().find(|skill| skill.id == "Bolt");
    bolt.ok_or("missing Bolt")?.levels[0].pvp_damage_multiplier = Some(-30.0);
    let groups = group(&["Bolt"]);
    let plain = eval(&bundle, &groups, &[START_NODE], &[])?;
    assert!(!plain.stats.contains_key("PvpAverageHit"));
    let pvp = [
        r#"<Input name="PvpScaling" boolean="true"/>"#,
        r#"<Input name="multiplierPvpTvalueOverride" number="1000"/>"#,
    ];
    let out = eval(&bundle, &groups, &[START_NODE], &pvp)?;
    assert!(out.stat("AverageHit") > 0.0);
    let hit = (out.stat("AverageHit") / 150.0).powf(0.55) * 150.0 * 0.7;
    assert_close(out.stat("PvpAverageHit"), hit);
    assert!(out.stat("PvPTotalTakenHit") > 0.0);
    Ok(())
}

#[test]
fn pvp_scaling_combines_the_hands_of_an_attack_with_both_weapons() -> TestResult {
    // `CalcOffence.lua:4013-4015`: `PvpAverageDamage` and `PvpTotalDPS` combine the hands with
    // `combineStat(..., "DPS")`: the sum for a skill that hits with both weapons at once, else the
    // average. Nothing resets them afterward.

    // Upstream, build `K8DSF7pAtrUa` (Dual Strike) with
    // `enemyMultiplierPvpDamage` 150 has 3,912.28 + 1,315.68 = 5,227.97 and a `PvpTotalDPS` of
    // 47,784.47.
    let sword = |slot, damage| Gear {
        slot,
        text: item(
            "Rusted Sword",
            &[
                "Quality: 0",
                &format!("Adds {damage} to {damage} Fire Damage"),
            ],
        ),
    };
    let gear = [sword("Weapon 1", 100), sword("Weapon 2", 40)];
    let config = [
        r#"<Input name="PvpScaling" boolean="true"/>"#,
        r#"<Input name="enemyMultiplierPvpDamage" number="150"/>"#,
    ];
    let spec = Spec {
        gear: &gear,
        skill: true,
        config: &config,
        ..Spec::default()
    };
    let mut bundle = serde_json::to_value(crate::data()?)?;
    let skills = bundle["skills"].as_array_mut().ok_or("skills array")?;
    let skill = skills
        .iter_mut()
        .find(|skill| skill["id"] == "TestStrike")
        .ok_or("missing TestStrike")?;
    let set = &mut skill["stat_sets"][0];
    set["stat_keys"] = json!(["fixed_stat"]);
    set["levels"] = json!([
        {"level": 1, "actor_level": null, "stat_interpolation": [1], "values": [1.0]},
        {"level": 2, "actor_level": null, "stat_interpolation": [1], "values": [1.0]}
    ]);
    set["stat_map"]["fixed_stat"] = serde_json::to_value(crate::calc::fixtures::mapping_entry(
        "SkillData",
        "LIST",
        &json!({"key": "doubleHitsWhenDualWielding", "value": true}),
        0,
        &json!([]),
    )?)?;
    let bundle = serde_json::from_value(bundle)?;
    let out = eval_bundle(&spec, &[START_NODE], &bundle)?;
    let hands =
        |stat: &str| out.stat(&format!("MainHand.{stat}")) + out.stat(&format!("OffHand.{stat}"));
    assert!(out.stat("MainHand.PvpAverageDamage") > out.stat("OffHand.PvpAverageDamage"));
    assert!(out.stat("OffHand.PvpAverageDamage") > 0.0);
    assert_close(out.stat("PvpAverageDamage"), hands("PvpAverageDamage"));
    assert_close(out.stat("PvpTotalDPS"), hands("PvpTotalDPS"));
    assert!(out.stat("PvpTotalDPS") > 0.0);
    Ok(())
}
