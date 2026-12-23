//! Tests for the socket groups of the skills that passive nodes grant.

use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{EvalConfig, ModStore, ModType};
use pob_data_gen::game_data::{GameDataBundle, SkillDef, SkillOrigin};
use pob_data_gen::tree::PassiveTreeData;

use crate::calc::tests::{constants, game_data, ranger_tree, ranger_tree_of, test_env};
use crate::calc::{Poe2GameData, buffs, calculate_build, with_changed_gems, with_granted_groups};

#[test]
fn tree_granted_virtuous_barrier_scales_with_motes() -> Result<(), String> {
    assert_eq!(barrier_life_inc("")?, 6.0);
    Ok(())
}

#[test]
fn support_gem_that_grants_a_skill_adds_motes() -> Result<(), String> {
    // Upstream counts the motes of each gem with an active skill, such as Charged Mark, a support
    // gem with a Dexterity requirement (`CalcSetup.lua:2319-2338`): 3 + 2 + 2.
    let (tree, mut data, doc) = barrier_build(
        r#"<Skill enabled="true"><Gem nameSpec="Charger" skillId="Charger" level="1" enabled="true"/></Skill>"#,
        "Attack",
        "",
    )?;
    let support = data
        .skills
        .iter()
        .find(|skill| skill.id == "Boost")
        .cloned()
        .ok_or("no support")?;
    let granted = data
        .skills
        .iter()
        .find(|skill| skill.id == "Shot")
        .cloned()
        .ok_or("no skill")?;
    let mut gem = data
        .gems
        .iter()
        .find(|gem| gem.id == "G/Boost")
        .cloned()
        .ok_or("no gem")?;
    let ids = |id: &str| (id.to_owned(), format!("G/{id}"));
    (gem.name, gem.id) = ids("Charger");
    gem.granted_effect_id = "Charger".to_owned();
    gem.req_dex = 100;
    gem.additional_granted_effect_ids = vec!["ChargerSkill".to_owned()];
    data.skills.push(SkillDef {
        id: "Charger".to_owned(),
        name: "Charger".to_owned(),
        ..support
    });
    data.skills.push(SkillDef {
        id: "ChargerSkill".to_owned(),
        name: "Charger Skill".to_owned(),
        ..granted
    });
    data.gems.push(gem);
    let data = game_data(&serde_json::to_string(&data).map_err(|e| e.to_string())?)?;
    let env = test_env(&doc, &tree, &data)?;
    assert_eq!(
        env.db.state.multipliers.get("DexterityMoteSkillCount"),
        Some(&7.0)
    );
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
        let constants = constants()?;
        let parser = crate::mod_parser::ModParser::from_tree(&data, &tree, &constants);
        let result =
            calculate_build(&doc, &tree, &data, &constants, &parser).map_err(|e| e.to_string())?;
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
    let mut env = test_env(&doc, &tree, &data)?;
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
    let parser = crate::mod_parser::ModParser::from_tree(&data, &tree, &constants);
    let game = Poe2GameData::new(&tree, &data, &constants, &parser);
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

/// The groups after `with_granted_groups` of a build where node 6 grants Virtuous Barrier and is
/// allocated when `allocated`, with `extra_groups` and main group `main`.
fn synced_barrier_build(
    extra_groups: &str,
    allocated: bool,
    main: u32,
) -> Result<BuildDocument, String> {
    let (tree, mut data, mut doc) = barrier_build(extra_groups, "Attack", "")?;
    data.skills[0].origin = SkillOrigin::Passive;
    if !allocated {
        let spec = &mut doc.specs[0];
        spec.nodes.clear();
    }
    doc.meta.main_socket_group = main;
    let constants = constants()?;
    let parser = crate::mod_parser::ModParser::from_tree(&data, &tree, &constants);
    let game = Poe2GameData::new(&tree, &data, &constants, &parser);
    let synced = with_granted_groups(&doc, &game)
        .map_err(|e| e.to_string())?
        .ok_or("no group changes")?;
    assert!(
        with_granted_groups(&synced, &game)
            .map_err(|e| e.to_string())?
            .is_none(),
        "a second pass changes nothing"
    );
    Ok(synced)
}

const BARRIER_GEM: &str =
    r#"<Gem nameSpec="Virtuous Barrier" skillId="Barrier" level="1" enabled="true"/>"#;

#[test]
fn a_plain_group_of_the_skill_adopts_the_tree_group() -> Result<(), String> {
    // Upstream keeps the plain group with its supports, gives it the source, and removes the
    // tree group. The main group follows (`CalcSetup.lua:1934-1972`, `:2149`).
    let plain = format!(
        r#"<Skill enabled="true">{BARRIER_GEM}<Gem nameSpec="Boost" skillId="Boost" level="1" enabled="true"/></Skill>"#
    );
    let tree_group = format!(r#"<Skill enabled="true" source="Tree:6">{BARRIER_GEM}</Skill>"#);
    let doc = synced_barrier_build(&format!("{plain}{tree_group}"), true, 3)?;
    let groups = &doc.skill_sets[0].groups;
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[1].source.as_deref(), Some("Tree:6"));
    let ids: Vec<_> = groups[1]
        .gems
        .iter()
        .map(|gem| gem.skill_id.as_deref())
        .collect();
    assert_eq!(ids, [Some("Barrier"), Some("Boost")]);
    assert_eq!(doc.meta.main_socket_group, 2);
    Ok(())
}

#[test]
fn the_group_of_a_node_that_is_not_allocated_goes() -> Result<(), String> {
    let tree_group = format!(r#"<Skill enabled="true" source="Tree:6">{BARRIER_GEM}</Skill>"#);
    let doc = synced_barrier_build(&tree_group, false, 2)?;
    assert_eq!(doc.skill_sets[0].groups.len(), 1);
    // The number of the removed main group stays in the list (`CalcSetup.lua:1083`).
    assert_eq!(doc.meta.main_socket_group, 1);
    Ok(())
}

#[test]
fn a_new_tree_group_comes_after_the_groups_of_the_build() -> Result<(), String> {
    let doc = synced_barrier_build("", true, 1)?;
    let groups = &doc.skill_sets[0].groups;
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[1].source.as_deref(), Some("Tree:6"));
    assert_eq!(groups[1].gems[0].skill_id.as_deref(), Some("Barrier"));
    Ok(())
}

/// A tree whose node 6 grants Virtuous Barrier only with its variant 1.
fn variant_tree() -> Result<PassiveTreeData, String> {
    let node = |id: u32, variants: serde_json::Value| {
        serde_json::json!({ "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
            "id": id, "name": "Node", "kind": "notable", "stats": [], "in_edges": [],
            "out_edges": [], "grant_passive_points": 0, "variants": variants })
    };
    let barrier = serde_json::json!([
        { "effect_id": 1, "name": "Barrier", "stats": ["Grants Skill: Virtuous Barrier"] },
        { "effect_id": 2, "name": "Life", "stats": ["+10 to maximum Life"] }
    ]);
    ranger_tree_of(&[node(5, serde_json::json!([])), node(6, barrier)])
}

#[test]
fn the_chosen_variant_of_a_node_grants_its_skill() -> Result<(), String> {
    let (_, data, _) = barrier_build("", "Attack", "")?;
    let tree = variant_tree()?;
    let constants = constants()?;
    let parser = crate::mod_parser::ModParser::from_tree(&data, &tree, &constants);
    let game = Poe2GameData::new(&tree, &data, &constants, &parser);
    let doc = |effect: u32| {
        BuildDocument::parse(&format!(
            "<PathOfBuilding2><Build level=\"1\" className=\"Ranger\" mainSocketGroup=\"1\"/>\
            <Tree activeSpec=\"1\"><Spec classId=\"2\" nodes=\"6\"><Overrides><VariantOverride nodeId=\"6\" effectId=\"{effect}\"/></Overrides></Spec></Tree>\
            <Items activeItemSet=\"1\"><ItemSet id=\"1\"/></Items>\
            <Skills><Skill mainActiveSkill=\"1\" enabled=\"true\"><Gem nameSpec=\"Shot\" skillId=\"Shot\" level=\"1\" enabled=\"true\"/></Skill></Skills>\
            <Config activeConfigSet=\"1\"><ConfigSet id=\"1\"></ConfigSet></Config></PathOfBuilding2>"
        ))
        .map_err(|e| e.to_string())
    };
    let synced = with_granted_groups(&doc(1)?, &game)
        .map_err(|e| e.to_string())?
        .ok_or("no group changes")?;
    let groups = &synced.skill_sets[0].groups;
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[1].source.as_deref(), Some("Tree:6"));
    assert_eq!(groups[1].gems[0].skill_id.as_deref(), Some("Barrier"));
    // The other variant grants no skill.
    assert!(
        with_granted_groups(&doc(2)?, &game)
            .map_err(|e| e.to_string())?
            .is_none()
    );
    Ok(())
}
