//! Minion Full DPS: weapon damage, parent inheritance, charges, Onslaught, buffs/auras,
//! `Global` extra skill mods, accuracy scaling, `StrengthAddedToMinions`, and Grand Spectrum.

use pob_data_gen::constants::{MonsterTable, Poe1Constants, Poe1MonsterConstants};
use pob_data_gen::game_data::GameDataBundle;
use pob_poe1::calc::Poe1CalcOutput;
use serde_json::{Value, json};

use crate::calc::fixtures::{
    START_NODE, SkillSpec, add_skill, assert_close, eval_main, rusted_sword,
};
use crate::{Gear, Node, Spec, TestResult, constants, data, item};

const SUMMON_GROUP: &str = "<Skill enabled=\"true\" includeInFullDPS=\"true\" mainActiveSkill=\"1\" \
     slot=\"\"><Gem nameSpec=\"SummonTestMinion\" skillId=\"SummonTestMinion\" level=\"1\" \
     quality=\"0\" enabled=\"true\" count=\"1\"/></Skill>";

const ZERO_ENEMY_MITIGATION: [&str; 2] = [
    r#"<Input name="enemyArmour" number="0"/>"#,
    r#"<Input name="enemyPhysicalReduction" number="0"/>"#,
];

fn minion_constants() -> Result<Poe1Constants, Box<dyn std::error::Error>> {
    let mut consts = constants()?;
    let flat = MonsterTable::try_from(vec![100.0])?;
    consts.monster_tables.ally_damage = flat.clone();
    consts.monster_tables.ally_life = flat.clone();
    consts.monster_tables.armour = flat.clone();
    consts.monster_tables.evasion = flat;
    consts.monster = Poe1MonsterConstants {
        base_critical_strike_multiplier: 130.0,
        critical_ailment_dot_multiplier: 0.0,
        critical_strike_chance_per_power_charge: 200.0,
        base_attack_speed_per_frenzy_charge: 15.0,
        base_cast_speed_per_frenzy_charge: 15.0,
        damage_final_per_frenzy_charge: 4.0,
        physical_damage_reduction_per_endurance_charge: 15.0,
        elemental_damage_reduction_per_endurance_charge: 15.0,
        base_max_fortification: 20.0,
    };
    Ok(consts)
}

fn minion_data() -> Result<GameDataBundle, Box<dyn std::error::Error>> {
    let mut val = serde_json::to_value(data()?)?;
    val["bases"].as_array_mut().ok_or("bases")?.push(json!({
        "implicit_mod_types": [],
        "name": "Crimson Jewel", "base_id": null, "item_type": "Jewel", "sub_type": null,
        "socket_limit": null, "tags": [], "implicit": null, "req_level": 1, "req_str": 0,
        "req_dex": 0, "req_int": 0, "hidden": false, "weapon": null, "armour": null,
        "flask": null, "charm": null, "tincture": null
    }));
    val["minions"] = json!({
        "TestMinion": {
            "fire_resist": 0, "cold_resist": 0, "lightning_resist": 0, "chaos_resist": 0, "base_damage_ignores_attack_speed": false, "hostile": false,
            "name": "Test Minion", "life": 2.0, "damage": 1.0, "damage_spread": 0.0,
            "attack_time": 1.0, "skill_list": ["MinionStrike"], "mod_list": []
        }
    });
    let skills = val["skills"].as_array_mut().ok_or("skills")?;
    skills.push(json!({
        "quality_stats": [], "alt_quality_stats": [], "gem_families": [], "minion_skill_types": [], "ignore_minion_types": false, "minion_uses": [], "minion_has_item_set": false,
        "id": "MinionStrike", "name": "MinionStrike", "is_support": false, "cast_time": 1.0,
        "skill_types": ["Attack", "Melee"],
        "require_skill_types": [], "add_skill_types": [], "exclude_skill_types": [],
        "levels": [{"stat_interpolation": [], "level": 1, "level_requirement": 1, "base_multiplier": 1.0,
                    "cost": {}, "reservation": {}}],
        "stat_sets": [{"base_flags": [], "stat_map": {}, "stat_keys": [], "constant_stats": [], "levels": []}]
    }));
    skills.push(json!({
        "quality_stats": [], "alt_quality_stats": [], "gem_families": [], "minion_skill_types": [], "ignore_minion_types": false, "minion_uses": [], "minion_has_item_set": false,
        "id": "SummonTestMinion", "name": "SummonTestMinion", "is_support": false,
        "cast_time": 0.75, "skill_types": ["Spell", "Minion", "CreatesMinion"],
        "minion_list": ["TestMinion"],
        "require_skill_types": [], "add_skill_types": [], "exclude_skill_types": [],
        "levels": [{"stat_interpolation": [], "level": 1, "level_requirement": 1, "cost": {}, "reservation": {}}],
        "stat_sets": [{"base_flags": [], "stat_map": {}, "stat_keys": [], "constant_stats": [], "levels": []}]
    }));
    val["gems"].as_array_mut().ok_or("gems")?.push(json!({
        "additional_granted_effect_ids": [],
        "id": "GemSummonTestMinion", "name": "SummonTestMinion",
        "granted_effect_id": "SummonTestMinion", "secondary_granted_effect_id": null,
        "tags": ["minion", "spell"], "req_str": 0, "req_dex": 0, "req_int": 0,
        "natural_max_level": 20, "is_support": false
    }));
    Ok(serde_json::from_value(val)?)
}

