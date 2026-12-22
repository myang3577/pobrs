//! Movement and action speed, weapon damage, and energy shield recharge.

use crate::calculate_build;
use pob_core::build_xml::BuildDocument;
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;
use pob_poe2::calc::CalcResult;
use serde_json::{Value, json};

/// Passive nodes, each with its stat lines. The node id is the index plus 2.
const NODES: [&str; 12] = [
    "30% increased Movement Speed",
    "Ignore all Movement Penalties from Armour",
    "30% reduced Action Speed",
    "Your speed is unaffected by Slows",
    "Action Speed cannot be modified to below base value",
    "2000% increased Attack Speed",
    "10% increased Energy Shield Recharge Rate",
    "7% increased Energy Shield Recovery Rate",
    "Cannot Recharge Energy Shield",
    "12% more Energy Shield Recharge Rate\n13% more Energy Shield Recharge Rate",
    "20% increased Attack Speed",
    "Can attack as though using a Quarterstaff while both of your hand slots are empty Unarmed Attacks that would use your Quarterstaff's damage gain: Physical Damage based on their Skill Level 10% more Attack Speed per 100 Item Evasion Rating on Equipped Armour Items +1% to Critical Hit Chance per 100 Item Energy Shield on Equipped Armour Items",
];

const HOLLOW_PALM_ID: usize = 64_601;

fn node_id(index: usize) -> usize {
    if index == 11 {
        HOLLOW_PALM_ID
    } else {
        index + 2
    }
}

fn tree() -> Result<PassiveTreeData, String> {
    let node = |id: usize, stats: &[&str]| {
        let mut node = serde_json::Map::new();
        node.insert("id".to_owned(), json!(id));
        node.insert(
            "name".to_owned(),
            json!(if id == HOLLOW_PALM_ID {
                "Hollow Palm Technique"
            } else {
                "Node"
            }),
        );
        node.insert(
            "kind".to_owned(),
            json!(if id == HOLLOW_PALM_ID {
                "keystone"
            } else {
                "normal"
            }),
        );
        node.insert("stats".to_owned(), json!(stats));
        for key in [
            "ascendancy_name",
            "class_start_index",
            "group_id",
            "orbit",
            "orbit_index",
        ] {
            node.insert(key.to_owned(), Value::Null);
        }
        for key in [
            "out_edges",
            "in_edges",
            "mastery_effect_ids",
            "unlock_nodes",
        ] {
            node.insert(key.to_owned(), json!([]));
        }
        node.insert("grant_passive_points".to_owned(), json!(0));
        node.insert("free_allocate".to_owned(), json!(false));
        Value::Object(node)
    };
    let mut nodes = vec![node(1, &[])];
    nodes.extend(
        NODES
            .iter()
            .enumerate()
            .map(|(i, s)| node(node_id(i), &s.lines().collect::<Vec<_>>())),
    );
    let class = json!({
        "id": 7, "name": "Sorceress", "start_node": 1, "ascendancies": [],
        "base_str": 7, "base_dex": 7, "base_int": 15
    });
    let bundle = json!({
        "mastery_effects": {},
        "game": "poe2", "tree_version": "0_5", "upstream_commit": "test",
        "classes": [class], "groups": [], "nodes": nodes
    });
    serde_json::from_value(bundle).map_err(|e| e.to_string())
}

fn data() -> Result<GameDataBundle, String> {
    let armor = json!({
        "armour_min": 0, "armour_max": 0, "evasion_min": 0, "evasion_max": 0,
        "energy_shield_min": 1000, "energy_shield_max": 1000, "ward_min": 0, "ward_max": 0,
        "block_chance": 0, "movement_penalty": 0.03
    });
    let weapon = json!({
        "phys_min": 10, "phys_max": 20, "fire_min": 5, "fire_max": 9, "cold_min": 0,
        "cold_max": 0, "lightning_min": 0, "lightning_max": 0, "chaos_min": 0, "chaos_max": 0,
        "crit_chance_base": 5, "attack_rate_base": 1.5, "range": 11
    });
    let base = |name: &str, kind: &str, key: &str, stats: Value| {
        json!({
            "implicit_mod_types": [],
            "name": name, "item_type": kind, "tags": [], "req_level": 1, "req_str": 0,
            "req_dex": 0, "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false, key: stats
        })
    };
    let punch = json!({
        "quality_stats": [], "alt_quality_stats": [],
        "stat_sets": [{
            "base_flags": ["attack", "melee"], "stat_map": {},
            "label": null, "base_effectiveness": null, "incremental_effectiveness": null,
            "stat_keys": [], "constant_stats": [],
            "levels": [{ "level": 1, "actor_level": 1.0, "stat_interpolation": [], "values": [] }]
        }],
        "levels": [{ "stat_interpolation": [], "level": 1, "level_requirement": 0, "cost": {}, "reservation": {} }],
        "skill_types": ["Attack", "Melee"], "cast_time": 1.0, "is_support": false,
        "id": "MeleeUnarmedPlayer", "name": "Punch", "base_effectiveness": null,
        "incremental_effectiveness": null, "damage_effectiveness": null,
        "exclude_skill_types": [], "add_skill_types": [], "require_skill_types": []
    });
    let bundle = pob_fixtures::complete_game_data(json!({
        "game": "poe2", "upstream_commit": "test", "gems": [], "skills": [punch],
        "bases": [
            base("Test Robe", "Body Armour", "armour", armor),
            base("Test Bow", "Bow", "weapon", weapon),
            base("Test Quiver", "Quiver", "weapon", Value::Null),
        ]
    }));
    serde_json::from_value(bundle).map_err(|e| e.to_string())
}

