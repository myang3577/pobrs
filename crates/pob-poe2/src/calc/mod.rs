//! `PoE` 2 headless calculation pipeline (`CalcSetup`, `CalcDefence`, and `CalcOffence` upstream).
//!
//! [`calculate_build`] reads a parsed build, the passive tree, and the game data. It returns the
//! `mainOutput` stats that upstream `PoB` 2 writes to its golden files. The pipeline covers
//! character setup, attributes, life, mana, spirit, defences, and the core offence stats of the
//! main skill. Stats that need unported upstream features are absent from the output.

mod breakdown;
mod buffs;
mod config;
mod conversion;
mod damage;
mod defence;
mod ehp;
mod items;
mod offence;
mod output;
mod setup;
mod skill;
mod stat_map;
mod tree;

use std::borrow::Cow;

use pob_core::breakdown::StatBreakdown;
use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{EvalConfig, ModQueries, ModStore, ModType};
use pob_core::{CalcPurpose, CalcRequest};
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;

pub use breakdown::{CalcError, SUPPORTED_BREAKDOWN_STATS, stat_breakdown, stat_breakdown_with};
pub use items::{
    SlotUnlocks, base_weapon_slot_name, equipment_off_hand_compatible, equipment_slot_available,
    jewel_socket_accepts, jewel_socket_count, weapon_set_slot_name, weapon_slot_in_use,
    weapon_slot_set,
};
pub use items::{build_planner_item_text, character_runes, item_card};
pub use items::{compatible_runes, find_base, resolved_runes, rune_influences};
pub(crate) use items::{is_base_skill_implicit, prepare_saved_rune_lines};
pub use output::{CalcOutput, CalcResult, GroupSpiritReservation};
pub use setup::gem_stat_requirement;
use setup::weapon_sets::{self, MainGroupChoices, OtherWeaponSet};
pub use setup::weapon_sets::{
    FixedWeaponSets, GroupWeaponSets, skill_group_weapon_sets, skill_groups_listed,
};
use skill::GemLimits;
pub use skill::{
    compatible_support_skill_ids, gem_data, gem_instance_stats, gem_states,
    group_active_skill_entries, group_display_label, has_global_effect, skill_type_id,
    with_granted_groups,
};
pub use stat_map::skill_type_name;
pub use tree::{
    disconnected_nodes, jewel_radii, node_granted_skills, passive_tree_annotations, spec_class,
    unsupported_stat_lines,
};

/// Highest character level `PoB` calculates.
const MAX_LEVEL: u32 = 100;

/// Data for the active `PoE` 2 passive tree and calculation.
#[derive(Debug, Clone, Copy)]
pub struct Poe2GameData<'a> {
    /// Passive tree selected for the build's active spec.
    pub tree: &'a PassiveTreeData,
    /// Item, gem, and skill definitions.
    pub data: &'a GameDataBundle,
    /// Character, monster, and skill stat constants.
    pub constants: &'a Poe2Constants,
    /// The original build when an item comparison changes socket allocation or jewels.
    /// Conquests still use its passive spec and jewel limits.
    pub conquest_source: Option<&'a BuildDocument>,
}

/// Calculates the `mainOutput` stats of the active setup of `doc`.
///
/// Unknown classes, nodes, items, and unreadable modifier lines do not stop the calculation.
/// Each one adds a message to [`CalcResult::warnings`].
#[must_use]
pub fn calculate_build(
    doc: &BuildDocument,
    tree: &PassiveTreeData,
    data: &GameDataBundle,
    constants: &Poe2Constants,
) -> CalcResult {
    let game = Poe2GameData {
        tree,
        data,
        constants,
        conquest_source: None,
    };
    calculate_request(doc, &game, &CalcRequest::default())
}

/// Calculates a build, and gives what `request` asks for.
#[must_use]
pub fn calculate_request(
    doc: &BuildDocument,
    data: &Poe2GameData<'_>,
    request: &CalcRequest<'_>,
) -> CalcResult {
    calculate_with(doc, *data, None, request)
}

