//! Mirage Archer: the mirage copy of the main skill and its share of combined and full DPS.

use pob_data_gen::game_data::{GameDataBundle, SkillLevelDef};
use serde_json::{Value, json};

use crate::calc::fixtures::{
    START_NODE, SkillSpec, add_skill, assert_close, eval_bundle, gem, run_with_mods,
    set_skill_data, spell_group, ticks,
};
use crate::{Gear, Node, Spec, TestResult, data, item};

const GROUP: &str = "<Skill enabled=\"true\" includeInFullDPS=\"true\" mainActiveSkill=\"1\" \
     slot=\"Weapon 1\"><Gem nameSpec=\"TestStrike\" level=\"1\" quality=\"0\" enabled=\"true\" \
     count=\"1\"/></Skill>";

/// Calculates `TestStrike` with a 100 damage sword and the given player modifiers.
fn strike(
    mirage: bool,
    mods: &[(&str, &str, Value)],
) -> Result<pob_poe1::calc::Poe1CalcOutput, Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    if mirage {
        set_skill_data(
            &mut bundle,
            "TestStrike",
            "triggeredByMirageArcher",
            &json!(true),
        )?;
    }
    let gear = [Gear {
        slot: "Weapon 1",
        text: item("Rusted Sword", &["Quality: 0", "Physical Damage: 100"]),
    }];
    let spec = Spec {
        gear: &gear,
        groups: GROUP,
        ..Spec::default()
    };
    run_with_mods(bundle, mods, &spec, &[START_NODE])
}

fn mirage_mods(count: f64) -> [(&'static str, &'static str, Value); 3] {
    [
        ("MirageArcherLessDamage", "BASE", json!(-50.0)),
        ("MirageArcherLessAttackSpeed", "BASE", json!(-50.0)),
        ("MirageArcherMaxCount", "BASE", json!(count)),
    ]
}

#[test]
fn mirage_archers_add_less_damage_and_speed_copies_to_combined_and_full_dps() -> TestResult {
    let plain = strike(false, &mirage_mods(2.0))?;
    let out = strike(true, &mirage_mods(2.0))?;
    let total = out.stat("TotalDPS");
    assert!(total > 0.0);
    assert_close(total, plain.stat("TotalDPS"));
    // Each mirage deals 50% less damage at 50% less attack speed: 2 * 0.5 * 0.5 = 0.5.
    assert_close(out.stat("MirageDPS"), total * 0.5);
    assert_close(out.stat("CombinedDPS"), total * 1.5);
    assert_close(out.stat("FullDPS"), total * 1.5);
    assert!(!plain.stats.contains_key("MirageDPS"));
    assert_close(plain.stat("FullDPS"), total);
    // The sidebar shows `MirageDPS` with this flag (`CalcMirages.lua:101`), and the message.
    assert!(out.skill.has_flag("mirageArcher"));
    assert_eq!(
        out.skill.info_message.as_deref(),
        Some("2 Mirage Archers using TestStrike")
    );
    assert!(!plain.skill.has_flag("mirageArcher"));
    Ok(())
}

#[test]
fn mirage_archer_without_a_mirage_count_adds_no_dps() -> TestResult {
    let out = strike(true, &mirage_mods(0.0))?;
    assert_close(out.stat("MirageDPS"), 0.0);
    assert_close(out.stat("CombinedDPS"), out.stat("TotalDPS"));
    Ok(())
}

#[test]
fn mirage_archers_add_single_stack_poison_dps() -> TestResult {
    let mut mods = mirage_mods(2.0).to_vec();
    mods.push(("PoisonChance", "BASE", json!(100.0)));
    let plain = strike(false, &mods)?;
    let out = strike(true, &mods)?;
    let poison = out.stat("PoisonDPS");
    assert!(poison > 0.0);
    assert!(out.stat("PoisonStacks") > 1.0);
    // Each mirage poison deals 50% less damage; upstream adds one stack per mirage.
    let mirage_poison = poison * 0.5 * 2.0;
    assert_close(
        out.stat("MirageDPS"),
        out.stat("TotalDPS") * 0.5 + mirage_poison,
    );
    assert_close(
        out.stat("CombinedDPS") - plain.stat("CombinedDPS"),
        out.stat("TotalDPS") * 0.5 + mirage_poison,
    );
    assert!(!out.stats.contains_key("MirageBurningGroundDPS"));
    Ok(())
}

