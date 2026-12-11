//! Integration tests for per-skill `stat_map`, gem `quality_stats`, `customMods`, persistent
//! Spirit buffs, and `PoE` 2 config buffs.

use std::collections::BTreeMap;

use pob_core::Game;
use pob_core::build_xml::{
    BuildDocument, BuildMeta, ConfigInput, ConfigSet, GemSpec, SkillGroup, SkillSet, TreeSpec,
};
use pob_data_gen::constants::{GameConstantsBundle, SkillStatMapping, StatModTemplate};
use pob_data_gen::game_data::{
    ConstantStat, GameDataBundle, QualityStatDef, SkillDef, SkillLevelDef, StatLevelDef, StatSetDef,
};
use pob_data_gen::tree::PassiveTreeData;
use pob_poe2::calc::{CalcOutput, calculate_build_with_constants};
use serde_json::{Value, json};

const TEST_TREE_JSON: &str = r#"{
  "mastery_effects": {},
  "nodes": [{
    "mastery_effect_ids": [],
    "id": 1, "name": "Start", "kind": "class_start", "ascendancy_name": null,
    "class_start_index": null, "group_id": null, "orbit": null, "orbit_index": null,
    "out_edges": [], "in_edges": [], "stats": [], "grant_passive_points": 0
  }],
  "tree_version": "0_5",
  "game": "poe2",
  "upstream_commit": "test",
  "groups": [],
  "classes": [{
    "id": 7, "name": "Sorceress", "start_node": 1, "ascendancies": [],
    "base_str": 10, "base_dex": 10, "base_int": 20
  }]
}"#;

const TEST_CONSTANTS_JSON: &str = r#"{
  "game": "poe2",
  "upstream_commit": "test",
  "character_constants": {
    "max_power_charges": 3,
    "max_frenzy_charges": 3,
    "max_endurance_charges": 3
  },
  "game_constants": {
    "SkillDamageBaseEffectiveness": 1.0,
    "BaseMaximumRage": 30
  },
  "monster_constants": {},
  "monster_tables": {},
  "skill_stat_map": {
    "spell_minimum_base_fire_damage": {
      "mods": [{ "name": "SkillData", "mod_type": "LIST", "value": { "key": "FireMin" }, "flags": 0, "keyword_flags": 0, "tags": [] }],
      "groups": [], "div": null, "mult": null, "value": null, "base": null, "skill_flag": null
    },
    "spell_maximum_base_fire_damage": {
      "mods": [{ "name": "SkillData", "mod_type": "LIST", "value": { "key": "FireMax" }, "flags": 0, "keyword_flags": 0, "tags": [] }],
      "groups": [], "div": null, "mult": null, "value": null, "base": null, "skill_flag": null
    },
    "shared_stat": {
      "mods": [{ "name": "FireDamage", "mod_type": "INC", "value": null, "flags": 0, "keyword_flags": 0, "tags": [] }],
      "groups": [], "div": null, "mult": null, "value": null, "base": null, "skill_flag": null
    },
    "skill_can_fire_arrows": {
      "mods": [], "groups": [], "div": null, "mult": null, "value": null, "base": null, "skill_flag": "arrow"
    }
  },
  "misc_constants": {
    "ServerTickRate": 30.3030303030303,
    "TemporalChainsEffectCap": 75,
    "EnergyShieldRechargeBase": 0.125,
    "BlockChanceCap": 90
  },
  "high_precision_mods": []
}"#;

fn mod_tpl(name: &str, mod_type: &str) -> StatModTemplate {
    StatModTemplate {
        name: name.to_owned(),
        mod_type: mod_type.to_owned(),
        value: Value::Null,
        flags: 0,
        keyword_flags: 0,
        tags: Vec::new(),
    }
}

