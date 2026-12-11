//! Curses applied to the enemy: effect, same-curse slotting, and the curse limit. Also the
//! Consecrated Ground effects and the life thresholds.

use pob_poe1::calc::Poe1CalcOutput;
use serde_json::json;

use crate::{Gear, Node, Spec, TestResult, item, run};

use crate::calc::fixtures::{
    START_NODE, SkillSpec, add_skill, assert_close, eval_bundle, eval_groups,
};

const SPELL: &str = r#"<Skill enabled="true" mainActiveSkill="1" slot="">
    <Gem nameSpec="PlainSpell" skillId="PlainSpell" level="1" quality="0" enabled="true" count="1"/>
</Skill>"#;

#[test]
fn main_hex_reports_its_curse_effect_modifier() -> TestResult {
    let bundle = bundle_with_hexes(&[("TestHex", 10.0)])?;
    let group = hex_group("TestHex", "");
    let node = Node(
        2,
        "Curse Effect",
        "notable",
        &["25% increased Effect of your Curses"],
    );
    let spec = Spec {
        groups: &group,
        nodes: &[2],
        ..Spec::default()
    };
    let out = eval_bundle(&spec, &[START_NODE, node], &bundle)?;
    assert_close(out.stat("CurseEffectMod"), 1.25);
    Ok(())
}

fn hex_group(id: &str, slot: &str) -> String {
    format!(
        r#"<Skill enabled="true" slot="{slot}"><Gem nameSpec="{id}" skillId="{id}" level="1" quality="0" enabled="true" count="1"/></Skill>"#
    )
}

fn bundle_with_hexes(
    ids: &[(&str, f64)],
) -> Result<pob_data_gen::game_data::GameDataBundle, Box<dyn std::error::Error>> {
    let stats: Vec<_> = ids
        .iter()
        .map(|(id, value)| (*id, "FireDamageTaken", *value))
        .collect();
    bundle_with_hex_stats(&stats)
}

/// Builds a bundle whose hexes each grant the enemy one `INC` or `BASE` modifier by name.
fn bundle_with_hex_stats(
    hexes: &[(&str, &str, f64)],
) -> Result<pob_data_gen::game_data::GameDataBundle, Box<dyn std::error::Error>> {
    let mut bundle = crate::data()?;
    add_skill(
        &mut bundle,
        &SkillSpec::spell(
            "PlainSpell",
            "spell_minimum_base_fire_damage",
            [100.0, 100.0],
            "FireMin",
        ),
    )?;
    for (id, mod_name, value) in hexes {
        add_skill(
            &mut bundle,
            &SkillSpec {
                id,
                is_support: false,
                types: &["Hex", "AppliesCurse"],
                req: &[],
                add: &[],
                excl: &[],
                stat_key: "hex_damage_taken",
                vals: [*value, *value],
                mod_name,
                mod_type: if *mod_name == "FireDamageTaken" {
                    "INC"
                } else {
                    "BASE"
                },
                mod_val: serde_json::Value::Null,
                kw_flags: 0,
                tags: json!([{"type": "GlobalEffect", "effectType": "Curse"}]),
            },
        )?;
    }
    Ok(bundle)
}

#[test]
fn curse_raises_damage_taken_by_the_enemy() -> TestResult {
    let bundle = bundle_with_hexes(&[("HexA", 25.0)])?;
    let dps = |groups: &str| -> Result<f64, Box<dyn std::error::Error>> {
        Ok(eval_groups(&format!("{SPELL}{groups}"), &bundle)?.stat("TotalDPS"))
    };
    let ratio = dps(&hex_group("HexA", ""))? / dps("")?;
    assert!((ratio - 1.25).abs() < 1e-6, "ratio {ratio}");
    Ok(())
}

