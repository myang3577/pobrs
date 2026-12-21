//! Skill stat maps, per-stat scaling, quality stats, and spirit reservation.

use std::collections::BTreeMap;

use pob_core::build_xml::BuildDocument;
use pob_data_gen::constants::{SkillStatMapping, StatModTemplate, StatTag};
use pob_data_gen::game_data::{
    ConstantStat, GameDataBundle, GemDef, QualityStatDef, SkillDef, SkillLevelDef, StatLevelDef,
    StatSetDef,
};
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeClass, TreeNode};
use pob_poe2::calc::{CalcOutput, calculate_build};
use serde_json::{Value, json};

fn tree_node(
    id: u32,
    name: &str,
    kind: NodeKind,
    stats: Vec<String>,
    in_edges: Vec<u32>,
) -> TreeNode {
    TreeNode {
        id,
        name: name.to_owned(),
        kind,
        icon: None,
        inactive_icon: None,
        active_icon: None,
        active_effect_image: None,
        node_overlay: None,
        connection_art: None,
        stats,
        in_edges,
        out_edges: Vec::new(),
        connection_orbits: BTreeMap::new(),
        grant_passive_points: 0,
        orbit_index: None,
        orbit: None,
        group_id: None,
        class_start_index: None,
        ascendancy_name: None,
        mastery_effect_ids: Vec::new(),
        multiple_choice_option: false,
        contain_jewel_socket: false,
        options: BTreeMap::new(),
        variants: Vec::new(),
        variant_requirement: None,
        recipe: Vec::new(),
        reminder_text: Vec::new(),
        flavor_text: Vec::new(),
        unlock_nodes: Vec::new(),
        unlock_ascendancy: None,
        string_id: None,
        free_allocate: false,
    }
}

fn run_build(
    extra_nodes: Vec<TreeNode>,
    gems: &[GemDef],
    skills: &[SkillDef],
    skill_stat_map: BTreeMap<String, SkillStatMapping>,
    xml: &str,
) -> Result<CalcOutput, String> {
    let mut nodes = vec![tree_node(
        1,
        "Start",
        NodeKind::ClassStart,
        Vec::new(),
        Vec::new(),
    )];
    nodes.extend(extra_nodes);
    let tree: PassiveTreeData = serde_json::from_value(json!({
        "mastery_effects": {},
        "game": "poe2",
        "upstream_commit": "test",
        "tree_version": "0_5",
        "nodes": nodes,
        "groups": [],
        "classes": [TreeClass {
            id: 7,
            name: "Sorceress".to_owned(),
            start_node: Some(1),
            ascendancies: Vec::new(),
            base_str: 7,
            base_dex: 7,
            base_int: 15,
            background: None,
        }],
    }))
    .map_err(|e| e.to_string())?;
    let mut constants = crate::constants()?;
    constants.game_constants.skill_damage_base_effectiveness = 1.0;
    constants.skill_stat_map = skill_stat_map;
    let data: GameDataBundle = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe2",
        "upstream_commit": "test",
        "bases": [],
        "gems": gems,
        "skills": skills,
    })))
    .map_err(|e| e.to_string())?;
    let doc = BuildDocument::parse(xml).map_err(|e| e.to_string())?;
    Ok(calculate_build(&doc, &tree, &data, &constants).output)
}

fn build_xml(level: u32, nodes: &str, items: &str, skills: &str, config: &str) -> String {
    format!(
        "<PathOfBuilding2><Build level=\"{level}\" className=\"Sorceress\" mainSocketGroup=\"1\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"7\" nodes=\"{nodes}\"/></Tree>\
         {items}<Skills>{skills}</Skills>\
         <Config activeConfigSet=\"1\"><ConfigSet id=\"1\">{config}</ConfigSet></Config>\
         </PathOfBuilding2>"
    )
}

fn mapping(name: &str, mod_type: &str, value: Value, tags: Vec<StatTag>) -> SkillStatMapping {
    SkillStatMapping {
        mods: vec![StatModTemplate {
            name: name.to_owned(),
            mod_type: mod_type.to_owned(),
            value,
            flags: 0,
            keyword_flags: 0,
            tags,
        }],
        groups: Vec::new(),
        div: None,
        mult: None,
        value: None,
        base: None,
        skill_flag: None,
        fake_hit_ailment: None,
    }
}

