//! `PoE` 2 headless calculation pipeline (`CalcSetup`, `CalcDefence`, and `CalcOffence` upstream).
//!
//! [`calculate_build`] reads a parsed build, the passive tree, and the game data. It returns the
//! `mainOutput` stats that upstream `PoB` 2 writes to its golden files. The pipeline covers
//! character setup, attributes, life, mana, spirit, defences, and the core offence stats of the
//! main skill. Stats that need unported upstream features are absent from the output.

mod buffs;
mod config;
mod conversion;
mod damage;
mod defence;
mod ehp;
mod items;
mod lines;
mod offence;
mod output;
mod setup;
mod skill;
mod stat_map;
mod tree;

use pob_core::build_xml::BuildDocument;
use pob_data_gen::constants::GameConstantsBundle;
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;

pub use output::{CalcOutput, CalcResult};
pub(crate) use skill::skill_type_id;

/// Highest character level `PoB` calculates.
const MAX_LEVEL: u32 = 100;

/// Calculates the `mainOutput` stats of the active setup of `doc`.
///
/// Unknown classes, nodes, items, and unreadable modifier lines do not stop the calculation.
/// Each one adds a message to [`CalcResult::warnings`].
#[must_use]
pub fn calculate_build(
    doc: &BuildDocument,
    tree: &PassiveTreeData,
    data: &GameDataBundle,
) -> CalcResult {
    calculate(doc, tree, data, None)
}

/// Like [`calculate_build`], and adds the stats that need the game constants: evade chances,
/// damage reduction, maximum hit, and effective hit pool.
#[must_use]
pub fn calculate_build_with_constants(
    doc: &BuildDocument,
    tree: &PassiveTreeData,
    data: &GameDataBundle,
    constants: &GameConstantsBundle,
) -> CalcResult {
    calculate(doc, tree, data, Some(constants))
}

fn calculate(
    doc: &BuildDocument,
    tree: &PassiveTreeData,
    data: &GameDataBundle,
    constants: Option<&GameConstantsBundle>,
) -> CalcResult {
    let mut env = setup::build_env(doc, tree, data, constants);
    config::apply_consumable_buffs(&mut env);
    buffs::apply_buffs(&mut env, doc, data, constants);
    let skill_mods = offence::main_skill_mods(&env, doc, data, constants);
    config::apply_buff_effects(&mut env, &skill_mods);
    tree::apply_pending_keystones(&mut env, tree);
    let mut out = CalcOutput::default();
    config::apply_enemy_modifiers(&mut env);
    offence::apply_main_skill_hit_conditions(&mut env, doc, data, constants, &mut out);
    config::calculate_charges(&mut env, &mut out, false);
    defence::calculate(&mut env, doc, data, constants, &mut out);
    config::calculate_charges(&mut env, &mut out, true);
    ehp::calculate_recovery(&env, &mut out);
    ehp::calculate_reservations(&env, &mut out);
    ehp::emit_misc_defence(&env, &mut out);
    if let Some(constants) = constants {
        ehp::calculate(&env, constants, &mut out);
    }
    offence::calculate(&env, doc, data, constants, &mut out);
    CalcResult {
        output: out,
        warnings: env.warnings,
    }
}

#[cfg(test)]
mod tests {
    use super::setup;
    use pob_core::build_xml::BuildDocument;
    use pob_core::mod_db::{EvalConfig, ModStore, ModType, ModValue};
    use pob_data_gen::game_data::GameDataBundle;
    use pob_data_gen::tree::PassiveTreeData;

