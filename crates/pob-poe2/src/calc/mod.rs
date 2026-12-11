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
use pob_core::mod_db::{EvalConfig, ModStore, ModType};
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::{ConfigUsage, GameDataBundle};
use pob_data_gen::tree::PassiveTreeData;

pub use breakdown::{CalcError, SUPPORTED_BREAKDOWN_STATS, stat_breakdown};
pub use items::{character_runes, item_card};
pub use items::{compatible_runes, find_base, resolved_runes, rune_influences};
pub use output::{CalcOutput, CalcResult, GroupSpiritReservation};
pub use setup::gem_stat_requirement;
use setup::weapon_sets;
pub use setup::weapon_sets::{FixedWeaponSets, GroupWeaponSets, skill_group_weapon_sets};
pub(crate) use skill::skill_type_id;
pub use skill::{
    apply_adopted_group_target, compatible_support_skill_ids, gem_instance_stats,
    group_active_skill_names,
};
pub use tree::{passive_tree_annotations, spec_class};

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
    };
    calculate_with(doc, game, None, None)
}

/// Calculates like [`calculate_build`], and tells how the build uses the config options.
#[must_use]
pub fn calculate_build_with_config(
    doc: &BuildDocument,
    game: Poe2GameData<'_>,
) -> (CalcResult, ConfigUsage) {
    let mut usage = ConfigUsage::default();
    let result = calculate_with(doc, game, None, Some(&mut usage));
    (result, usage)
}

fn calculate_with(
    doc: &BuildDocument,
    game: Poe2GameData<'_>,
    mut breakdown: Option<&mut StatBreakdown>,
    config_usage: Option<&mut ConfigUsage>,
) -> CalcResult {
    // Adoption removes the merged granted groups, so the gem requirements must count the result.
    let adopted = skill::with_adopted_legacy_groups(doc, game.data);
    let doc = adopted.as_ref().map_or(doc, |adopted| &adopted.doc);
    let (resolved, env) = weapon_sets::resolve(doc, game);
    let Performed {
        doc,
        env,
        output: mut out,
    } = perform(&resolved, env, game, breakdown.as_deref_mut());
    let other_set = OtherWeaponSet {
        doc: &resolved,
        game,
    };
    offence::calculate(&env, &doc, other_set, &mut out, breakdown);
    items::record_slot_flags(&env, &mut out);
    if let Some(adopted) = &adopted {
        adopted.align_reservations(&mut out.group_spirit_reservations);
        adopted.align_full_dps_rows(&mut out.full_dps_skills);
    }
    if let Some(usage) = config_usage {
        *usage = config::usage::of_build(&env, &doc, game, &out);
    }
    CalcResult {
        output: out,
        warnings: env.warnings,
    }
}

/// A build whose modifiers, buffs, and defences are calculated.
struct Performed<'a> {
    /// The build with the gems that its modifiers change.
    doc: Cow<'a, BuildDocument>,
    env: setup::Env<'static>,
    output: CalcOutput,
}

/// Calculates the skills of the weapon set that the main skill does not use.
#[derive(Clone, Copy)]
struct OtherWeaponSet<'a> {
    /// The build that [`weapon_sets::resolve`] gives.
    doc: &'a BuildDocument,
    game: Poe2GameData<'a>,
}

impl OtherWeaponSet<'_> {
    /// Calculates the build with a skill as its main skill, in the weapon set of that skill
    /// (`getSocketGroupOverride`).
    fn perform(&self, group_index: usize, skill_index: usize) -> Performed<'static> {
        let (doc, env) =
            weapon_sets::with_main_skill(self.doc, (group_index, skill_index), self.game);
        let Performed { doc, env, output } = perform(&doc, env, self.game, None);
        Performed {
            doc: Cow::Owned(doc.into_owned()),
            env,
            output,
        }
    }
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
    if let Some(changed) = skill::with_global_quality(&result, quality) {
        result = Cow::Owned(changed);
    }
    if let Some(changed) = skill::without_granted_corruption(&result) {
        result = Cow::Owned(changed);
    }
    if let Some(changed) = skill::with_item_triggered_skills(&result, game.data) {
        result = Cow::Owned(changed);
    }
    if let Some(changed) = skill::without_unused_thorns(&result, &env.db, game.data, game.constants)
    {
        result = Cow::Owned(changed);
    }
    result
}