fn push_minion_base_mod(bundle: &mut GameDataBundle, mod_json: &Value) -> TestResult {
    let summon = bundle
        .skills
        .iter_mut()
        .find(|s| s.id == "SummonTestMinion")
        .ok_or("missing summon")?;
    summon
        .base_mods
        .push(serde_json::from_value(mod_json.clone())?);
    Ok(())
}

fn add_player_mod(
    bundle: &mut GameDataBundle,
    id: &str,
    mod_name: &str,
    mod_type: &str,
    mod_val: Value,
) -> TestResult {
    add_skill(
        bundle,
        &SkillSpec {
            types: &["Spell"],
            mod_type,
            mod_val,
            tags: json!([{"type": "GlobalEffect", "effectType": "GlobalDB"}]),
            ..SkillSpec::spell(id, &format!("stat_{id}"), [1.0, 1.0], mod_name)
        },
    )
}

fn eval_minion(
    bundle: &GameDataBundle,
    spec: &Spec<'_>,
    nodes: &[Node],
) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    eval_main(bundle, &minion_constants()?, spec, nodes)
}

#[test]
fn minion_full_dps_scales_with_count_parent_attack_time_and_parent_crit() -> TestResult {
    let mut bundle = minion_data()?;
    let two_minions = SUMMON_GROUP.replace("count=\"1\"", "count=\"2\"");
    let base = eval_minion(
        &bundle,
        &Spec {
            groups: &two_minions,
            config: &ZERO_ENEMY_MITIGATION,
            ..Spec::default()
        },
        &[START_NODE],
    )?;
    // Base weapon 100 phys, attack_time 1.0, 5% crit * 30% extra crit multi = 101.5 per minion.
    assert_close(base.stat("FullDPS"), 203.0);

    // Inherit parent main-hand attack time (2.0 APS) and crit chance (10% local crit).
    push_minion_base_mod(
        &mut bundle,
        &json!({
            "name": "NonSpectreMinionsUseParentMainHandAttackTime", "mod_type": "FLAG",
            "value": true, "flags": 0, "keyword_flags": 0, "tags": []
        }),
    )?;
    push_minion_base_mod(
        &mut bundle,
        &json!({
            "name": "MinionModifier", "mod_type": "LIST", "flags": 0, "keyword_flags": 0,
            "tags": [], "value": {"mod": {
                "name": "AttackCritIsEqualToParentMainHand", "mod_type": "FLAG",
                "value": true, "flags": 0, "keyword_flags": 0, "tags": []
            }}
        }),
    )?;
    let gear = [Gear {
        slot: "Weapon 1",
        text: item(
            "Rusted Sword",
            &[
                "Quality: 0",
                "100% increased Attack Speed",
                "100% increased Critical Strike Chance",
            ],
        ),
    }];
    let inherited = eval_minion(
        &bundle,
        &Spec {
            gear: &gear,
            groups: SUMMON_GROUP,
            config: &ZERO_ENEMY_MITIGATION,
            ..Spec::default()
        },
        &[START_NODE],
    )?;
    // Base Rusted Sword is 1.5 APS and 5% crit; +100% local each gives 3.0 APS and 10% crit.
    // 100 * (1 + 0.10 * 0.30) = 103.0 avg hit * 3.0 APS = 309.0 DPS.
    assert_close(inherited.stat("FullDPS"), 309.0);
    Ok(())
}