fn calculate_with(
    doc: &BuildDocument,
    game: Poe2GameData<'_>,
    mut breakdown: Option<&mut StatBreakdown>,
    request: &CalcRequest<'_>,
) -> CalcResult {
    let known = skill::with_known_gems(doc, game.data);
    let doc = known.as_ref().unwrap_or(doc);
    let calcs = request
        .calcs_group
        .and_then(|group| doc.with_calcs_group(group));
    let doc = calcs.as_ref().unwrap_or(doc);
    let clamped = skill::with_main_group_in_list(doc);
    let doc = clamped.as_ref().unwrap_or(doc);
    let choices = if calcs.is_some() {
        MainGroupChoices::Calcs
    } else {
        MainGroupChoices::Main
    };
    let (resolved, env) =
        weapon_sets::resolve_granted(doc, game, (request.mode, choices), |doc, env| {
            skill::with_granted_groups_of(doc, env, &game)
        });
    let Performed {
        doc,
        mut env,
        output: mut out,
    } = perform(
        &resolved,
        env,
        game,
        (
            breakdown.as_deref_mut(),
            request.purpose == CalcPurpose::Calcs,
        ),
    );
    let other_set = OtherWeaponSet {
        doc: &resolved,
        game,
        mode: request.mode,
    };
    let mut queries = ModQueries::new(request).with_ignore_source_in_conditions();
    offence::calculate(&env, &doc, other_set, &mut out, breakdown, &mut queries);
    items::record_slot_flags(&env, &mut out);
    if request.lists.unpayable_skills {
        offence::list_unpayable_skills(&env, &doc, game, &mut out);
    }
    if request.lists.effects {
        buffs::effect_lists::add_player_lists(&env, &doc, game, &mut out);
    }
    let config_usage = request
        .config_usage
        .then(|| config::usage::of_build(&env, &doc, game, &out));
    out.calc_warnings = std::mem::take(&mut env.calc_warnings);
    // Upstream also checks the augments of the weapon-set contexts that it evaluates for the
    // groups of the other sets (`CalcSetup.lua:1786-1806`, `2553`).
    for other in env.other_sets.iter().flatten() {
        let warnings = &mut out.calc_warnings.augment_limit;
        for warning in &other.calc_warnings.augment_limit {
            if !warnings.contains(warning) {
                warnings.push(warning.clone());
            }
        }
    }
    skill::add_gem_warnings(&doc, game.data, GemLimits::of(&env), &mut out.calc_warnings);
    CalcResult {
        weapon_set: env.weapon_set,
        output: out,
        warnings: env.warnings,
        mods: queries.finish(),
        config_usage,
    }
}

/// A build whose modifiers, buffs, and defences are calculated.
struct Performed<'a> {
    /// The build with the gems that its modifiers change.
    doc: Cow<'a, BuildDocument>,
    env: setup::Env<'static>,
    output: CalcOutput,
}

/// Returns `doc` with the gems that the modifiers of `env` change.
fn with_changed_gems<'a>(
    doc: &'a BuildDocument,
    env: &setup::Env<'_>,
    game: Poe2GameData<'_>,
) -> Cow<'a, BuildDocument> {
    // Adoption resets the gem quality, so the global quality bonus must come after it.
    let quality = env
        .db
        .sum(ModType::Base, &["ActiveGemQuality"], &EvalConfig::default());
    let mut result = Cow::Borrowed(doc);
    if let Some(changed) = skill::with_usable_item_levels(&result, env, game.data) {
        result = Cow::Owned(changed);
    }
    if let Some(changed) = skill::with_tree_groups(&result, env, game.data) {
        result = Cow::Owned(changed);
    }
    if let Some(changed) = skill::with_global_quality(&result, game.data, quality) {
        result = Cow::Owned(changed);
    }
    if let Some(changed) = skill::without_granted_corruption(&result) {
        result = Cow::Owned(changed);
    }
    if let Some(changed) = skill::with_thorns(&result, &env.db, game.data, game.constants) {
        result = Cow::Owned(changed);
    }
    result
}