/// Calculates everything but the offence of `doc`, whose base modifiers `env` has.
fn perform<'a>(
    doc: &'a BuildDocument,
    mut env: setup::Env<'static>,
    game: Poe2GameData<'_>,
    mut breakdown: Option<&mut StatBreakdown>,
) -> Performed<'a> {
    let Poe2GameData {
        tree: tree_data,
        data,
        constants,
    } = game;
    let changed = with_changed_gems(doc, &env, game);
    let doc = changed.as_ref();
    // The `Shapeshifted` condition must exist before buff effects and gem levels read it
    // (`CalcPerform.lua:1869` before `2048`).
    offence::apply_main_skill_form(&mut env, doc, data, constants);
    ehp::apply_proximity_conditions(&mut env);
    config::apply_consumable_buffs(&mut env);
    apply_mana_regen_to_rage(&mut env);
    skill::minions::apply_umbral_souls(&mut env, doc, data, constants);
    buffs::apply_buffs(&mut env, doc, tree_data, data, constants);
    buffs::apply_extra_auras(&mut env);
    if offence::main_skill_is_totem(&env, doc, data, constants) {
        buffs::apply_extra_auras_to_totems(&mut env);
    }
    let (skill_mods, skill_cfg) = offence::main_skill_mods(&env, doc, data, constants);
    // The enemy modifiers include the exposure that the buff effects read (`CalcPerform.lua:3457`).
    config::apply_enemy_modifiers(&mut env);
    config::apply_buff_effects(&mut env, &skill_mods, &skill_cfg);
    tree::apply_pending_keystones(&mut env, tree_data);
    let mut out = CalcOutput::default();
    for (name, limit) in &env.minion_limits {
        out.set(name, *limit);
    }
    offence::apply_main_skill_hit_conditions(&mut env, doc, data, constants, &mut out);
    env.warcries = offence::warcries(&env, doc, data, constants);
    config::calculate_charges(&mut env, &mut out, false);
    defence::calculate(
        &mut env,
        doc,
        data,
        constants,
        &mut out,
        breakdown.as_deref_mut(),
    );
    config::calculate_charges(&mut env, &mut out, true);
    skill::minions::add_companion_life(&mut env, doc, data, constants);
    ehp::calculate_recovery(&env, &mut out);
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
    Performed {
        doc: changed,
        env,
        output: out,
    }
}

/// Copies mana regeneration modifiers before buffs are applied (`CalcPerform.lua:2026`). Flask
/// buffs come first (`:1858`).
fn apply_mana_regen_to_rage(env: &mut setup::Env) {
    let cfg = EvalConfig::default();
    if !env.db.flag(&["ManaRegenAppliesToRageRegen"], &cfg) {
        return;
    }
    let mods = env.db.tabulate(Some(ModType::Inc), &["ManaRegen"], &cfg);
    for entry in mods {
        let mut modifier = entry.source_mod;
        "RageRegen".clone_into(&mut modifier.name);
        env.db.add_mod(modifier);
    }
}

#[cfg(test)]
mod tests {
    use super::setup;
    use pob_core::build_xml::BuildDocument;
    use pob_core::mod_db::{EvalConfig, ModStore, ModType, ModValue};
    use pob_data_gen::constants::Poe2Constants;
    use pob_data_gen::game_data::GameDataBundle;
    use pob_data_gen::tree::PassiveTreeData;

    fn constants() -> Result<Poe2Constants, String> {
        pob_fixtures::poe2_constants().map_err(|e| e.to_string())
    }