#[test]
fn a_curse_for_balance_of_terror_does_not_apply_to_the_enemy() -> TestResult {
    let bundle = bundle_with_hexes(&[("Hex A", 25.0), ("HexB", 25.0)])?;
    let dps = |hex: &str| -> Result<f64, Box<dyn std::error::Error>> {
        let groups = format!("{SPELL}{}", hex_group(hex, ""));
        let spec = Spec {
            groups: &groups,
            config: &[r#"<Input name="balanceOfTerrorSelfCastHexA" boolean="true"/>"#],
            ..Spec::default()
        };
        Ok(eval_bundle(&spec, &[START_NODE], &bundle)?.stat("TotalDPS"))
    };
    let ratio = dps("HexB")? / dps("Hex A")?;
    assert!((ratio - 1.25).abs() < 1e-6, "ratio {ratio}");
    Ok(())
}

#[test]
fn snipers_mark_increases_projectile_hit_damage() -> TestResult {
    let mut bundle = bundle_with_hexes(&[])?;
    let mut mark = SkillSpec::spell(
        "SnipersMark",
        "projectile_damage_taken_+%",
        [29.0, 29.0],
        "ProjectileDamageTaken",
    );
    mark.types = &["Mark", "AppliesCurse", "Spell"];
    mark.mod_type = "INC";
    mark.tags = json!([{"type": "GlobalEffect", "effectType": "Curse"}]);
    add_skill(&mut bundle, &mark)?;
    let marked = format!("{SPELL}{}", hex_group("SnipersMark", "Gloves"));
    for (projectile, ratio) in [(false, 1.0), (true, 1.29)] {
        if projectile {
            let spell = bundle
                .skills
                .iter_mut()
                .find(|s| s.id == "PlainSpell")
                .ok_or("missing spell")?;
            crate::calc::skill_fixtures::add_skill_types(spell, &["Projectile"]);
        }
        let plain = eval_groups(SPELL, &bundle)?;
        let with_mark = eval_groups(&marked, &bundle)?;
        assert_close(
            with_mark.stat("AverageHit") / plain.stat("AverageHit"),
            ratio,
        );
    }
    Ok(())
}

#[test]
fn curses_add_the_enemy_self_ailment_chances_to_ailment_chances() -> TestResult {
    let hexes = [
        ("HexIgnite", "SelfIgniteChance", 25.0),
        ("HexPoison", "SelfPoisonChance", 30.0),
    ];
    let bundle = bundle_with_hex_stats(&hexes)?;
    // The default curse limit is one, so each hex runs alone.
    let eval = |id: &str| eval_groups(&format!("{SPELL}{}", hex_group(id, "")), &bundle);
    let ignite = eval("HexIgnite")?;
    assert_eq!(ignite.stat("IgniteChanceOnHit"), 25.0);
    let poison = eval("HexPoison")?;
    assert_eq!(poison.stat("PoisonChanceOnHit"), 30.0);
    assert_eq!(poison.stat("PoisonChanceOnCrit"), 30.0);
    Ok(())
}

#[test]
fn the_same_curse_from_two_groups_applies_once() -> TestResult {
    let bundle = bundle_with_hexes(&[("HexA", 25.0)])?;
    let groups = format!(
        "{SPELL}{}{}",
        hex_group("HexA", ""),
        hex_group("HexA", "Helmet")
    );
    let twice = eval_groups(&groups, &bundle)?.stat("TotalDPS");
    let once = eval_groups(&format!("{SPELL}{}", hex_group("HexA", "")), &bundle)?.stat("TotalDPS");
    assert!((twice - once).abs() < 1e-9);
    Ok(())
}

#[test]
fn only_the_curse_limit_of_different_curses_apply() -> TestResult {
    let bundle = bundle_with_hexes(&[("HexA", 25.0), ("HexB", 25.0)])?;
    let base = eval_groups(SPELL, &bundle)?.stat("TotalDPS");
    let both = format!("{SPELL}{}{}", hex_group("HexA", ""), hex_group("HexB", ""));
    let out = eval_groups(&both, &bundle)?;
    // One curse by default: the second hex does not stack.
    assert!((out.stat("TotalDPS") / base - 1.25).abs() < 1e-6);
    assert_eq!(out.stat("EnemyCurseLimit"), 1.0);
    Ok(())
}

#[test]
fn a_higher_priority_curse_replaces_a_lower_one_beyond_the_limit() -> TestResult {
    let bundle = bundle_with_hexes(&[("Temporal Chains", 10.0), ("Despair", 25.0)])?;
    let base = eval_groups(SPELL, &bundle)?.stat("TotalDPS");
    for order in [
        ["Temporal Chains", "Despair"],
        ["Despair", "Temporal Chains"],
    ] {
        let groups = format!(
            "{SPELL}{}{}",
            hex_group(order[0], ""),
            hex_group(order[1], "")
        );
        let dps = eval_groups(&groups, &bundle)?.stat("TotalDPS");
        assert!((dps / base - 1.25).abs() < 1e-6, "{order:?}");
    }
    Ok(())
}

fn gem(id: &str, enabled: bool) -> String {
    format!(
        r#"<Gem nameSpec="{id}" skillId="{id}" level="1" quality="0" enabled="{enabled}" count="1"/>"#
    )
}

/// Ratio of the damage of the build with the groups to the damage without curses.
fn hex_ratio(groups: &str, bundle: &pob_data_gen::game_data::GameDataBundle) -> f64 {
    let dps = |text: &str| {
        eval_groups(&format!("{SPELL}{text}"), bundle).map_or_default(|out| out.stat("TotalDPS"))
    };
    dps(groups) / dps("")
}

#[test]
fn a_higher_slot_replaces_a_lower_slot_beyond_the_limit() -> TestResult {
    let bundle = bundle_with_hexes(&[("HexA", 25.0), ("HexB", 10.0)])?;
    for (first, second) in [("Weapon 1", "Helmet"), ("Helmet", "Weapon 1")] {
        let groups = format!("{}{}", hex_group("HexA", first), hex_group("HexB", second));
        let ratio = hex_ratio(&groups, &bundle);
        // The helmet has the higher priority, whatever the order of the groups.
        let expected = if first == "Helmet" { 1.25 } else { 1.10 };
        assert!((ratio - expected).abs() < 1e-6, "{first} {ratio}");
    }
    Ok(())
}

#[test]
fn the_first_curse_stays_when_the_priority_is_equal() -> TestResult {
    let bundle = bundle_with_hexes(&[("HexA", 25.0), ("HexB", 10.0)])?;
    // Both gems are in the first socket of their group.
    let groups = format!("{}{}", hex_group("HexA", ""), hex_group("HexB", ""));
    assert!((hex_ratio(&groups, &bundle) - 1.25).abs() < 1e-6);
    Ok(())
}

#[test]
fn a_later_socket_has_the_higher_priority() -> TestResult {
    let bundle = bundle_with_hexes(&[("HexA", 25.0), ("HexB", 10.0)])?;
    // The socket of the gem with the name of the curse counts, also behind a disabled gem.
    let group = |gems: String| format!(r#"<Skill enabled="true" slot="">{gems}</Skill>"#);
    let late = group(format!("{}{}", gem("HexB", true), gem("HexA", true)));
    assert!((hex_ratio(&late, &bundle) - 1.25).abs() < 1e-6);
    let behind_disabled = group(format!("{}{}", gem("HexA", false), gem("HexB", true)));
    assert!((hex_ratio(&behind_disabled, &bundle) - 1.10).abs() < 1e-6);
    Ok(())
}

const GROUND: &str = r#"<Input name="conditionOnConsecratedGround" boolean="true"/>"#;

fn eval(
    lines: &'static [&'static str],
    config: &[&str],
) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    let node = Node(2, "Test", "notable", lines);
    let gear = [Gear {
        slot: "Weapon 1",
        text: item("Rusted Sword", &["Quality: 0", "Physical Damage: 15"]),
    }];
    run(
        &Spec {
            gear: &gear,
            nodes: &[node.0],
            config,
            skill: true,
            ..Spec::default()
        },
        &[START_NODE, node],
    )
}

