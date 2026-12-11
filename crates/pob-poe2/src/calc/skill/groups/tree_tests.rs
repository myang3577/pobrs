//! Tests for the socket groups of the skills that passive nodes grant.

use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{EvalConfig, ModStore, ModType};
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;

use crate::calc::tests::{constants, game_data, ranger_tree};
use crate::calc::{Poe2GameData, buffs, calculate_build, setup, with_changed_gems};

#[test]
fn tree_granted_virtuous_barrier_scales_with_motes() -> Result<(), String> {
    assert_eq!(barrier_life_inc("")?, 6.0);
    Ok(())
}

#[test]
fn disabled_tree_group_stays_disabled() -> Result<(), String> {
    let group = "<Skill source=\"Tree:6\" enabled=\"false\"><Gem nameSpec=\"Virtuous Barrier\" skillId=\"Barrier\" level=\"1\" enabled=\"true\"/></Skill>";
    assert_eq!(barrier_life_inc(group)?, 0.0);
    Ok(())
}

#[test]
fn enabled_tree_group_is_not_applied_twice() -> Result<(), String> {
    let group = "<Skill source=\"Tree:6\" enabled=\"true\"><Gem nameSpec=\"Virtuous Barrier\" skillId=\"Barrier\" level=\"1\" enabled=\"true\"/></Skill>";
    assert_eq!(barrier_life_inc(group)?, 6.0);
    Ok(())
}

#[test]
fn tree_group_gem_is_regenerated_and_enabled() -> Result<(), String> {
    // Upstream overwrites level, quality and `enabled` of the gem (`CalcSetup.lua:1945-1957`).
    let group = "<Skill source=\"Tree:6\" enabled=\"true\"><Gem nameSpec=\"Virtuous Barrier\" skillId=\"Barrier\" level=\"9\" quality=\"20\" enabled=\"false\"/></Skill>";
    assert_eq!(barrier_life_inc(group)?, 6.0);
    Ok(())
}

#[test]
fn tree_group_keeps_its_linked_supports() -> Result<(), String> {
    // Upstream replaces only the first gem of the group (`CalcSetup.lua:1935-1965`).
    let linked = "<Skill source=\"Tree:6\" enabled=\"true\"><Gem nameSpec=\"Virtuous Barrier\" skillId=\"Barrier\" level=\"9\" enabled=\"false\"/><Gem nameSpec=\"Boost\" skillId=\"Boost\" level=\"1\" enabled=\"true\"/></Skill>";
    assert_eq!(barrier_life_inc(linked)?, 12.0);
    Ok(())
}

#[test]
fn shapeshifted_condition_is_set_before_buff_effects() -> Result<(), String> {
    let config = "";
    // The Barrier itself has +100% Buff Effect while Shapeshifted.
    let life = |main_type: &str| -> Result<f64, String> {
        let (tree, data, doc) = barrier_build("", main_type, config)?;
        let result = calculate_build(&doc, &tree, &data, &constants()?);
        result.output.number("Life").ok_or("no Life".to_owned())
    };
    // Wolf form doubles the 6% Life from Virtuous Barrier; a plain attack does not.
    let plain = life("Attack")?;
    let wolf = life("Wolf")?;
    assert!(wolf > plain, "wolf {wolf} plain {plain}");
    Ok(())
}

/// Life INC that `apply_buffs` adds when node 6 grants Virtuous Barrier and `extra_group`
/// is an additional `<Skill>` in the build.
fn barrier_life_inc(extra_group: &str) -> Result<f64, String> {
    let (tree, data, doc) = barrier_build(extra_group, "Attack", "")?;
    let mut env = setup::build_env(&doc, &tree, &data, &constants()?);
    // Three base motes, and the Dexterity-only gem adds two Dexterity motes.
    assert_eq!(
        env.db.state.multipliers.get("StrengthMoteSkillCount"),
        Some(&3.0)
    );
    assert_eq!(
        env.db.state.multipliers.get("DexterityMoteSkillCount"),
        Some(&5.0)
    );
    let before = env.db.sum(ModType::Inc, &["Life"], &EvalConfig::default());
    let constants = constants()?;
    let game = Poe2GameData {
        tree: &tree,
        data: &data,
        constants: &constants,
    };
    let doc = with_changed_gems(&doc, &env, game);
    buffs::apply_buffs(&mut env, &doc, &data, &constants);
    let life_inc = env.db.sum(ModType::Inc, &["Life"], &EvalConfig::default());
    Ok(life_inc - before)
}