fn constants(high_precision: &Value) -> Result<Poe2Constants, String> {
    pob_fixtures::poe2_constants_with(json!({ "high_precision_mods": high_precision }))
        .map_err(|e| e.to_string())
}

/// Runs a level 1 build with the allocated `nodes` and `items`, and no skill.
fn run_with(nodes: &[usize], items: &str, high_precision: &Value) -> Result<CalcResult, String> {
    let ids: Vec<String> = nodes.iter().map(|n| node_id(*n).to_string()).collect();
    let xml = format!(
        r#"<PathOfBuilding2>
  <Build level="1" className="Sorceress" mainSocketGroup="1"/>
  <Tree activeSpec="1"><Spec classId="7" nodes="1,{}"/></Tree>
  <Items activeItemSet="1">{items}</Items>
  <Config activeConfigSet="1"><ConfigSet id="1">
    <Input name="resistancePenalty" number="0"/>
    <Input name="enemyArmour" number="0"/>
  </ConfigSet></Config>
</PathOfBuilding2>"#,
        ids.join(",")
    );
    let doc = BuildDocument::parse(&xml).map_err(|e| e.to_string())?;
    calculate_build(&doc, &tree()?, &data()?, &constants(high_precision)?)
        .map_err(|e| e.to_string())
}

fn run(nodes: &[usize], items: &str) -> Result<CalcResult, String> {
    run_with(nodes, items, &json!([]))
}

const ROBE: &str = r#"<Item id="1">
Rarity: RARE
Test Robe
Test Robe
Implicit: 0
</Item>"#;
const ROBE_SLOT: &str = r#"<ItemSet id="1"><Slot name="Body Armour" itemId="1"/></ItemSet>"#;

fn robe() -> String {
    format!("{ROBE}{ROBE_SLOT}")
}

fn num(result: &CalcResult, name: &str) -> f64 {
    result.output.number(name).unwrap_or(f64::NAN)
}

#[test]
fn movement_speed_has_three_decimals_and_the_armor_penalty() -> Result<(), String> {
    // (1 - 0.03) * 1.3 = 1.261. Two decimals would give 1.26.
    let out = run(&[0], &robe())?;
    assert!((num(&out, "MovementSpeedMod") - 1.261).abs() < 1e-9);
    assert!((num(&out, "EffectiveMovementSpeedMod") - 1.261).abs() < 1e-9);
    let out = run(&[0, 1], &robe())?;
    assert!((num(&out, "MovementSpeedMod") - 1.3).abs() < 1e-9);
    let out = run(&[], &robe())?;
    assert!((num(&out, "MovementSpeedMod") - 0.97).abs() < 1e-9);
    Ok(())
}

#[test]
fn action_speed_applies_to_effective_movement_speed() -> Result<(), String> {
    let out = run(&[], "")?;
    assert_eq!(num(&out, "ActionSpeedMod"), 1.0);
    let out = run(&[2], "")?;
    assert!((num(&out, "ActionSpeedMod") - 0.7).abs() < 1e-9);
    assert!((num(&out, "EffectiveMovementSpeedMod") - 0.7).abs() < 1e-9);
    let out = run(&[0, 2], "")?;
    // 1.3 * 0.7 = 0.91
    assert!((num(&out, "EffectiveMovementSpeedMod") - 0.91).abs() < 1e-9);
    // Slows are ignored, or cannot go below the base value.
    assert_eq!(num(&run(&[2, 3], "")?, "ActionSpeedMod"), 1.0);
    assert_eq!(num(&run(&[2, 4], "")?, "ActionSpeedMod"), 1.0);
    Ok(())
}