fn global_tag(effect_type: &str, effect_name: Option<&str>, apply_not_player: bool) -> StatTag {
    let mut fields = BTreeMap::new();
    fields.insert(
        "effectType".to_owned(),
        Value::String(effect_type.to_owned()),
    );
    if let Some(n) = effect_name {
        fields.insert("effectName".to_owned(), Value::String(n.to_owned()));
    }
    if apply_not_player {
        fields.insert("applyNotPlayer".to_owned(), Value::Bool(true));
    }
    StatTag {
        tag_type: "GlobalEffect".to_owned(),
        fields,
    }
}

fn fire_stat_map() -> BTreeMap<String, SkillStatMapping> {
    BTreeMap::from([
        (
            "fire_min".to_owned(),
            mapping("SkillData", "LIST", json!({ "key": "FireMin" }), Vec::new()),
        ),
        (
            "fire_max".to_owned(),
            mapping("SkillData", "LIST", json!({ "key": "FireMax" }), Vec::new()),
        ),
        (
            "more_dmg".to_owned(),
            mapping("Damage", "MORE", Value::Null, Vec::new()),
        ),
    ])
}

fn simple_set(consts: &[(&str, f64)], flags: &[&str]) -> StatSetDef {
    StatSetDef {
        label: None,
        stat_description_scope: None,
        base_effectiveness: None,
        incremental_effectiveness: None,
        damage_incremental_effectiveness: None,
        base_flags: flags.iter().map(|s| (*s).to_owned()).collect(),
        cannot_hit: false,
        info_message: None,
        stat_keys: Vec::new(),
        constant_stats: consts
            .iter()
            .map(|(k, v)| ConstantStat {
                key: (*k).to_owned(),
                value: *v,
            })
            .collect(),
        levels: vec![StatLevelDef {
            level: 1,
            actor_level: Some(1.0),
            ..StatLevelDef::default()
        }],
        stat_map: BTreeMap::new(),
        base_mods: Vec::new(),
    }
}

fn active_skill(
    id: &str,
    name: &str,
    types: &[&str],
    levels: Vec<SkillLevelDef>,
    stat_sets: Vec<StatSetDef>,
) -> SkillDef {
    SkillDef {
        id: id.to_owned(),
        name: name.to_owned(),
        cast_time: Some(1.0),
        skill_types: types.iter().map(|s| (*s).to_owned()).collect(),
        levels,
        stat_sets,
        ..SkillDef::default()
    }
}

fn level_res(level: u32, req: u32, res: &[(&str, f64)]) -> SkillLevelDef {
    SkillLevelDef {
        level,
        level_requirement: req,
        reservation: res.iter().map(|(k, v)| ((*k).to_owned(), *v)).collect(),
        ..SkillLevelDef::default()
    }
}

#[test]
fn arcane_surge_reads_resolved_mana_for_per_stat_scaling() -> Result<(), String> {
    let node = tree_node(
        2,
        "Force of Will",
        NodeKind::Notable,
        vec!["10% increased Effect of Arcane Surge on you per 100 maximum Mana".to_owned()],
        vec![1],
    );
    let bolt = active_skill(
        "BoltPlayer",
        "Bolt",
        &["Spell", "Damage", "Fire"],
        vec![level_res(1, 1, &[])],
        vec![simple_set(
            &[("fire_min", 100.0), ("fire_max", 100.0)],
            &["spell", "hit"],
        )],
    );
    let xml = build_xml(
        1,
        "2",
        "",
        r#"<Skill mainActiveSkill="1" enabled="true"><Gem nameSpec="Bolt" skillId="BoltPlayer" level="1" enabled="true"/></Skill>"#,
        r#"<Input name="buffArcaneSurge" boolean="true"/><Input name="customMods" string="+3936 to maximum Mana"/>"#,
    );
    let out = run_build(vec![node], &[], &[bolt], fire_stat_map(), &xml)?;
    // (Base 34 + Int 30 + custom 3936) * 1.05 = 4200 Mana
    // -> 420% Arcane Surge effect -> +78% Cast Speed.
    assert_eq!(out.number("Mana"), Some(4200.0));
    let spd = out.number("Speed").ok_or("missing Speed")?;
    assert!((spd - 1.78).abs() < 1e-9, "spd={spd}");
    Ok(())
}