fn simple_mapping(name: &str, mod_type: &str) -> SkillStatMapping {
    SkillStatMapping {
        mods: vec![mod_tpl(name, mod_type)],
        groups: Vec::new(),
        div: None,
        mult: None,
        value: None,
        base: None,
        skill_flag: None,
    }
}

fn make_skill(
    id: &str,
    name: &str,
    is_support: bool,
    skill_types: &[&str],
    require_skill_types: &[&str],
    quality_stats: Vec<QualityStatDef>,
    stat_sets: Vec<StatSetDef>,
) -> SkillDef {
    SkillDef {
        id: id.to_owned(),
        name: name.to_owned(),
        is_support,
        cast_time: (!is_support).then_some(1.0),
        base_effectiveness: None,
        incremental_effectiveness: None,
        damage_effectiveness: None,
        skill_types: skill_types.iter().map(|s| (*s).to_owned()).collect(),
        require_skill_types: require_skill_types
            .iter()
            .map(|s| (*s).to_owned())
            .collect(),
        add_skill_types: Vec::new(),
        exclude_skill_types: Vec::new(),
        levels: vec![SkillLevelDef {
            level: 1,
            level_requirement: 1,
            ..SkillLevelDef::default()
        }],
        quality_stats,
        alt_quality_stats: Vec::new(),
        stat_sets,
        base_mods: Vec::new(),
        plus_version_of: None,
        part_count: 0,
        minion_list: Vec::new(),
    }
}

fn override_spell_skill() -> SkillDef {
    let shared_override: SkillStatMapping = serde_json::from_str(
        r#"{
          "mods": [{ "name": "Damage", "mod_type": "MORE", "value": null, "flags": 0, "keyword_flags": 0, "tags": [] }],
          "groups": [{ "mods": [{ "name": "CritChance", "mod_type": "BASE", "value": null, "flags": 0, "keyword_flags": 0, "tags": [] }], "div": 10.0, "mult": null, "value": null, "base": null }],
          "div": null, "mult": 2.0, "value": null, "base": null, "skill_flag": null
        }"#,
    )
    .unwrap_or_else(|_| simple_mapping("Damage", "MORE"));

    let mut stat_map = BTreeMap::new();
    stat_map.insert("shared_stat".to_owned(), shared_override);
    stat_map.insert("indexed_stat".to_owned(), simple_mapping("Damage", "MORE"));

    make_skill(
        "OverrideSpellPlayer",
        "Override Spell",
        false,
        &["Spell", "Damage", "Fire"],
        &[],
        vec![
            QualityStatDef {
                stat: "shared_stat".to_owned(),
                per_quality: 1.5,
                stat_set_indexes: Vec::new(),
            },
            QualityStatDef {
                stat: "indexed_stat".to_owned(),
                per_quality: 10.0,
                stat_set_indexes: vec![1],
            },
        ],
        vec![StatSetDef {
            label: Some("Primary".to_owned()),
            base_effectiveness: Some(1.0),
            incremental_effectiveness: Some(0.0),
            damage_incremental_effectiveness: None,
            base_flags: Vec::new(),
            stat_keys: vec![
                "spell_minimum_base_fire_damage".to_owned(),
                "spell_maximum_base_fire_damage".to_owned(),
            ],
            constant_stats: vec![
                ConstantStat {
                    key: "shared_stat".to_owned(),
                    value: 10.0,
                },
                ConstantStat {
                    key: "skill_can_fire_arrows".to_owned(),
                    value: 1.0,
                },
            ],
            levels: vec![StatLevelDef {
                level: 1,
                actor_level: Some(1.0),
                crit_chance: None,
                base_multiplier: None,
                stat_interpolation: vec![1, 1],
                values: vec![100.0, 100.0],
            }],
            stat_map,
            base_mods: Vec::new(),
        }],
    )
}