#[test]
fn consecrated_ground_gives_regeneration_accuracy_and_curse_protection() -> TestResult {
    let lines = &[
        "50% increased effect of Consecrated Ground you create",
        "Consecrated Ground you create grants 20% increased Accuracy Rating to you and allies",
    ];
    let off = eval(lines, &[])?;
    let on = eval(lines, &[GROUND])?;
    // 5 * 1.5 = 7.5% of 66 life per second, shown rounded to 5.
    assert_eq!(on.stat("Life"), 66.0);
    assert_eq!(on.stat("LifeRegen"), 5.0);
    assert_eq!(off.stat("LifeRegen"), 0.0);
    // floor(20 * 1.5) = 30% increased accuracy: floor(28 * 1.3).
    assert_eq!(off.stat("MainHand.Accuracy"), 28.0);
    assert_eq!(on.stat("MainHand.Accuracy"), 36.0);
    // -50 * 1.5 = -75% effect of curses on the player.
    assert_eq!(on.stat("CurseEffectOnSelf"), 25.0);
    assert_eq!(off.stat("CurseEffectOnSelf"), 100.0);
    Ok(())
}

#[test]
fn life_thresholds_follow_the_resource_lines() -> TestResult {
    let default = eval(&[], &[])?;
    // The test constants have no `LowPoolThreshold`, so the fallback is half of the life.
    assert_eq!(default.stat("LowLifePercentage"), 50.0);
    assert_eq!(default.stat("FullLifePercentage"), 100.0);
    let out = eval(
        &[
            "You count as on Low Life while at 35% of maximum Life or below",
            "You count as on Full Life while at 90% of maximum Life or above",
        ],
        &[],
    )?;
    assert_eq!(out.stat("LowLifePercentage"), 35.0);
    assert_eq!(out.stat("FullLifePercentage"), 90.0);
    Ok(())
}