fn mirage_gem_bonus_bundle() -> Result<GameDataBundle, Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    set_skill_data(
        &mut bundle,
        "TestStrike",
        "triggeredByMirageArcher",
        &json!(true),
    )?;
    let strike = bundle
        .skills
        .iter_mut()
        .find(|s| s.id == "TestStrike")
        .ok_or("missing TestStrike")?;
    strike.levels = (1..=3)
        .map(|level| SkillLevelDef {
            level,
            level_requirement: level,
            base_multiplier: Some(f64::from(level)),
            ..SkillLevelDef::default()
        })
        .collect();
    strike.quality_stats = serde_json::from_value(json!([
        {"stat_set_indexes": [], "stat": "mirage_test_qual_dmg", "per_quality": 1.0}
    ]))?;
    strike.stat_sets[0].stat_map.insert(
        "mirage_test_qual_dmg".to_owned(),
        serde_json::from_value(json!({
            "mods": [{"name": "Damage", "mod_type": "INC", "value": null,
                      "flags": 0, "keyword_flags": 0, "tags": []}],
            "groups": [], "div": null, "mult": null, "value": null, "base": null, "skill_flag": null
        }))?,
    );
    add_skill(
        &mut bundle,
        &SkillSpec {
            mod_val: json!({"key": "level", "keyword": "grants_active_skill", "value": 1.0}),
            ..SkillSpec::support(
                "SupportMirageGemBonus",
                &["Attack"],
                "sup_lvl",
                [1.0, 1.0],
                "SupportedGemProperty",
                "LIST",
            )
        },
    )?;
    let sup = bundle
        .skills
        .iter_mut()
        .find(|s| s.id == "SupportMirageGemBonus")
        .ok_or("missing support")?;
    sup.base_mods.push(serde_json::from_value(json!({
        "name": "SupportedGemProperty", "mod_type": "LIST", "flags": 0, "keyword_flags": 0,
        "tags": [], "value": {"key": "quality", "keyword": "grants_active_skill", "value": 10.0}
    }))?);
    Ok(bundle)
}