fn spirit_aura_skill() -> SkillDef {
    let aura_mapping: SkillStatMapping = serde_json::from_str(
        r#"{
          "mods": [{
            "name": "FireDamage", "mod_type": "INC", "value": null, "flags": 0, "keyword_flags": 0,
            "tags": [{ "type": "GlobalEffect", "effectType": "Aura", "effectName": "Spirit Aura" }]
          }],
          "groups": [], "div": null, "mult": null, "value": null, "base": null, "skill_flag": null
        }"#,
    )
    .unwrap_or_else(|_| simple_mapping("FireDamage", "INC"));

    let mut stat_map = BTreeMap::new();
    stat_map.insert("aura_fire_damage".to_owned(), aura_mapping);

    let mut skill = make_skill(
        "SpiritAuraPlayer",
        "Spirit Aura",
        false,
        &["Buff", "Aura", "Persistent", "HasReservation"],
        &[],
        Vec::new(),
        vec![StatSetDef {
            label: Some("Buff".to_owned()),
            base_effectiveness: None,
            incremental_effectiveness: None,
            damage_incremental_effectiveness: None,
            base_flags: Vec::new(),
            stat_keys: Vec::new(),
            constant_stats: vec![ConstantStat {
                key: "aura_fire_damage".to_owned(),
                value: 50.0,
            }],
            levels: vec![StatLevelDef {
                level: 1,
                actor_level: Some(1.0),
                ..StatLevelDef::default()
            }],
            stat_map,
            base_mods: Vec::new(),
        }],
    );
    skill.cast_time = None;
    skill.levels[0]
        .reservation
        .insert("spiritReservationFlat".to_owned(), 30.0);
    skill
}

fn plain_stat_set(
    label: Option<&str>,
    constant_stats: Vec<ConstantStat>,
    stat_map: BTreeMap<String, SkillStatMapping>,
) -> StatSetDef {
    StatSetDef {
        label: label.map(str::to_owned),
        base_effectiveness: None,
        incremental_effectiveness: None,
        damage_incremental_effectiveness: None,
        base_flags: Vec::new(),
        stat_keys: Vec::new(),
        constant_stats,
        levels: vec![StatLevelDef {
            level: 1,
            actor_level: Some(1.0),
            ..StatLevelDef::default()
        }],
        stat_map,
        base_mods: Vec::new(),
    }
}

fn aura_support_skill() -> SkillDef {
    let mut stat_map = BTreeMap::new();
    stat_map.insert(
        "support_aura_effect".to_owned(),
        simple_mapping("AuraEffect", "INC"),
    );
    let mut skill = make_skill(
        "AuraEffectSupportPlayer",
        "Aura Effect Support",
        true,
        &[],
        &["Aura"],
        Vec::new(),
        vec![plain_stat_set(
            None,
            vec![ConstantStat {
                key: "support_aura_effect".to_owned(),
                value: 20.0,
            }],
            stat_map,
        )],
    );
    skill.cast_time = None;
    skill
}

fn attack_strike_skill() -> SkillDef {
    make_skill(
        "AttackStrikePlayer",
        "Attack Strike",
        false,
        &["Attack", "Melee"],
        &[],
        Vec::new(),
        vec![plain_stat_set(None, Vec::new(), BTreeMap::new())],
    )
}

fn game_data() -> Result<GameDataBundle, String> {
    let skills = vec![
        override_spell_skill(),
        spirit_aura_skill(),
        aura_support_skill(),
        attack_strike_skill(),
    ];
    let bundle = pob_fixtures::complete_game_data(json!({
        "game": "poe2",
        "upstream_commit": "test",
        "bases": [],
        "gems": [],
        "skills": skills
    }));
    serde_json::from_value(bundle).map_err(|e| e.to_string())
}

fn num_input(name: &str, value: f64) -> ConfigInput {
    ConfigInput::Number {
        name: name.to_owned(),
        value,
    }
}

fn bool_input(name: &str, value: bool) -> ConfigInput {
    ConfigInput::Bool {
        name: name.to_owned(),
        value,
    }
}