/// Calculates everything but the offence of `doc`, whose base modifiers `env` has.
fn perform<'a>(
    doc: &'a BuildDocument,
    mut env: setup::Env<'static>,
    game: Poe2GameData<'_>,
    (mut breakdown, breakdowns): (Option<&mut StatBreakdown>, bool),
) -> Performed<'a> {
    let Poe2GameData {
        tree: tree_data,
        data,
        constants,
        ..
    } = game;
    let changed = with_changed_gems(doc, &env, game);
    let doc = changed.as_ref();
    // The `Shapeshifted` condition must exist before buff effects and gem levels read it
    // (`CalcPerform.lua:1869` before `2048`).
    offence::apply_main_skill_form(&mut env, doc, data, constants);
    ehp::apply_proximity_conditions(&mut env);
    config::apply_consumable_buffs(&mut env);
    config::apply_mana_regen_to_rage(&mut env);
    if env.mode.combat() {
        config::apply_consecrated_ground(&mut env);
    }
    skill::minions::apply_umbral_souls(&mut env, doc, data, constants);
    buffs::apply_buffs(&mut env, doc, data, constants);
    buffs::apply_extra_auras(&mut env);
    buffs::apply_party_extra_auras(&mut env, &doc.party);
    if offence::main_skill_is_totem(&env, doc, data, constants) {
        buffs::apply_extra_auras_to_totems(&mut env);
    }
    let (skill_mods, skill_cfg) = offence::main_skill_mods(&env, doc, data, constants);
    // The enemy modifiers include the exposure that the buff effects read (`CalcPerform.lua:3457`).
    config::apply_enemy_modifiers(&mut env);
    let mut out = CalcOutput {
        breakdowns: breakdowns.then(Default::default),
        ..CalcOutput::default()
    };
    // Decay reads its modifiers before defence publishes stats such as Life.
    offence::decay::calculate(&mut env, doc, game, &mut out);
    defence::set_early_life(&mut env);
    config::apply_buff_effects(&mut env, &skill_mods, &skill_cfg);
    tree::apply_pending_keystones(&mut env, tree_data);
    for (name, limit) in &env.minion_limits {
        out.set(name, *limit);
    }
    offence::apply_main_skill_hit_conditions(&mut env, doc, data, constants, &mut out);
    if env.mode.buffs() {
        env.warcries = offence::warcries(&env, doc, data, constants);
    }
    config::calculate_charges(&mut env, &skill_cfg, &mut out, false);
    buffs::apply_self_curses(&mut env, data, constants);
    defence::calculate(
        &mut env,
        doc,
        data,
        constants,
        &mut out,
        breakdown.as_deref_mut(),
    );
    config::calculate_charges(&mut env, &skill_cfg, &mut out, true);
    skill::minions::add_ally_life(&mut env, doc, (data, constants), &mut out);
    ehp::calculate_recovery(&mut env, &mut out);
    if let Some(b) = breakdown.as_deref_mut() {
        breakdown::survivability::capture_recovery(b, &env, &out);
    }
    ehp::calculate_reservations(&env, &mut out);
    ehp::calculate_life_recoverable(&env, &mut out);
    ehp::emit_misc_defence(&env, &mut out);
    ehp::calculate(&env, constants, &mut out, breakdown.as_deref_mut());
    if let Some(b) = breakdown {
        breakdown::defence::capture_deflection(b, &env);
        breakdown::defence::capture_output(b, &out);
    }
    buffs::finish_party_exports(&mut env, &mut out);
    Performed {
        doc: changed,
        env,
        output: out,
    }
}

#[cfg(test)]
mod tests {
    use super::{Poe2GameData, setup};
    use pob_core::CalcMode;
    use pob_core::build_xml::BuildDocument;
    use pob_core::mod_db::{EvalConfig, ModStore, ModType, ModValue};
    use pob_data_gen::constants::Poe2Constants;
    use pob_data_gen::game_data::GameDataBundle;
    use pob_data_gen::tree::PassiveTreeData;

    pub(in crate::calc) fn constants() -> Result<Poe2Constants, String> {
        pob_fixtures::poe2_constants().map_err(|e| e.to_string())
    }