#[test]
fn minion_charges_and_onslaught_scale_full_dps() -> TestResult {
    let bundle = minion_data()?;
    let config = [
        ZERO_ENEMY_MITIGATION[0],
        ZERO_ENEMY_MITIGATION[1],
        r#"<Input name="minionsUsePowerCharges" boolean="true"/>"#,
        r#"<Input name="minionsUseFrenzyCharges" boolean="true"/>"#,
        r#"<Input name="minionsOverrideFrenzyCharges" number="2"/>"#,
        r#"<Input name="minionBuffOnslaught" boolean="true"/>"#,
    ];
    let out = eval_minion(
        &bundle,
        &Spec {
            groups: SUMMON_GROUP,
            config: &config,
            ..Spec::default()
        },
        &[START_NODE],
    )?;
    // 3 power charges (+600% crit -> 35% crit): avg mult = 1 + 0.35 * 0.30 = 1.105.
    // 2 frenzy charges (+30% speed, +8% more dmg) + Onslaught (+20% speed): 1.50 APS, 1.08 dmg.
    let expected = 100.0 * 1.08 * 1.105 * 1.50;
    assert_close(out.stat("FullDPS"), expected);
    Ok(())
}

#[test]
fn minion_buffs_respect_unscalable_and_deduplicate_by_name() -> TestResult {
    let mut bundle = minion_data()?;
    for (id, val) in [("WeakSharedAura", 20.0), ("StrongSharedAura", 40.0)] {
        add_skill(
            &mut bundle,
            &SkillSpec {
                types: &["Aura", "Spell"],
                mod_type: "INC",
                tags: json!([{"type": "GlobalEffect", "effectType": "Aura",
                              "effectName": "SharedAura"}]),
                ..SkillSpec::spell(id, &format!("stat_{id}"), [val, val], "PhysicalDamage")
            },
        )?;
    }
    add_skill(
        &mut bundle,
        &SkillSpec {
            types: &["Spell", "Buff"],
            mod_type: "MORE",
            tags: json!([{"type": "GlobalEffect", "effectType": "Buff",
                          "effectName": "FixedOffering", "applyMinions": true,
                          "unscalable": true}]),
            ..SkillSpec::spell("FixedOffering", "stat_fixed", [25.0, 25.0], "Damage")
        },
    )?;
    let groups = format!(
        "{SUMMON_GROUP}\
         <Skill enabled=\"true\" slot=\"\"><Gem nameSpec=\"WeakSharedAura\" \
         skillId=\"WeakSharedAura\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\" \
         enableGlobal1=\"true\"/></Skill>\
         <Skill enabled=\"true\" slot=\"\"><Gem nameSpec=\"StrongSharedAura\" \
         skillId=\"StrongSharedAura\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\" \
         enableGlobal1=\"true\"/></Skill>\
         <Skill enabled=\"true\" slot=\"\"><Gem nameSpec=\"FixedOffering\" \
         skillId=\"FixedOffering\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\" \
         enableGlobal1=\"true\"/></Skill>"
    );
    let node = Node(
        2,
        "AuraEffect",
        "notable",
        &["100% increased effect of non-curse auras you cast"],
    );
    // Minion BuffEffectOnSelf +100% scales regular buffs/auras but must NOT scale `unscalable`.
    push_minion_base_mod(
        &mut bundle,
        &json!({
            "name": "MinionModifier", "mod_type": "LIST", "flags": 0, "keyword_flags": 0,
            "tags": [], "value": {"mod": {
                "name": "BuffEffectOnSelf", "mod_type": "INC", "value": 100.0,
                "flags": 0, "keyword_flags": 0, "tags": []
            }}
        }),
    )?;
    let out = eval_minion(
        &bundle,
        &Spec {
            nodes: &[2],
            groups: &groups,
            config: &ZERO_ENEMY_MITIGATION,
            ..Spec::default()
        },
        &[START_NODE, node],
    )?;
    // SharedAura deduplicates to strongest (40% * (1 + 100% aura + 100% on-self) = 120% INC).
    // FixedOffering is unscalable, so it stays 25% MORE (not 50% MORE).
    let expected = 100.0 * (1.0 + 1.20) * 1.25 * 1.015;
    assert_close(out.stat("FullDPS"), expected);
    Ok(())
}