/// Build where node 6 grants Virtuous Barrier and the main skill has the skill type
/// `main_type`. `extra_group` is an additional `<Skill>` and `config` is extra config XML.
fn barrier_build(
    extra_group: &str,
    main_type: &str,
    config: &str,
) -> Result<(PassiveTreeData, GameDataBundle, BuildDocument), String> {
    let tree = ranger_tree(&["Grants Skill: Virtuous Barrier"])?;
    let gem = |id: &str, name: &str, req_dex: u32| {
        format!(
            r#"{{"id":"G/{id}","name":"{name}","granted_effect_id":"{id}","is_support":false,"natural_max_level":20,"req_str":0,"req_dex":{req_dex},"req_int":0,"additional_granted_effect_ids":[],"secondary_granted_effect_id":null,"tags":[]}}"#
        )
    };
    let barrier = r#"{"quality_stats": [], "alt_quality_stats": [], "id":"Barrier","name":"Virtuous Barrier","is_support":false,"cast_time":0.0,"base_effectiveness":null,"incremental_effectiveness":null,"damage_effectiveness":null,"skill_types":["Buff"],"require_skill_types":[],"add_skill_types":[],"exclude_skill_types":[],"levels":[{"stat_interpolation": [], "level":1,"level_requirement":0,"cost":{},"reservation":{}}],"stat_sets":[{"label":null,"base_flags":[],"stat_keys":[],"base_mods":[{"name":"BuffEffect","mod_type":"INC","value":100.0,"flags":0,"keyword_flags":0,"tags":[{"type":"Condition","var":"Shapeshifted"}]}],"constant_stats":[{"key":"gem_barrier_red_grants_maximum_life_+%","value":2}],"stat_map":{"gem_barrier_red_grants_maximum_life_+%":{"base":null,"div":null,"groups":[],"mult":null,"skill_flag":null,"value":null,"mods":[{"name":"Life","mod_type":"INC","value":null,"flags":0,"keyword_flags":0,"tags":[{"type":"Multiplier","var":"StrengthMoteSkillCount"},{"type":"GlobalEffect","effectType":"Buff"}]}]}},"levels":[{"level":1,"actor_level":1.0,"stat_interpolation":[],"values":[]}]}]}"#;
    let shot = r#"{"quality_stats": [], "alt_quality_stats": [], "id":"Shot","name":"Shot","is_support":false,"cast_time":1.0,"base_effectiveness":null,"incremental_effectiveness":null,"damage_effectiveness":null,"skill_types":["MAIN_TYPE"],"require_skill_types":[],"add_skill_types":[],"exclude_skill_types":[],"levels":[{"stat_interpolation": [], "level":1,"level_requirement":1,"cost":{},"reservation":{}}],"stat_sets":[{"label":null,"base_flags":[],"stat_keys":[],"constant_stats":[],"stat_map":{},"levels":[{"level":1,"actor_level":1.0,"stat_interpolation":[],"values":[]}]}]}"#
        .replace("MAIN_TYPE", main_type);
    // Support gem that doubles the buff effect of the skills it links to.
    let support = r#"{"quality_stats": [], "alt_quality_stats": [], "id":"Boost","name":"Boost","is_support":true,"cast_time":null,"base_effectiveness":null,"incremental_effectiveness":null,"damage_effectiveness":null,"skill_types":[],"require_skill_types":[],"add_skill_types":[],"exclude_skill_types":[],"levels":[{"stat_interpolation": [], "level":1,"level_requirement":0,"cost":{},"reservation":{}}],"stat_sets":[{"label":null,"base_flags":[],"stat_keys":[],"base_mods":[{"name":"BuffEffect","mod_type":"INC","value":100.0,"flags":0,"keyword_flags":0,"tags":[]}],"constant_stats":[],"stat_map":{},"levels":[{"level":1,"actor_level":1.0,"stat_interpolation":[],"values":[]}]}]}"#;
    let data = game_data(&format!(
        r#"{{"game":"poe2","upstream_commit":"t","gems":[{},{},{}],"bases":[],"skills":[{barrier},{shot},{support}]}}"#,
        gem("Barrier", "Virtuous Barrier", 0),
        gem("Shot", "Shot", 100),
        gem("Boost", "Boost", 0).replace("\"is_support\":false", "\"is_support\":true"),
    ))?;
    let xml = format!(
        "<PathOfBuilding2><Build level=\"1\" className=\"Ranger\" mainSocketGroup=\"1\"/>\
        <Tree activeSpec=\"1\"><Spec classId=\"2\" nodes=\"6\"/></Tree><Items activeItemSet=\"1\"><ItemSet id=\"1\"/></Items>\
        <Skills><Skill mainActiveSkill=\"1\" enabled=\"true\"><Gem nameSpec=\"Shot\" skillId=\"Shot\" level=\"1\" enabled=\"true\"/></Skill>{extra_group}</Skills>\
        <Config activeConfigSet=\"1\"><ConfigSet id=\"1\">{config}</ConfigSet></Config></PathOfBuilding2>"
    );
    let doc = BuildDocument::parse(&xml).map_err(|e| e.to_string())?;
    Ok((tree, data, doc))
}