#[test]
fn force_enable_curse_application_keeps_item_curse_enabled_under_disabled_spells() -> TestResult {
    let mut bundle = bundle_with_hex_stats(&[("TestCurse", "FireResist", -25.0)])?;
    let curse = bundle
        .skills
        .iter_mut()
        .find(|s| s.id == "TestCurse")
        .ok_or("missing TestCurse")?;
    curse.skill_types.push("Spell".to_owned());
    let disable_spells = Node(
        2,
        "Gruthkul",
        "notable",
        &[
            "Your Spells are disabled",
            "Hits can't be Evaded",
            "Never deal Critical Strikes",
        ],
    );
    let nodes = [START_NODE, disable_spells];
    let sword = |line: &str| {
        [Gear {
            slot: "Weapon 1",
            text: item("Rusted Sword", &["Quality: 0", line]),
        }]
    };
    let socketed = hex_group("TestCurse", "");
    let config = [
        r#"<Input name="enemyIsBoss" string="None"/>"#,
        r#"<Input name="enemyFireResist" number="50"/>"#,
    ];
    let run_curse = |groups: &str, line: &str| {
        eval_bundle(
            &Spec {
                gear: &sword(line),
                skill: true,
                gems: r#"<Gem nameSpec="Added Fire" level="1" quality="0" enabled="true" count="1"/>"#,
                nodes: &[2],
                groups,
                config: &config,
                ..Spec::default()
            },
            &nodes,
            &bundle,
        )
    };
    // Added Fire grants 10-20 (15 avg) fire hit damage.
    // Socketed curse spell is disabled by Gruthkul's Pelt -> enemy 50% res -> 7.5 fire hit.
    assert_close(
        run_curse(&socketed, "")?.stat("MainHand.FireHitAverage"),
        7.5,
    );
    // Item-granted curse stays enabled under `ForceEnableCurseApplication` -> 25% res -> 11.25.
    assert_close(
        run_curse("", "Curse Enemies with TestCurse on Hit")?.stat("MainHand.FireHitAverage"),
        11.25,
    );
    Ok(())
}

#[test]
fn disabled_herald_clears_affected_by_herald_and_herald_multiplier() -> TestResult {
    let mut bundle = crate::data()?;
    add_skill(
        &mut bundle,
        &SkillSpec {
            types: &["Spell", "Herald", "Buff"],
            ..SkillSpec::spell("TestHerald", "herald_stat", [1.0, 1.0], "Armour")
        },
    )?;
    let herald = hex_group("TestHerald", "");
    let check_node = Node(
        2,
        "HeraldCheck",
        "notable",
        &[
            "+100 to Armour while affected by a Herald",
            "+50 to Armour for each Herald affecting you",
        ],
    );
    let disable_node = Node(3, "NoSpells", "notable", &["Your Spells are disabled"]);
    let nodes = [START_NODE, check_node, disable_node];
    let active = eval_bundle(
        &Spec {
            nodes: &[2],
            groups: &herald,
            ..Spec::default()
        },
        &nodes,
        &bundle,
    )?;
    assert_eq!(active.stat("Armour"), 150.0);

    let disabled = eval_bundle(
        &Spec {
            nodes: &[2, 3],
            groups: &herald,
            ..Spec::default()
        },
        &nodes,
        &bundle,
    )?;
    assert_eq!(disabled.stat("Armour"), 0.0);
    Ok(())
}

#[test]
fn a_curse_that_the_player_casts_counts_as_cast_in_the_past() -> TestResult {
    let bundle = bundle_with_hexes(&[("Vulnerability", 25.0)])?;
    let chance = |groups: &str| -> Result<f64, Box<dyn std::error::Error>> {
        let groups = format!("{SPELL}{groups}");
        let spec = Spec {
            groups: &groups,
            nodes: &[2],
            ..Spec::default()
        };
        let lines = &[
            "20% chance to deal Double Damage if you've cast Vulnerability in the past 10 seconds",
        ];
        let nodes = [START_NODE, Node(2, "Lines", "normal", lines)];
        Ok(eval_bundle(&spec, &nodes, &bundle)?.stat("DoubleDamageChance"))
    };
    assert_close(chance("")?, 0.0);
    assert_close(chance(&hex_group("Vulnerability", ""))?, 20.0);
    Ok(())
}

#[test]
fn a_line_about_cursed_enemies_needs_a_curse() -> TestResult {
    let bundle = bundle_with_hexes(&[("TestHex", 10.0)])?;
    let block = |groups: &str| -> Result<f64, Box<dyn std::error::Error>> {
        let lines: &[&str] = &["+20% Chance to Block Attack Damage from Cursed Enemies"];
        let spec = Spec {
            groups,
            nodes: &[2],
            ..Spec::default()
        };
        let nodes = [START_NODE, Node(2, "Guard", "notable", lines)];
        Ok(eval_bundle(&spec, &nodes, &bundle)?.stat("BlockChance"))
    };
    assert_eq!(block("")?, 0.0);
    assert_eq!(block(&hex_group("TestHex", ""))?, 20.0);
    Ok(())
}