#[test]
fn mirage_copy_drops_item_gem_bonuses_and_keeps_support_gem_bonuses() -> TestResult {
    let bundle = mirage_gem_bonus_bundle()?;
    let gear = [Gear {
        slot: "Weapon 1",
        text: item(
            "Rusted Sword",
            &[
                "Quality: 0",
                "Adds 90 to 80 Physical Damage",
                "+1 to Level of Socketed Gems",
                "+10% to Quality of Socketed Gems",
            ],
        ),
    }];
    let group = "<Skill enabled=\"true\" includeInFullDPS=\"true\" mainActiveSkill=\"1\" \
         slot=\"Weapon 1\"><Gem nameSpec=\"TestStrike\" level=\"1\" quality=\"0\" \
         enabled=\"true\" count=\"1\"/><Gem nameSpec=\"SupportMirageGemBonus\" \
         skillId=\"SupportMirageGemBonus\" level=\"1\" quality=\"0\" enabled=\"true\" \
         count=\"1\"/></Skill>";
    let nodes = [
        START_NODE,
        Node(
            2,
            "RT",
            "keystone",
            &["Hits can't be Evaded", "Never deal Critical Strikes"],
        ),
    ];
    let mods = [
        ("MirageArcherLessDamage", "BASE", json!(0.0)),
        ("MirageArcherLessAttackSpeed", "BASE", json!(0.0)),
        ("MirageArcherMaxCount", "BASE", json!(1.0)),
    ];
    let out = run_with_mods(
        bundle,
        &mods,
        &Spec {
            gear: &gear,
            nodes: &[2],
            groups: group,
            config: &[r#"<Input name="enemyArmour" number="0"/>"#],
            ..Spec::default()
        },
        &nodes,
    )?;
    // Main skill gets level 3 (1 + 1 item + 1 support) and quality 20 (10 item + 10 support).
    assert_eq!(out.stat("GemLevel"), 3.0);
    assert_eq!(out.stat("GemQuality"), 20.0);
    // Mirage copy drops item bonuses -> level 2 (2.0 mult) and quality 10 (+10% inc).
    // Marauder base Str 32 adds +6% melee phys inc -> main: 3.0 * 1.26, mirage: 2.0 * 1.16.
    let expected_ratio = (2.0 * 1.16) / (3.0 * 1.26);
    assert_close(out.stat("MirageDPS") / out.stat("TotalDPS"), expected_ratio);
    Ok(())
}

fn eval_with_swords(
    slots: &[&'static str],
    groups: &str,
    bundle: &GameDataBundle,
) -> Result<pob_poe1::calc::Poe1CalcOutput, Box<dyn std::error::Error>> {
    let gear: Vec<Gear> = slots
        .iter()
        .map(|slot| Gear {
            slot,
            text: item("Rusted Sword", &["Quality: 0", "Physical Damage: 100"]),
        })
        .collect();
    let spec = Spec {
        gear: &gear,
        groups,
        ..Spec::default()
    };
    eval_bundle(&spec, &[START_NODE], bundle)
}

#[test]
fn the_mirage_warriors_of_the_savior_use_the_best_sword_attack() -> TestResult {
    let strike = strike(false, &[])?;
    let mut bundle = data()?;
    let spec = SkillSpec::spell("TestReflection", "unused_stat", [0.0, 0.0], "Unused");
    add_skill(&mut bundle, &spec)?;
    let reflection = bundle
        .skills
        .iter_mut()
        .find(|skill| skill.id == "TestReflection")
        .ok_or("missing skill")?;
    "Reflection".clone_into(&mut reflection.name);
    for (name, value) in [
        ("SaviourMirageWarriorMaxCount", 2.0),
        ("SaviourMirageWarriorLessDamage", -25.0),
    ] {
        reflection.base_mods.push(serde_json::from_value(json!({
            "name": name, "mod_type": "BASE", "value": value, "flags": 0,
            "keyword_flags": 0, "tags": [],
        }))?);
    }
    let reflection = spell_group("TestReflection", 1).replace("quality=\"0\"", "quality=\"5\"");
    let groups = format!("{reflection}{GROUP}");
    let out = eval_with_swords(&["Weapon 1"], &groups, &bundle)?;
    assert_eq!(
        out.skill.info_message.as_deref(),
        Some("2 Mirage Warriors using TestStrike")
    );
    assert_close(out.stat("QuantityMultiplier"), 2.0);
    assert_close(out.stat("TotalDPS"), strike.stat("TotalDPS") * 0.75 * 2.0);
    // The gem is that of the main skill, not of the attack that the mirages use
    // (`CalcPerform.lua:4050`).
    assert_close(out.stat("GemQuality"), 5.0);

    // Without a sword attack, upstream disables Reflection (`CalcMirages.lua:160`).
    let alone = eval_with_swords(&["Weapon 1"], &reflection, &bundle)?;
    assert_eq!(
        alone.skill.disable_reason.as_deref(),
        Some("No Saviour active skill found")
    );
    assert_eq!(
        alone.skill.info_message.as_deref(),
        Some("Triggered by a Crit from The Saviour")
    );
    Ok(())
}

#[test]
fn generals_cry_attacks_once_for_each_cooldown_with_all_mirages() -> TestResult {
    let mut bundle = data()?;
    let cry = SkillSpec {
        types: &["Warcry"],
        ..SkillSpec::spell("TestCry", "unused_stat", [0.0, 0.0], "Unused")
    };
    add_skill(&mut bundle, &cry)?;
    let support = SkillSpec::support(
        "GeneralsCrySupport",
        &["Attack"],
        "unused_stat",
        [0.0, 0.0],
        "Unused",
        "BASE",
    );
    add_skill(&mut bundle, &support)?;
    let cry = bundle
        .skills
        .iter_mut()
        .find(|skill| skill.id == "TestCry")
        .ok_or("missing skill")?;
    "General's Cry".clone_into(&mut cry.name);
    for level in &mut cry.levels {
        level.cooldown = Some(3.0);
    }
    cry.base_mods.push(serde_json::from_value(json!({
        "name": "GeneralsCryDoubleMaxCount", "mod_type": "BASE", "value": 4.0, "flags": 0,
        "keyword_flags": 0, "tags": [],
    }))?);
    let gems = ["TestStrike", "GeneralsCrySupport", "TestCry"]
        .map(gem)
        .concat();
    let groups = format!(r#"<Skill enabled="true" mainActiveSkill="1" slot="">{gems}</Skill>"#);
    // A "more" modifier rounds to whole percent.
    let uses = (100.0 / ticks(3.0)).round() / 100.0;
    for slots in [&["Weapon 1"][..], &["Weapon 1", "Weapon 2"]] {
        let out = eval_with_swords(slots, &groups, &bundle)?;
        assert_close(out.stat("HitSpeed"), 1.0);
        assert_close(out.stat("TotalDPS"), out.stat("AverageDamage") * 4.0 * uses);
        assert_eq!(
            out.skill.info_message.as_deref(),
            Some("4 GC Mirages using TestStrike")
        );
        // 0.3 seconds for the first mirage and 0.2 seconds for each other one.
        assert_eq!(
            out.skill.info_message2.as_deref(),
            Some("1.1s for 4 Mirages to finish Attacking")
        );
    }
    Ok(())
}