#[test]
fn quality_stats_apply_unconditionally_to_selected_stat_set() -> Result<(), String> {
    let mut skill = active_skill(
        "QualitySpellPlayer",
        "Quality Spell",
        &["Spell", "Damage", "Fire"],
        vec![level_res(1, 1, &[])],
        vec![
            simple_set(&[("fire_min", 50.0), ("fire_max", 50.0)], &["spell", "hit"]),
            simple_set(
                &[("fire_min", 100.0), ("fire_max", 100.0)],
                &["spell", "hit"],
            ),
        ],
    );
    skill.quality_stats = vec![QualityStatDef {
        stat: "more_dmg".to_owned(),
        per_quality: 2.0,
        stat_set_indexes: vec![0],
    }];
    let xml = build_xml(
        1,
        "",
        "",
        r#"<Skill mainActiveSkill="1" enabled="true"><Gem nameSpec="Q" skillId="QualitySpellPlayer" level="1" quality="10" enabled="true"><StatSetIndex grantedEffect="QualitySpellPlayer" index="2"/></Gem></Skill>"#,
        r#"<Input name="enemyFireResist" number="0"/><Input name="enemyArmour" number="0"/>"#,
    );
    let out = run_build(Vec::new(), &[], &[skill], fire_stat_map(), &xml)?;
    assert_eq!(out.number("FireMinBase"), Some(100.0));
    let hit = out.number("AverageHit").ok_or("missing AverageHit")?;
    assert!((hit - 120.0).abs() < 1e-9, "hit={hit}");
    Ok(())
}

/// The gem of `MainResPlayer`, which also grants `SecondaryResPlayer`.
fn main_res_gem() -> GemDef {
    GemDef {
        id: "GemMainRes".to_owned(),
        name: "Main Res".to_owned(),
        game_id: "GemMainRes".to_owned(),
        granted_effect_id: "MainResPlayer".to_owned(),
        secondary_granted_effect_id: None,
        additional_granted_effect_ids: vec!["SecondaryResPlayer".to_owned()],
        granted_effect_display_order: Vec::new(),
        tags: vec!["spell".to_owned()],
        gem_family: None,
        tag_string: String::new(),
        gem_type: None,
        tier: None,
        weapon_requirements: None,
        secondary_effect_name: None,
        req_str: 0,
        req_dex: 0,
        req_int: 0,
        natural_max_level: 20,
        is_support: false,
        is_lineage: false,
        listing: pob_data_gen::game_data::GemListing::Listed,
    }
}

#[test]
fn spirit_reservation_handles_gates_multipliers_extra_percent_levels_and_global2()
-> Result<(), String> {
    let stat_map = BTreeMap::from([(
        "extra_sp".to_owned(),
        mapping("ExtraSpirit", "BASE", Value::Null, Vec::new()),
    )]);
    let main_res = active_skill(
        "MainResPlayer",
        "Main Res",
        &["Buff", "HasReservation", "Spell"],
        vec![
            level_res(1, 1, &[("spiritReservationFlat", 20.0)]),
            level_res(2, 1, &[("spiritReservationFlat", 40.0)]),
        ],
        vec![simple_set(&[("extra_sp", 10.0)], &[])],
    );
    let sec_res = active_skill(
        "SecondaryResPlayer",
        "Secondary Res",
        &["Buff", "HasReservation"],
        vec![level_res(1, 1, &[("spiritReservationPercent", 10.0)])],
        vec![simple_set(&[], &[])],
    );
    let no_gate = active_skill(
        "NoGatePlayer",
        "No Gate",
        &["Spell"],
        vec![level_res(1, 1, &[("spiritReservationFlat", 30.0)])],
        vec![simple_set(&[], &[])],
    );
    let cost_instead = active_skill(
        "CostInsteadPlayer",
        "Cost Instead",
        &["HasReservation", "ReservationBecomesCost"],
        vec![level_res(1, 1, &[("spiritReservationFlat", 30.0)])],
        vec![simple_set(&[], &[])],
    );
    let mut mult_sup = active_skill(
        "ResMultSupportPlayer",
        "Res Mult Support",
        &[],
        vec![level_res(1, 0, &[("reservationMultiplier", 25.0)])],
        vec![simple_set(&[], &[])],
    );
    mult_sup.is_support = true;
    mult_sup.require_skill_types = vec!["Spell".to_owned()];

    let gem = main_res_gem();
    let xml = build_xml(
        1,
        "",
        "",
        r#"<Skill mainActiveSkill="1" enabled="true">
          <Gem nameSpec="Main Res" gemId="GemMainRes" skillId="MainResPlayer" level="1" enableGlobal1="true" enableGlobal2="true" enabled="true"/>
          <Gem nameSpec="Res Mult" skillId="ResMultSupportPlayer" level="1" enabled="true"/>
          <Gem nameSpec="No Gate" skillId="NoGatePlayer" level="1" enabled="true"/>
          <Gem nameSpec="Cost Instead" skillId="CostInsteadPlayer" level="1" enabled="true"/>
        </Skill>"#,
        r#"<Input name="customMods" string="+100 to Spirit&#10;+1 to Level of all Spell Skills"/>"#,
    );
    let out = run_build(
        Vec::new(),
        &[gem],
        &[main_res, sec_res, no_gate, cost_instead, mult_sup],
        stat_map,
        &xml,
    )?;
    // Spirit = 200. Main: lvl 2 (40) + ExtraSpirit 10 = 50 * 1.25 = 63.
    // Secondary: 10% = 20. Total = 83.
    assert_eq!(out.number("Spirit"), Some(200.0));
    assert_eq!(out.number("SpiritReserved"), Some(83.0));
    assert_eq!(
        out.group_spirit_reservations,
        [pob_poe2::calc::GroupSpiritReservation {
            group_index: 0,
            flat: 63.0,
            percent: 10.0,
            active: true,
        }]
    );
    Ok(())
}