#[test]
fn global_effect_global_extra_skill_mod_applies_to_minion_not_player_skill() -> TestResult {
    let mut bundle = minion_data()?;
    let extra = json!({
        "name": "ExtraSkillMod", "mod_type": "LIST", "flags": 0, "keyword_flags": 0, "tags": [],
        "value": {"mod": {
            "name": "Damage", "mod_type": "MORE", "value": 50.0,
            "flags": 0, "keyword_flags": 0,
            "tags": [{"type": "GlobalEffect", "effectType": "Global",
                      "effectName": "MinionWhisper"}]
        }}
    });
    push_minion_base_mod(&mut bundle, &extra)?;
    let strike = bundle
        .skills
        .iter_mut()
        .find(|s| s.id == "TestStrike")
        .ok_or("missing TestStrike")?;
    strike.base_mods.push(serde_json::from_value(extra)?);

    let gear = rusted_sword();
    let plain_player = eval_minion(
        &minion_data()?,
        &Spec {
            gear: &gear,
            skill: true,
            config: &ZERO_ENEMY_MITIGATION,
            ..Spec::default()
        },
        &[START_NODE],
    )?;
    let with_global = eval_minion(
        &bundle,
        &Spec {
            gear: &gear,
            skill: true,
            config: &ZERO_ENEMY_MITIGATION,
            ..Spec::default()
        },
        &[START_NODE],
    )?;
    // Player skill ignores `GlobalEffect { effectType: "Global" }` extra skill mods.
    assert_close(with_global.stat("TotalDPS"), plain_player.stat("TotalDPS"));

    let minion_out = eval_minion(
        &bundle,
        &Spec {
            groups: SUMMON_GROUP,
            config: &ZERO_ENEMY_MITIGATION,
            ..Spec::default()
        },
        &[START_NODE],
    )?;
    // Minion reads `extra_skill_mods` directly: 101.5 * 1.50 = 152.25.
    assert_close(minion_out.stat("FullDPS"), 152.25);
    Ok(())
}

#[test]
fn minion_accuracy_equals_player_accuracy_without_double_counting_dexterity() -> TestResult {
    let mut bundle = minion_data()?;
    add_player_mod(
        &mut bundle,
        "GrantMinionAcc",
        "MinionAccuracyEqualsAccuracy",
        "FLAG",
        json!(true),
    )?;
    // Level 1 Marauder: 14 base Dex (+100 = 114 Dex -> 228 Dex acc), 0 base level acc (+100 flat),
    // and +50% inc Accuracy -> upstream pre-attribute formula gives 100 * 1.5 + 114 * 2 = 378 acc.
    let node = Node(
        2,
        "AccuracyNode",
        "notable",
        &[
            "+100 to Dexterity",
            "+100 to Accuracy Rating",
            "50% increased Accuracy Rating",
        ],
    );
    let groups = format!(
        "{SUMMON_GROUP}<Skill enabled=\"true\" slot=\"\"><Gem nameSpec=\"GrantMinionAcc\" \
         skillId=\"GrantMinionAcc\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\" \
         enableGlobal1=\"true\"/></Skill>"
    );
    let config = [
        ZERO_ENEMY_MITIGATION[0],
        ZERO_ENEMY_MITIGATION[1],
        r#"<Input name="enemyEvasion" number="1000"/>"#,
    ];
    let out = eval_minion(
        &bundle,
        &Spec {
            nodes: &[2],
            groups: &groups,
            config: &config,
            ..Spec::default()
        },
        &[START_NODE, node],
    )?;
    let acc: f64 = 100.0 * 1.5 + 114.0 * 2.0;
    let hit = (acc / (acc + (1000.0_f64 / 5.0).powf(0.9)) * 125.0)
        .round()
        .clamp(5.0, 100.0)
        / 100.0;
    // Hit chance affects both hit probability and crit confirmation (`crit = 5% * hit`).
    let expected = 100.0 * (1.0 + 0.05 * hit * 0.30) * hit;
    assert_close(out.stat("FullDPS"), expected);
    Ok(())
}