    /// Game data without gems, bases, or skills.
    fn empty_data() -> Result<GameDataBundle, String> {
        game_data(r#"{"game":"poe2","upstream_commit":"t"}"#)
    }

    /// Game data with the tables of `json`.
    fn game_data(json: &str) -> Result<GameDataBundle, String> {
        let tables = serde_json::from_str(json).map_err(|e| e.to_string())?;
        serde_json::from_value(pob_fixtures::complete_game_data(tables)).map_err(|e| e.to_string())
    }

    /// Tree with a Ranger start node (id 5) and, for each stat line, a node with id 6 + index.
    fn ranger_tree(node_stats: &[&str]) -> Result<PassiveTreeData, String> {
        let mut nodes = vec![
            serde_json::json!({ "mastery_effect_ids": [], "id": 5, "name": "Start", "kind": "normal",
            "stats": [], "in_edges": [], "out_edges": [], "grant_passive_points": 0 }),
        ];
        for (index, stat) in node_stats.iter().enumerate() {
            nodes.push(
                serde_json::json!({ "mastery_effect_ids": [], "id": 6 + index, "name": "Node", "kind": "notable",
                "stats": [stat], "in_edges": [], "out_edges": [], "grant_passive_points": 0 }),
            );
        }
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
            r#"{"mastery_effects": {}, "game":"poe2","tree_version":"0_5","upstream_commit":"t","groups":[],"nodes":[{"mastery_effect_ids": [], "id":1,"name":"R","kind":"normal","stats":[],"in_edges":[],"out_edges":[],"grant_passive_points":0},{"mastery_effect_ids": [], "id":10,"name":"Jewel Socket","kind":"jewel_socket","stats":[],"in_edges":[],"out_edges":[],"grant_passive_points":0}],"classes":[{"id":7,"name":"Sorceress","start_node":1,"ascendancies":[],"base_str":7,"base_dex":7,"base_int":15}]}"#,
        )
        .map_err(|e| e.to_string())?;
        let data: GameDataBundle = empty_data()?;
        let xml = "<PathOfBuilding2><Build level=\"1\" className=\"Sorceress\" mainSocketGroup=\"1\"/>\
            <Tree activeSpec=\"1\"><Spec classId=\"7\" nodes=\"10\"><Sockets><Socket nodeId=\"10\" itemId=\"1\"/></Sockets></Spec></Tree>\
            <Items activeItemSet=\"1\"><Item id=\"1\">Rarity: UNIQUE\nGrand Spectrum\nRuby</Item><ItemSet id=\"1\"/></Items>\
            <Skills></Skills><Config activeConfigSet=\"1\"><ConfigSet id=\"1\"></ConfigSet></Config></PathOfBuilding2>";
        let doc = BuildDocument::parse(xml).map_err(|e| e.to_string())?;
        let env = setup::build_env(&doc, &tree, &data, &constants()?);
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
        let mut env = setup::build_env(&doc, &tree, &data, &constants()?);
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
            let result = super::calculate_build(&doc, &tree, &data, &constants()?);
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
        super::buffs::apply_buffs(&mut env, &doc, &tree, &data, &constants()?);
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
    #[test]
    fn shapeshift_form_sets_condition_and_form_mods() -> Result<(), String> {
        let tree = ranger_tree(&["10% increased Armour while Shapeshifted"])?;
        let data: GameDataBundle = empty_data()?;
        let xml = "<PathOfBuilding2><Build level=\"1\" className=\"Ranger\" mainSocketGroup=\"1\"/>\
            <Tree activeSpec=\"1\"><Spec classId=\"2\" nodes=\"6\"/></Tree></PathOfBuilding2>";
        let doc = BuildDocument::parse(xml).map_err(|e| e.to_string())?;
        let mut env = setup::build_env(&doc, &tree, &data, &constants()?);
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
        let mut env = setup::build_env(&doc, &tree, &data, &constants()?);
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
            <Gem nameSpec=\"Support\" skillId=\"Support\" quality=\"10\" enabled=\"true\"/></Skill></Skills></PathOfBuilding2>";
        let doc = BuildDocument::parse(xml).map_err(|e| e.to_string())?;
        let parse = |line: &str| crate::mod_parser::parse_mod(line).mods;
        assert_eq!(parse("+2% to Quality of all Skills").len(), 1);
        assert_eq!(
            parse("-2% to Quality of all Skills")[0].value,
            ModValue::Number(-2.0)
        );
        assert!(super::skill::with_global_quality(&doc, 0.0).is_none());
        let boosted = super::skill::with_global_quality(&doc, 6.0)
            .ok_or_else(|| "expected a boosted document".to_owned())?;
        let qualities: Vec<_> = boosted.skill_sets[0].groups[0]
            .gems
            .iter()
            .map(|gem| gem.quality)
            .collect();
        assert_eq!(qualities, [Some(16), Some(16)]);
        let lowered = super::skill::with_global_quality(&doc, -12.0)
            .ok_or_else(|| "expected a lowered document".to_owned())?;
        assert_eq!(lowered.skill_sets[0].groups[0].gems[0].quality, Some(0));
        Ok(())
    }
}