    pub(in crate::calc) fn test_env(
        doc: &BuildDocument,
        tree: &PassiveTreeData,
        data: &GameDataBundle,
    ) -> Result<setup::Env<'static>, String> {
        let constants = &constants()?;
        let game = Poe2GameData {
            tree,
            data,
            constants,
            conquest_source: None,
        };
        Ok(setup::build_env(doc, game, CalcMode::Effective))
    }

    /// Game data without gems, bases, or skills.
    fn empty_data() -> Result<GameDataBundle, String> {
        game_data(r#"{"game":"poe2","upstream_commit":"t"}"#)
    }

    /// Game data with the tables of `json`.
    pub(in crate::calc) fn game_data(json: &str) -> Result<GameDataBundle, String> {
        let tables = serde_json::from_str(json).map_err(|e| e.to_string())?;
        serde_json::from_value(pob_fixtures::complete_game_data(tables)).map_err(|e| e.to_string())
    }

    /// Tree with a Ranger start node (id 5) and, for each stat line, a node with id 6 + index.
    pub(in crate::calc) fn ranger_tree(node_stats: &[&str]) -> Result<PassiveTreeData, String> {
        let mut nodes = vec![
            serde_json::json!({ "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": 5, "name": "Start", "kind": "normal",
            "stats": [], "in_edges": [], "out_edges": [], "grant_passive_points": 0 }),
        ];
        for (index, stat) in node_stats.iter().enumerate() {
            nodes.push(
                serde_json::json!({ "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": 6 + index, "name": "Node", "kind": "notable",
                "stats": [stat], "in_edges": [], "out_edges": [], "grant_passive_points": 0 }),
            );
        }
        ranger_tree_of(&nodes)
    }

    /// A Ranger tree with the start node 5 and `nodes`.
    pub(in crate::calc) fn ranger_tree_of(
        nodes: &[serde_json::Value],
    ) -> Result<PassiveTreeData, String> {
        serde_json::from_value(serde_json::json!({
            "mastery_effects": {},
            "game": "poe2", "tree_version": "0_5", "upstream_commit": "t", "groups": [],
            "nodes": nodes,
            "classes": [{ "id": 2, "name": "Ranger", "start_node": 5, "ascendancies": [],
                          "base_str": 7, "base_dex": 15, "base_int": 7 }]
        }))
        .map_err(|e| e.to_string())
    }

    #[test]
    fn grand_spectrum_adds_minion_modifier_copy() -> Result<(), String> {
        let tree: PassiveTreeData = serde_json::from_str(
            r#"{"mastery_effects": {}, "game":"poe2","tree_version":"0_5","upstream_commit":"t","groups":[],"nodes":[{"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id":1,"name":"R","kind":"normal","stats":[],"in_edges":[],"out_edges":[],"grant_passive_points":0},{"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id":10,"name":"Jewel Socket","kind":"jewel_socket","stats":[],"in_edges":[],"out_edges":[],"grant_passive_points":0}],"classes":[{"id":7,"name":"Sorceress","start_node":1,"ascendancies":[],"base_str":7,"base_dex":7,"base_int":15}]}"#,
        )
        .map_err(|e| e.to_string())?;
        let data: GameDataBundle = empty_data()?;
        let xml = "<PathOfBuilding2><Build level=\"1\" className=\"Sorceress\" mainSocketGroup=\"1\"/>\
            <Tree activeSpec=\"1\"><Spec classId=\"7\" nodes=\"10\"><Sockets><Socket nodeId=\"10\" itemId=\"1\"/></Sockets></Spec></Tree>\
            <Items activeItemSet=\"1\"><Item id=\"1\">Rarity: UNIQUE\nGrand Spectrum\nRuby</Item><ItemSet id=\"1\"/></Items>\
            <Skills></Skills><Config activeConfigSet=\"1\"><ConfigSet id=\"1\"></ConfigSet></Config></PathOfBuilding2>";
        let doc = BuildDocument::parse(xml).map_err(|e| e.to_string())?;
        let env = test_env(&doc, &tree, &data)?;
        let cfg = EvalConfig::default();
        assert_eq!(
            env.db
                .sum(ModType::Base, &["Multiplier:GrandSpectrum"], &cfg),
            1.0
        );
        let mut minion_mods = env
            .db
            .tabulate(Some(ModType::List), &["MinionModifier"], &cfg);
        minion_mods.retain(|entry| entry.source_mod.source.as_deref() != Some("Config"));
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
        let tree = ranger_tree(&[])?;
        let skill = r#"{"quality_stats": [], "alt_quality_stats": [], "id":"Tot","name":"Tot","is_support":false,"cast_time":1.0,"base_effectiveness":null,"incremental_effectiveness":null,"damage_effectiveness":null,"skill_types":["Spell"],"require_skill_types":[],"add_skill_types":[],"exclude_skill_types":[],"levels":[{"stat_interpolation": [], "level":1,"level_requirement":1,"cost":{},"reservation":{}}],"stat_sets":[{"label":null,"base_flags":["spell","totem"],"stat_keys":[],"constant_stats":[],"stat_map":{},"base_mods":[{"name":"ActiveTotemLimit","mod_type":"BASE","value":2.0,"flags":0,"keyword_flags":0,"tags":[]}],"levels":[{"level":1,"actor_level":1.0,"stat_interpolation":[],"values":[]}]}]}"#;
        let data = game_data(&format!(
            r#"{{"game":"poe2","upstream_commit":"t","gems":[],"bases":[],"skills":[{skill}]}}"#
        ))?;
        let xml = "<PathOfBuilding2><Build level=\"1\" className=\"Ranger\" mainSocketGroup=\"1\"/>\
            <Tree activeSpec=\"1\"><Spec classId=\"2\" nodes=\"\"/></Tree><Items activeItemSet=\"1\"><ItemSet id=\"1\"/></Items>\
            <Skills><Skill mainActiveSkill=\"1\" enabled=\"true\"><Gem nameSpec=\"Tot\" skillId=\"Tot\" level=\"1\" enabled=\"true\"/></Skill></Skills>\
            <Config activeConfigSet=\"1\"><ConfigSet id=\"1\"></ConfigSet></Config></PathOfBuilding2>";
        let doc = BuildDocument::parse(xml).map_err(|e| e.to_string())?;
        let mut env = test_env(&doc, &tree, &data)?;
        let mut out = super::CalcOutput::default();
        super::offence::apply_main_skill_hit_conditions(
            &mut env,
            &doc,
            &data,
            &constants()?,
            &mut out,
        );
        assert_eq!(out.number("TotemsSummoned"), Some(2.0));
        assert_eq!(
            env.enemy_db.state.multipliers.get("TotemsSummoned"),
            Some(&2.0)
        );
        assert_eq!(env.db.state.stats.get("TotemsSummoned"), Some(&2.0));
        Ok(())
    }
    #[test]
    fn shapeshift_form_sets_condition_and_form_mods() -> Result<(), String> {
        let tree = ranger_tree(&["10% increased Armour while Shapeshifted"])?;
        let data: GameDataBundle = empty_data()?;
        let xml = "<PathOfBuilding2><Build level=\"1\" className=\"Ranger\" mainSocketGroup=\"1\"/>\
            <Tree activeSpec=\"1\"><Spec classId=\"2\" nodes=\"6\"/></Tree></PathOfBuilding2>";
        let doc = BuildDocument::parse(xml).map_err(|e| e.to_string())?;
        let mut env = test_env(&doc, &tree, &data)?;
        let armour_inc = |env: &setup::Env| {
            env.db
                .sum(ModType::Inc, &["Armour"], &EvalConfig::default())
        };
        let types = |name: &str| std::collections::BTreeSet::from([name.to_owned()]);
        assert_eq!(armour_inc(&env), 0.0);
        super::skill::apply_form(&mut env, &types("Wolf"));
        assert_eq!(armour_inc(&env), 10.0);
        assert_eq!(
            env.db
                .sum(ModType::Inc, &["MovementSpeed"], &EvalConfig::default()),
            30.0
        );
        Ok(())
    }
    #[test]
    fn blasphemy_reserves_spirit_per_supported_curse() -> Result<(), String> {
        let tree = ranger_tree(&[])?;
        let skill = |id: &str, types: &str, stat_map: &str, constants: &str| {
            format!(
                r#"{{"quality_stats": [], "alt_quality_stats": [], "id":"{id}","name":"{id}","is_support":false,"cast_time":1.0,"base_effectiveness":null,"incremental_effectiveness":null,"damage_effectiveness":null,"skill_types":[{types}],"require_skill_types":[],"add_skill_types":[],"exclude_skill_types":[],"levels":[{{"stat_interpolation": [], "level":1,"level_requirement":1,"cost":{{}},"reservation":{{}}}}],"stat_sets":[{{"label":null,"base_flags":[],"stat_keys":[],"constant_stats":[{constants}],"stat_map":{{{stat_map}}},"levels":[{{"level":1,"actor_level":1.0,"stat_interpolation":[],"values":[]}}]}}]}}"#
            )
        };
        let gem = |id: &str, extra: &str| {
            format!(
                r#"{{"id":"G/{id}","name":"{id}","granted_effect_id":"{id}","is_support":false,"natural_max_level":20,"req_str":0,"req_dex":0,"req_int":100,"additional_granted_effect_ids":[{extra}],"secondary_granted_effect_id":null,"tags":[]}}"#
            )
        };
        // The Blasphemy support needs `AppliesCurse` and excludes totems (`act_int.lua:1066`).
        let support = r#"{"quality_stats": [], "alt_quality_stats": [], "id":"SupportBlasphemy","name":"SupportBlasphemy","is_support":true,"cast_time":1.0,"base_effectiveness":null,"incremental_effectiveness":null,"damage_effectiveness":null,"skill_types":[],"require_skill_types":["AppliesCurse"],"add_skill_types":[],"exclude_skill_types":["SummonsTotem"],"levels":[{"stat_interpolation": [], "level":1,"level_requirement":1,"cost":{},"reservation":{}}],"stat_sets":[{"label":null,"base_flags":[],"stat_keys":[],"constant_stats":[],"stat_map":{},"levels":[{"level":1,"actor_level":1.0,"stat_interpolation":[],"values":[]}]}]}"#;
        let per_curse = r#""blasphemy_base_spirit_reservation_per_socketed_curse":{"base":null,"div":null,"groups":[],"mult":null,"skill_flag":null,"value":null,"mods":[{"name":"SkillData","mod_type":"LIST","value":{"key":"blasphemyReservationFlatSpirit"},"flags":0,"keyword_flags":0,"tags":[]}]}"#;
        let blasphemy = skill(
            "Blasphemy",
            r#""HasReservation","IsBlasphemy""#,
            per_curse,
            r#"{"key":"blasphemy_base_spirit_reservation_per_socketed_curse","value":60}"#,
        );
        let curse = skill("Chains", r#""AppliesCurse""#, "", "");
        let totem_curse = skill("Totem", r#""AppliesCurse","SummonsTotem""#, "", "");
        let data = game_data(&format!(
            r#"{{"game":"poe2","upstream_commit":"t","gems":[{},{},{}],"bases":[],"skills":[{blasphemy},{curse},{totem_curse},{support}]}}"#,
            gem("Blasphemy", r#""SupportBlasphemy""#),
            gem("Chains", ""),
            gem("Totem", ""),
        ))?;
        let xml = "<PathOfBuilding2><Build level=\"1\" className=\"Ranger\" mainSocketGroup=\"1\"/>\
            <Tree activeSpec=\"1\"><Spec classId=\"2\" nodes=\"\"/></Tree><Items activeItemSet=\"1\"><ItemSet id=\"1\"/></Items>\
            <Skills><Skill mainActiveSkill=\"1\" enabled=\"true\"><Gem nameSpec=\"Blasphemy\" skillId=\"Blasphemy\" level=\"1\" enabled=\"true\"/>\
            <Gem nameSpec=\"Chains\" skillId=\"Chains\" level=\"1\" enabled=\"true\"/>\
            <Gem nameSpec=\"Totem\" skillId=\"Totem\" level=\"1\" enabled=\"true\"/></Skill></Skills>\
            <Config activeConfigSet=\"1\"><ConfigSet id=\"1\"></ConfigSet></Config></PathOfBuilding2>";
        let doc = BuildDocument::parse(xml).map_err(|e| e.to_string())?;
        let mut env = test_env(&doc, &tree, &data)?;
        let mut out = super::CalcOutput::default();
        out.set("Spirit", 100.0);
        super::defence::reservation::calculate(&mut env, &doc, &data, &constants()?, &mut out);
        assert_eq!(out.number("SpiritReserved"), Some(60.0));
        Ok(())
    }
    #[test]
    fn quality_of_all_skills_changes_every_gem_quality() -> Result<(), String> {
        let xml = "<PathOfBuilding2><Build level=\"1\" className=\"Ranger\" mainSocketGroup=\"1\"/>\
            <Skills><Skill enabled=\"true\"><Gem nameSpec=\"Shot\" skillId=\"Shot\" quality=\"10\" enabled=\"true\"/>\
            <Gem nameSpec=\"Support\" skillId=\"Support\" quality=\"10\" enabled=\"true\"/>\
            <Gem nameSpec=\"Thorns\" skillId=\"ThornsPlayer\" quality=\"0\" enabled=\"true\"/></Skill></Skills></PathOfBuilding2>";
        let doc = BuildDocument::parse(xml).map_err(|e| e.to_string())?;
        // Thorns has no gem, so it keeps its quality (`CalcSetup.lua:2359-2361`).
        let skill = |id: &str, is_support: bool| {
            serde_json::json!({
                "quality_stats": [], "alt_quality_stats": [], "id": id, "name": id,
                "is_support": is_support, "cast_time": null, "base_effectiveness": null,
                "incremental_effectiveness": null, "damage_effectiveness": null,
                "skill_types": [], "require_skill_types": [], "add_skill_types": [],
                "exclude_skill_types": [], "levels": [],
                "stat_sets": [{ "levels": [], "stat_map": {}, "constant_stats": [],
                    "stat_keys": [], "base_flags": [], "label": null }]
            })
        };
        let gem = |id: &str, is_support: bool| {
            serde_json::json!({
                "id": format!("G/{id}"), "name": id, "granted_effect_id": id,
                "is_support": is_support, "additional_granted_effect_ids": [],
                "secondary_granted_effect_id": null, "tags": [], "natural_max_level": 20,
                "req_str": 0, "req_dex": 0, "req_int": 0
            })
        };
        let data = game_data(
            &serde_json::json!({ "game": "poe2", "upstream_commit": "t",
                "gems": [gem("Shot", false), gem("Support", true)],
                "skills": [skill("Shot", false), skill("Support", true), skill("ThornsPlayer", false)]
            })
            .to_string(),
        )?;
        let parse = |line: &str| crate::mod_parser::parse_mod(line).mods;
        assert_eq!(parse("+2% to Quality of all Skills").len(), 1);
        assert_eq!(
            parse("-2% to Quality of all Skills")[0].value,
            ModValue::Number(-2.0)
        );
        assert!(super::skill::with_global_quality(&doc, &data, 0.0).is_none());
        let boosted = super::skill::with_global_quality(&doc, &data, 6.0)
            .ok_or_else(|| "expected a boosted document".to_owned())?;
        let qualities: Vec<_> = boosted.skill_sets[0].groups[0]
            .gems
            .iter()
            .map(|gem| gem.quality)
            .collect();
        assert_eq!(qualities, [Some(16), Some(16), Some(0)]);
        let lowered = super::skill::with_global_quality(&doc, &data, -12.0)
            .ok_or_else(|| "expected a lowered document".to_owned())?;
        assert_eq!(lowered.skill_sets[0].groups[0].gems[0].quality, Some(0));
        Ok(())
    }
}