#[test]
fn strength_added_to_minions_and_parent_enemy_actors_resolve_during_setup() -> TestResult {
    let mut bundle = minion_data()?;
    add_player_mod(
        &mut bundle,
        "GrantBaron",
        "StrengthAddedToMinions",
        "BASE",
        json!(50.0),
    )?;
    // Parent +200 Str (232 total) with 50% added to minions -> 116 minion Str -> floor(116/5) = 23%
    // melee physical damage INC.
    let baron = Node(2, "Baron", "notable", &["+200 to Strength"]);
    let groups = format!(
        "{SUMMON_GROUP}<Skill enabled=\"true\" slot=\"\"><Gem nameSpec=\"GrantBaron\" \
         skillId=\"GrantBaron\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\" \
         enableGlobal1=\"true\"/></Skill>"
    );
    let nodes = [START_NODE, baron];
    let baron_out = eval_minion(
        &bundle,
        &Spec {
            nodes: &[2],
            groups: &groups,
            config: &ZERO_ENEMY_MITIGATION,
            ..Spec::default()
        },
        &nodes,
    )?;
    assert_close(baron_out.stat("FullDPS"), 100.0 * 1.23 * 1.015);

    // Minion modifiers referencing `actor = "parent"` and `actor = "enemy"` must resolve during
    // minion setup (`apply_onslaught` and `action_speed`).
    push_minion_base_mod(
        &mut bundle,
        &json!({
            "name": "MinionModifier", "mod_type": "LIST", "flags": 0, "keyword_flags": 0,
            "tags": [], "value": {"mod": {
                "name": "Onslaught", "mod_type": "FLAG", "value": true,
                "flags": 0, "keyword_flags": 0,
                "tags": [{"type": "ActorCondition", "actor": "parent", "var": "FullLife"}]
            }}
        }),
    )?;
    push_minion_base_mod(
        &mut bundle,
        &json!({
            "name": "MinionModifier", "mod_type": "LIST", "flags": 0, "keyword_flags": 0,
            "tags": [], "value": {"mod": {
                "name": "ActionSpeed", "mod_type": "INC", "value": 10.0,
                "flags": 0, "keyword_flags": 0,
                "tags": [{"type": "ActorCondition", "actor": "enemy", "var": "Intimidated"}]
            }}
        }),
    )?;
    let config = [
        ZERO_ENEMY_MITIGATION[0],
        ZERO_ENEMY_MITIGATION[1],
        r#"<Input name="conditionFullLife" boolean="true"/>"#,
        r#"<Input name="conditionEnemyIntimidated" boolean="true"/>"#,
    ];
    let actor_out = eval_minion(
        &bundle,
        &Spec {
            nodes: &[2],
            groups: &groups,
            config: &config,
            ..Spec::default()
        },
        &nodes,
    )?;
    // Intimidated adds +10% enemy DamageTaken; parent FullLife grants Onslaught (+20% attack speed)
    // and enemy Intimidated grants +10% ActionSpeed.
    let expected = 100.0 * 1.23 * 1.10 * 1.015 * 1.20 * 1.10;
    assert_close(actor_out.stat("FullDPS"), expected);
    Ok(())
}

#[test]
fn grand_spectrum_increments_multiplier_on_player_and_minion() -> TestResult {
    let bundle = minion_data()?;
    let player_spectrum = "\
        Rarity: UNIQUE\nGrand Spectrum\nCrimson Jewel\n\
        Implicits: 0\n+50 to Armour per Grand Spectrum";
    let minion_spectrum = "\
        Rarity: UNIQUE\nGrand Spectrum\nCrimson Jewel\n\
        Implicits: 0\nMinions deal 20% increased Damage per Grand Spectrum";
    let gear = [
        Gear {
            slot: "Jewel 20",
            text: player_spectrum.to_owned(),
        },
        Gear {
            slot: "Jewel 21",
            text: minion_spectrum.to_owned(),
        },
    ];
    let nodes = [
        START_NODE,
        Node(20, "S1", "jewel_socket", &[]),
        Node(21, "S2", "jewel_socket", &[]),
    ];
    let out = eval_minion(
        &bundle,
        &Spec {
            nodes: &[20, 21],
            gear: &gear,
            groups: SUMMON_GROUP,
            config: &ZERO_ENEMY_MITIGATION,
            tree_xml: r#"<Sockets><Socket nodeId="20" itemId="1"/><Socket nodeId="21" itemId="2"/></Sockets>"#,
            ..Spec::default()
        },
        &nodes,
    )?;
    // Two Grand Spectrum jewels -> Multiplier:GrandSpectrum = 2 on both player and minion.
    assert_close(out.stat("Armour"), 100.0);
    assert_close(out.stat("FullDPS"), 100.0 * 1.40 * 1.015);
    Ok(())
}