#[test]
fn action_speed_applies_to_self_used_attacks() -> Result<(), String> {
    // 1.65 unarmed attack rate * 0.7 action speed = 1.155.
    let out = run(&[2], "")?;
    assert!((num(&out, "Speed") - 1.65 * 0.7).abs() < 1e-9);
    // Slow immunity restores full attack speed.
    let out = run(&[2, 3], "")?;
    assert!((num(&out, "Speed") - 1.65).abs() < 1e-9);
    Ok(())
}

#[test]
fn unarmed_default_attack_uses_the_unarmed_weapon_data() -> Result<(), String> {
    let out = run(&[], "")?;
    assert!((num(&out, "Speed") - 1.65).abs() < 1e-9);
    assert_eq!(num(&out, "MainHand.PhysicalMinBase"), 2.0);
    assert_eq!(num(&out, "MainHand.PhysicalMaxBase"), 5.0);
    assert_eq!(out.output.number("PhysicalMinBase"), None);
    assert_eq!(out.output.number("MainHand.EnemyStunDuration"), Some(0.35));
    assert_eq!(out.output.number("EnemyStunDuration"), None);
    Ok(())
}

#[test]
fn speed_is_capped_by_the_server_tick_rate() -> Result<(), String> {
    // 1.65 * 21 = 34.65 attacks per second without the cap.
    let out = run(&[5], "")?;
    assert!((num(&out, "Speed") - 30.303_030_303_030_3).abs() < 1e-9);
    // 1.65 * 1.2 = 1.98
    let out = run(&[10], "")?;
    assert!((num(&out, "Speed") - 1.98).abs() < 1e-9);
    Ok(())
}

#[test]
fn weapon_damage_is_whole_numbers_with_local_elemental_increases() -> Result<(), String> {
    let bow = |lines: &str| {
        format!(
            r#"<Item id="1">
Rarity: RARE
Test Bow
Test Bow
Implicit: 0
{lines}
</Item><ItemSet id="1"><Slot name="Weapon 1" itemId="1"/></ItemSet>"#
        )
    };
    let out = run(&[], &bow("25% increased Physical Damage"))?;
    // 10 * 1.25 = 12.5 and 20 * 1.25 = 25. A whole number rounds half away from zero.
    assert_eq!(num(&out, "MainHand.PhysicalMinBase"), 13.0);
    assert_eq!(num(&out, "MainHand.PhysicalMaxBase"), 25.0);
    assert_eq!(num(&out, "MainHand.FireMinBase"), 5.0);
    let out = run(&[], &bow("Has 30% increased Elemental Damage"))?;
    // 5 * 1.3 = 6.5 and 9 * 1.3 = 11.7. The mod is local, so it does not scale other damage.
    assert_eq!(num(&out, "MainHand.FireMinBase"), 7.0);
    assert_eq!(num(&out, "MainHand.FireMaxBase"), 12.0);
    assert_eq!(num(&out, "MainHand.PhysicalMinBase"), 10.0);
    assert!((num(&out, "Speed") - 1.5).abs() < 1e-9);
    Ok(())
}

#[test]
fn energy_shield_recharge_uses_recovery_rate_and_one_decimal() -> Result<(), String> {
    let out = run(&[], &robe())?;
    assert_eq!(num(&out, "EnergyShieldRecharge"), 125.0);
    assert_eq!(num(&out, "EnergyShieldRecoveryRateMod"), 1.0);
    // 1000 * 0.125 * 1.1 * 1.07 = 147.125, which is 147.1 with one decimal.
    let out = run(&[6, 7], &robe())?;
    assert_eq!(num(&out, "EnergyShieldRecharge"), 147.1);
    assert!((num(&out, "EnergyShieldRecoveryRateMod") - 1.07).abs() < 1e-9);
    Ok(())
}

#[test]
fn no_energy_shield_recharge_flag_sets_recharge_to_zero() -> Result<(), String> {
    let out = run(&[8], &robe())?;
    assert_eq!(out.output.number("EnergyShieldRecharge"), Some(0.0));
    Ok(())
}

#[test]
fn high_precision_mods_come_from_the_constants() -> Result<(), String> {
    let entry = |name: &str, mod_type: &str| json!([{ "name": name, "mod_type": mod_type, "precision": 3 }]);
    let default = run(&[9], &robe())?;
    let precise = run_with(&[9], &robe(), &entry("EnergyShieldRecharge", "MORE"))?;
    // The default keeps two decimals of the more multiplier. Three decimals change the result.
    assert!(
        (num(&default, "EnergyShieldRecharge") - num(&precise, "EnergyShieldRecharge")).abs()
            > 1e-9,
        "{} == {}",
        num(&default, "EnergyShieldRecharge"),
        num(&precise, "EnergyShieldRecharge")
    );
    assert!(precise.warnings.is_empty(), "{:?}", precise.warnings);
    let bad = constants(&entry("CritChance", "NOPE")).err();
    assert_eq!(bad.as_deref(), Some("unknown mod type NOPE on CritChance"));
    Ok(())
}