    #[test]
    fn grand_spectrum_adds_minion_modifier_copy() -> Result<(), String> {
        let tree: PassiveTreeData = serde_json::from_str(
            r#"{"game":"poe2","tree_version":"0_5","upstream_commit":"t","groups":[],"nodes":[{"id":1,"name":"R","kind":"normal","stats":[],"in_edges":[],"out_edges":[],"grant_passive_points":0},{"id":10,"name":"Jewel Socket","kind":"jewel_socket","stats":[],"in_edges":[],"out_edges":[],"grant_passive_points":0}],"classes":[{"id":7,"name":"Sorceress","start_node":1,"ascendancies":[],"base_str":7,"base_dex":7,"base_int":15}]}"#,
        )
        .map_err(|e| e.to_string())?;
        let data: GameDataBundle = serde_json::from_str(
            r#"{"game":"poe2","upstream_commit":"t","gems":[],"bases":[],"skills":[]}"#,
        )
        .map_err(|e| e.to_string())?;
        let xml = "<PathOfBuilding2><Build level=\"1\" className=\"Sorceress\" mainSocketGroup=\"1\"/>\
            <Tree activeSpec=\"1\"><Spec classId=\"7\" nodes=\"10\"><Sockets><Socket nodeId=\"10\" itemId=\"1\"/></Sockets></Spec></Tree>\
            <Items activeItemSet=\"1\"><Item id=\"1\">Rarity: UNIQUE\nGrand Spectrum\nRuby</Item><ItemSet id=\"1\"/></Items>\
            <Skills></Skills><Config activeConfigSet=\"1\"><ConfigSet id=\"1\"></ConfigSet></Config></PathOfBuilding2>";
        let doc = BuildDocument::parse(xml).map_err(|e| e.to_string())?;
        let env = setup::build_env(&doc, &tree, &data, None);
        let cfg = EvalConfig::default();
        assert_eq!(
            env.db
                .sum(ModType::Base, &["Multiplier:GrandSpectrum"], &cfg),
            1.0
        );
        let minion_mods = env
            .db
            .tabulate(Some(ModType::List), &["MinionModifier"], &cfg);
        assert_eq!(minion_mods.len(), 1);
        let ModValue::ListEntry(outer) = &minion_mods[0].value else {
            return Err("expected ListEntry".to_owned());
        };
        let Some(ModValue::ListEntry(inner)) = outer.get("mod") else {
            return Err("expected inner mod entry".to_owned());
        };
        assert_eq!(
            inner.get("name"),
            Some(&ModValue::Text("Multiplier:GrandSpectrum".to_owned()))
        );
        Ok(())
    }

    #[test]
    fn totem_skill_sets_the_enemy_totems_summoned_multiplier() -> Result<(), String> {
        let tree: PassiveTreeData = serde_json::from_value(serde_json::json!({
            "game": "poe2", "tree_version": "0_5", "upstream_commit": "t", "groups": [],
            "nodes": [{ "id": 5, "name": "Start", "kind": "normal", "stats": [], "in_edges": [],
                        "out_edges": [], "grant_passive_points": 0 }],
            "classes": [{ "id": 2, "name": "Ranger", "start_node": 5, "ascendancies": [],
                          "base_str": 7, "base_dex": 15, "base_int": 7 }]
        }))
        .map_err(|e| e.to_string())?;
        let skill = r#"{"id":"Tot","name":"Tot","is_support":false,"cast_time":1.0,"base_effectiveness":null,"incremental_effectiveness":null,"damage_effectiveness":null,"skill_types":["Spell"],"require_skill_types":[],"add_skill_types":[],"exclude_skill_types":[],"levels":[{"level":1,"level_requirement":1,"cost":{},"reservation":{}}],"stat_sets":[{"label":null,"base_flags":["spell","totem"],"stat_keys":[],"constant_stats":[],"stat_map":{},"base_mods":[{"name":"ActiveTotemLimit","mod_type":"BASE","value":2.0,"flags":0,"keyword_flags":0,"tags":[]}],"levels":[{"level":1,"actor_level":1.0,"stat_interpolation":[],"values":[]}]}]}"#;
        let data: GameDataBundle = serde_json::from_str(&format!(
            r#"{{"game":"poe2","upstream_commit":"t","gems":[],"bases":[],"skills":[{skill}]}}"#
        ))
        .map_err(|e| e.to_string())?;
        let xml = "<PathOfBuilding2><Build level=\"1\" className=\"Ranger\" mainSocketGroup=\"1\"/>\
            <Tree activeSpec=\"1\"><Spec classId=\"2\" nodes=\"\"/></Tree><Items activeItemSet=\"1\"><ItemSet id=\"1\"/></Items>\
            <Skills><Skill mainActiveSkill=\"1\" enabled=\"true\"><Gem nameSpec=\"Tot\" skillId=\"Tot\" level=\"1\" enabled=\"true\"/></Skill></Skills>\
            <Config activeConfigSet=\"1\"><ConfigSet id=\"1\"></ConfigSet></Config></PathOfBuilding2>";
        let doc = BuildDocument::parse(xml).map_err(|e| e.to_string())?;
        let mut env = setup::build_env(&doc, &tree, &data, None);
        let mut out = super::CalcOutput::default();
        super::offence::apply_main_skill_hit_conditions(&mut env, &doc, &data, None, &mut out);
        assert_eq!(out.number("TotemsSummoned"), Some(2.0));
        assert_eq!(
            env.enemy_db.state.multipliers.get("TotemsSummoned"),
            Some(&2.0)
        );
        assert_eq!(env.db.state.stats.get("TotemsSummoned"), Some(&2.0));
        Ok(())
    }
}