#[test]
fn global_effect_owner_name_apply_not_player_and_stat_set_dedup() -> Result<(), String> {
    let mut stat_map = fire_stat_map();
    stat_map.insert(
        "supp_buff".to_owned(),
        mapping(
            "FireDamage",
            "INC",
            Value::Null,
            vec![global_tag("Buff", None, false)],
        ),
    );
    stat_map.insert(
        "skip_np".to_owned(),
        mapping(
            "FireDamage",
            "INC",
            Value::Null,
            vec![global_tag("Buff", None, true)],
        ),
    );
    stat_map.insert(
        "dedup_g".to_owned(),
        mapping(
            "Damage",
            "INC",
            Value::Null,
            vec![global_tag("Buff", Some("Dedup Buff"), false)],
        ),
    );
    stat_map.insert(
        "sec_g".to_owned(),
        mapping(
            "FireDamage",
            "INC",
            Value::Null,
            vec![global_tag("Buff", Some("Dedup Buff"), false)],
        ),
    );

    let owner = active_skill(
        "OwnerBuffPlayer",
        "Herald of Ash",
        &["Spell", "Buff", "Persistent", "Damage", "Fire"],
        vec![level_res(1, 1, &[])],
        vec![
            simple_set(
                &[
                    ("fire_min", 100.0),
                    ("fire_max", 100.0),
                    ("skip_np", 500.0),
                    ("dedup_g", 25.0),
                ],
                &["spell", "hit"],
            ),
            simple_set(&[("dedup_g", 999.0), ("sec_g", 10.0)], &["spell", "hit"]),
        ],
    );
    let mut supp = active_skill(
        "OwnerSupportPlayer",
        "Support Must Not Own",
        &[],
        vec![level_res(1, 0, &[])],
        vec![simple_set(&[("supp_buff", 50.0)], &[])],
    );
    supp.is_support = true;
    supp.require_skill_types = vec!["Buff".to_owned()];

    let xml = build_xml(
        1,
        "",
        "",
        r#"<Skill mainActiveSkill="1" enabled="true">
          <Gem nameSpec="Herald of Ash" skillId="OwnerBuffPlayer" level="1" enabled="true"/>
          <Gem nameSpec="Owner Support" skillId="OwnerSupportPlayer" level="1" enabled="true"/>
        </Skill>"#,
        r#"<Input name="enemyFireResist" number="0"/><Input name="enemyArmour" number="0"/>
        <Input name="customMods" string="100% increased Fire Damage while affected by Herald of Ash"/>"#,
    );
    let out = run_build(Vec::new(), &[], &[owner, supp], stat_map, &xml)?;
    // Support inherits owner "Herald of Ash" (+50% + 100%). skip_np (500%) skipped.
    // dedup_g takes 25% from set 0 (999% in set 1 skipped), sec_g adds 10% -> +185% = 285 hit.
    let hit = out.number("AverageHit").ok_or("missing AverageHit")?;
    assert!((hit - 285.0).abs() < 1e-9, "hit={hit}");
    Ok(())
}