/// Leech, gain on hit and kill, per-type hit stats, skill stats, and effects on self.
mod leech_and_hit_stats {
    use crate::common::{eval_simple, fire_spell, gem_slot};
    use crate::parse_mod;
    use pob_poe2::calc::CalcOutput;
    use serde_json::json;

    fn out_num(out: &CalcOutput, name: &str) -> Result<f64, String> {
        out.number(name).ok_or_else(|| format!("missing {name}"))
    }

    fn close(actual: f64, expected: f64, what: &str) {
        let tolerance = 1e-6 * expected.abs().max(1.0);
        assert!(
            (actual - expected).abs() < tolerance,
            "{what}: want {expected}, got {actual}"
        );
    }

    fn bolt_lines(lines: &[&str]) -> Result<CalcOutput, String> {
        let enemy = r#"<Input name="enemyIsBoss" string="None"/><Input name="enemyFireResist" number="0"/>"#;
        let config = format!(
            r#"{enemy}<Input name="customMods" string="{}"/>"#,
            lines.join("&#10;")
        );
        let skills = json!([fire_spell("FireBolt", 100.0, 100.0)]);
        eval_simple(&skills, &gem_slot("FireBolt", false), &config)
    }

    #[test]
    fn leech_line_is_parsed() {
        let result = parse_mod("Leeches 5% of Fire Damage as Life");
        assert!(result.is_complete());
        assert_eq!(result.mods[0].name, "FireDamageLifeLeech");
        assert!(!result.mods[0].flags.is_empty());
        let attack = parse_mod("Leeches 2% of Physical Attack Damage as Mana");
        assert!(attack.is_complete());
        assert_eq!(attack.mods[0].name, "PhysicalDamageManaLeech");
        assert!(!attack.mods[0].flags.is_empty());
    }

    #[test]
    fn hit_stats_report_per_type_averages_and_totals() -> Result<(), String> {
        let out = bolt_lines(&[])?;
        close(out_num(&out, "FireHitAverage")?, 100.0, "fire hit");
        close(out_num(&out, "PhysicalHitAverage")?, 0.0, "physical hit");
        close(out_num(&out, "FireStoredHitAvg")?, 100.0, "stored hit");
        close(out_num(&out, "TotalMin")?, 100.0, "total min");
        close(out_num(&out, "TotalMax")?, 100.0, "total max");
        let crit = out_num(&out, "CritChance")? / 100.0;
        let crit_avg = out_num(&out, "FireCritAverage")?;
        close(
            out_num(&out, "FireStoredCombinedAvg")?,
            crit_avg * crit + 100.0 * (1.0 - crit),
            "stored combined",
        );
        close(
            out_num(&out, "PreEffectiveCritChance")?,
            out_num(&out, "CritChance")?,
            "pre crit",
        );
        Ok(())
    }

    #[test]
    fn skill_stats_have_neutral_values_without_modifiers() -> Result<(), String> {
        let out = bolt_lines(&[])?;
        close(out_num(&out, "DurationMod")?, 1.0, "duration mod");
        close(out_num(&out, "TotemDuration")?, 0.0, "totem duration");
        close(out_num(&out, "CullMultiplier")?, 1.0, "cull");
        close(
            out_num(&out, "ReservationDpsMultiplier")?,
            1.0,
            "reservation",
        );
        close(
            out_num(&out, "WithBleedDPS")?,
            out_num(&out, "TotalDPS")?,
            "with bleed",
        );
        let more = bolt_lines(&["50% increased Skill Effect Duration"])?;
        close(out_num(&more, "DurationMod")?, 1.5, "increased duration");
        Ok(())
    }

    #[test]
    fn gain_on_hit_and_kill_scale_with_the_hit_rate() -> Result<(), String> {
        let out = bolt_lines(&["Gain 7 Life per Enemy Hit", "Gain 3 Life per Enemy Killed"])?;
        let speed = out_num(&out, "Speed")?;
        let hit_rate = out_num(&out, "HitChance")? / 100.0 * speed;
        close(out_num(&out, "LifeOnHit")?, 7.0, "on hit");
        close(
            out_num(&out, "LifeOnHitRate")?,
            7.0 * hit_rate,
            "on hit rate",
        );
        close(out_num(&out, "LifeOnKill")?, 3.0, "on kill");
        close(out_num(&out, "ManaOnHit")?, 0.0, "mana on hit");
        Ok(())
    }