fn gem_entry(skill_id: &str, quality: u32) -> GemSpec {
    GemSpec {
        name_spec: skill_id.to_owned(),
        skill_id: Some(skill_id.to_owned()),
        gem_id: None,
        variant_id: None,
        level: Some(1),
        corrupt_level: 0,
        corrupted: false,
        quality: Some(quality),
        quality_id: None,
        enabled: true,
        count: 1,
        enable_global1: true,
        enable_global2: true,
        skill_part: None,
        skill_minion_item_set: None,
        skill_mine_count: None,
        skill_stage_count: None,
        stat_set_indexes: BTreeMap::new(),
    }
}

fn skill_group(skill_id: &str, quality: u32) -> SkillGroup {
    SkillGroup {
        slot: None,
        enabled: true,
        label: None,
        source: None,
        imbued_support: None,
        main_active_skill: 1,
        include_in_full_dps: false,
        group_count: None,
        gems: vec![gem_entry(skill_id, quality)],
    }
}

fn run(groups: Vec<SkillGroup>, inputs: Vec<ConfigInput>) -> Result<CalcOutput, String> {
    let tree: PassiveTreeData = serde_json::from_str(TEST_TREE_JSON).map_err(|e| e.to_string())?;
    let constants: GameConstantsBundle =
        serde_json::from_str(TEST_CONSTANTS_JSON).map_err(|e| e.to_string())?;
    let mut all_inputs = vec![
        num_input("enemyFireResist", 0.0),
        num_input("enemyChaosResist", 0.0),
        num_input("enemyArmour", 0.0),
        num_input("resistancePenalty", 0.0),
    ];
    all_inputs.extend(inputs);

    let doc = BuildDocument {
        game: Game::Poe2,
        meta: BuildMeta {
            level: 1,
            target_version: None,
            class_name: Some("Sorceress".to_owned()),
            ascend_class_name: None,
            main_socket_group: 1,
            bandit: None,
            pantheon_major_god: None,
            pantheon_minor_god: None,
            character_level_auto_mode: false,
            view_mode: None,
            player_stats: BTreeMap::new(),
        },
        active_spec: 1,
        specs: vec![TreeSpec {
            class_id: Some(7),
            nodes: vec![1],
            ..TreeSpec::default()
        }],
        active_skill_set: 1,
        skill_sets: vec![SkillSet {
            id: 1,
            title: None,
            groups,
        }],
        items: Vec::new(),
        active_item_set: 1,
        item_sets: Vec::new(),
        active_config_set: 1,
        config_sets: vec![ConfigSet {
            id: 1,
            title: None,
            inputs: all_inputs,
            placeholders: Vec::new(),
            custom_modifier_blocks: Vec::new(),
        }],
        notes: None,
    };

    Ok(calculate_build_with_constants(&doc, &tree, &game_data()?, &constants).output)
}

#[test]
fn per_skill_stat_map_overrides_global_and_scales_quality_with_trunc() -> Result<(), String> {
    // quality 5 * 1.5 = 7.5 -> trunc = 7; + 10 constant = 17; local stat_map overrides FireDamage
    // INC with Damage MORE (34%) and CritChance BASE (+1.7%, CritEffect 1.017). Quality stats
    // apply unconditionally even when stat_set_indexes=[1] (+50% MORE Damage -> 1.34 * 1.50).
    let out = run(vec![skill_group("OverrideSpellPlayer", 5)], Vec::new())?;
    let hit = out.number("AverageHit").ok_or("missing AverageHit")?;
    assert!((hit - 134.0 * 1.5 * 1.017).abs() < 1e-9, "hit={hit}");
    assert!((out.number("CritChance").unwrap_or(0.0) - 1.7).abs() < 1e-9);
    Ok(())
}

#[test]
fn custom_mods_parses_lines_and_skips_comments() -> Result<(), String> {
    let inputs = vec![ConfigInput::Text {
        name: "customMods".to_owned(),
        value: "# comment\n\n/header\n// note\n+50 to Spirit\n25% increased Fire Damage\n"
            .to_owned(),
    }];
    let out = run(vec![skill_group("OverrideSpellPlayer", 0)], inputs)?;
    assert_eq!(out.number("Spirit"), Some(150.0));
    let hit = out.number("AverageHit").ok_or("missing AverageHit")?;
    // 100 * 1.20 (local MORE) * 1.25 (INC fire) * 1.01 (1% crit) = 151.5.
    assert!((hit - 151.5).abs() < 1e-9, "hit={hit}");
    Ok(())
}

#[test]
fn persistent_spirit_aura_applies_scaled_player_buff() -> Result<(), String> {
    let mut aura_group = skill_group("SpiritAuraPlayer", 0);
    aura_group
        .gems
        .push(gem_entry("AuraEffectSupportPlayer", 0));
    let out = run(
        vec![skill_group("OverrideSpellPlayer", 0), aura_group],
        Vec::new(),
    )?;
    // 100 base * 1.20 (local 10*2% more) * 1.60 (50% inc fire * 1.20 AuraEffect) * 1.01 = 193.92.
    let hit = out.number("AverageHit").ok_or("missing AverageHit")?;
    assert!((hit - 193.92).abs() < 1e-9, "hit={hit}");
    assert_eq!(out.number("SpiritReserved"), Some(30.0));
    Ok(())
}

#[test]
fn config_buffs_onslaught_arcane_surge_tailwind_and_rage() -> Result<(), String> {
    let out_spell = run(
        vec![skill_group("OverrideSpellPlayer", 0)],
        vec![
            bool_input("buffOnslaught", true),
            bool_input("buffArcaneSurge", true),
            num_input("multiplierTailwind", 5.0),
            ConfigInput::Text {
                name: "customMods".to_owned(),
                value: "100% increased effect of arcane surge on you".to_owned(),
            },
        ],
    )?;
    assert!((out_spell.number("MovementSpeedMod").unwrap_or(0.0) - 1.15).abs() < 1e-9);
    assert!((out_spell.number("Speed").unwrap_or(0.0) - 1.60).abs() < 1e-9);

    let out_atk_base = run(vec![skill_group("AttackStrikePlayer", 0)], Vec::new())?;
    let base_hit = out_atk_base
        .number("AverageHit")
        .ok_or("missing base hit")?;
    let out_atk_rage = run(
        vec![skill_group("AttackStrikePlayer", 0)],
        vec![
            bool_input("useRage", true),
            num_input("multiplierRage", 25.0),
        ],
    )?;
    let rage_hit = out_atk_rage
        .number("AverageHit")
        .ok_or("missing rage hit")?;
    // Unarmed 2..5 * 1.25 rounds to 3..6 (avg 4.5); * 1.05 crit = 4.725 vs base 3.675.
    assert!((base_hit - 3.675).abs() < 1e-9, "base={base_hit}");
    assert!((rage_hit - 4.725).abs() < 1e-9, "rage={rage_hit}");

    let out_extra = run(
        vec![skill_group("OverrideSpellPlayer", 0)],
        vec![
            bool_input("buffConsecratedGround", true),
            bool_input("buffUnholyMight", true),
        ],
    )?;
    let life = out_extra.number("Life").ok_or("missing Life")?;
    let expected_regen = (life * 0.05 * 10.0).round() / 10.0;
    assert_eq!(out_extra.number("LifeRegen"), Some(expected_regen));
    let hit_extra = out_extra.number("AverageHit").ok_or("missing hit")?;
    // (120 Fire + 36 Chaos from 30% Unholy Might) * 1.01 (1% crit) = 157.56.
    assert!((hit_extra - 157.56).abs() < 1e-9, "hit_extra={hit_extra}");
    Ok(())
}