    #[test]
    fn effects_on_self_and_debuff_expiry() -> Result<(), String> {
        let out = bolt_lines(&["25% increased Curse Effect on you"])?;
        close(out_num(&out, "ExposureEffectOnSelf")?, 100.0, "exposure");
        close(
            out_num(&out, "DebuffExpirationModifier")?,
            100.0,
            "expiry modifier",
        );
        close(out_num(&out, "SelfBleedEffect")?, 100.0, "bleed effect");
        close(out_num(&out, "LightRadiusMod")?, 1.0, "light radius");
        close(out_num(&out, "StunDuration")?, 0.528, "stun duration");
        close(out_num(&out, "PresenceRadiusMetres")?, 4.0, "presence");
        Ok(())
    }

    #[test]
    fn projectile_level_lines_raise_the_gem_level() {
        let result = parse_mod("+2 to Level of all Projectile Skills");
        assert!(result.is_complete());
        assert_eq!(result.mods[0].name, "GemLevel");
        assert_ne!(result.mods[0].tags, [] as [pob_core::mod_db::ModTag; 0]);
    }
}

#[test]
fn hollow_palm_requires_empty_hands() -> Result<(), String> {
    let armor = format!(
        "{}{}",
        ROBE.replace("Implicit: 0", "Implicit: 0\n+1000 to Evasion Rating"),
        ROBE_SLOT
    );
    let plain = run(&[], &armor)?;
    let hollow = run(&[11], &armor)?;
    assert!(num(&hollow, "Speed") > num(&plain, "Speed"));
    assert!(num(&hollow, "CritChance") > num(&plain, "CritChance"));
    let equipped = format!(
        "{}<Item id=\"2\">Rarity: NORMAL\nTest Bow\nTest Bow</Item><ItemSet id=\"1\"><Slot name=\"Body Armour\" itemId=\"1\"/><Slot name=\"Weapon 1\" itemId=\"2\"/></ItemSet>",
        ROBE.replace("Implicit: 0", "Implicit: 0\n+1000 to Evasion Rating")
    );
    let with_weapon = run(&[11], &equipped)?;
    let without_keystone = run(&[], &equipped)?;
    assert_eq!(num(&with_weapon, "Speed"), num(&without_keystone, "Speed"));
    assert_eq!(
        num(&with_weapon, "CritChance"),
        num(&without_keystone, "CritChance")
    );
    Ok(())
}

#[test]
fn a_quiver_without_a_bow_leaves_the_hands_empty_for_hollow_palm() -> Result<(), String> {
    let gear = |off_hand: &str| {
        format!(
            "{ROBE}<Item id=\"2\">Rarity: NORMAL\nTest Quiver</Item><ItemSet id=\"1\">\
             <Slot name=\"Body Armour\" itemId=\"1\"/>{off_hand}</ItemSet>"
        )
    };
    let empty = run(&[11], &gear(""))?;
    let quiver = run(&[11], &gear(r#"<Slot name="Weapon 2" itemId="2"/>"#))?;
    let no_keystone = run(&[], &gear(""))?;
    assert!(num(&empty, "CritChance") > num(&no_keystone, "CritChance"));
    for stat in ["CritChance", "Speed"] {
        assert_eq!(num(&quiver, stat), num(&empty, stat), "{stat}");
    }
    Ok(())
}

#[test]
fn hand_specific_damage_stays_local_to_the_matching_hand() -> Result<(), String> {
    let bow = |line: &str, slot: &str| {
        format!(
            r#"<Item id="1">Rarity: RARE
Test Bow
Test Bow
Implicit: 0
{line}
</Item><ItemSet id="1"><Slot name="{slot}" itemId="1"/></ItemSet>"#
        )
    };
    let baseline = run(&[], &bow("", "Weapon 1"))?;
    let wrong_hand = run(
        &[],
        &bow("Adds 270 to 315 Cold Damage in Off Hand", "Weapon 1"),
    )?;
    let right_hand = run(
        &[],
        &bow("Adds 270 to 315 Cold Damage in Main Hand", "Weapon 1"),
    )?;
    assert_eq!(
        num(&wrong_hand, "MainHand.ColdMinBase"),
        num(&baseline, "MainHand.ColdMinBase")
    );
    assert_eq!(num(&right_hand, "MainHand.ColdMinBase"), 270.0);
    assert_eq!(num(&right_hand, "MainHand.ColdMaxBase"), 315.0);
    Ok(())
}
