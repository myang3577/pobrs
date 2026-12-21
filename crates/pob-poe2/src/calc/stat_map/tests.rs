//! Tests of the modifiers that skill stats give.

use std::collections::{BTreeMap, BTreeSet};

use pob_core::mod_db::ModValue;
use pob_data_gen::game_data::StatSetDef;
use serde_json::json;

use super::{Sink, merge_base_mods, merge_stats};
use crate::calc::skill::SkillSetup;

/// A stat set with the stat `support_deceleration_projectile_damage_+%_final` and a base
/// modifier. Upstream writes the stat as `mod("Damage", "MORE", ModFlag.Projectile)`, so its
/// template has the number 1024.
fn stat_set() -> Result<StatSetDef, serde_json::Error> {
    let template = json!({ "name": "Damage", "mod_type": "MORE", "value": 1024, "flags": 0,
        "keyword_flags": 0, "tags": [] });
    serde_json::from_value(json!({
        "label": null, "base_effectiveness": null, "incremental_effectiveness": null,
        "base_flags": [], "stat_keys": [], "constant_stats": [], "levels": [],
        "stat_map": { "support_deceleration_projectile_damage_+%_final": {
            "mods": [template], "groups": [], "div": null, "mult": null, "value": null,
            "base": null, "skill_flag": null } },
        "base_mods": [template]
    }))
}

fn sink<'a>(types: &'a BTreeSet<String>, setup: &'a mut SkillSetup) -> Sink<'a> {
    Sink {
        owner_name: "Heavy Projectiles I",
        source: "Skill:SupportProjectileDecelerationPlayer",
        types,
        collect_globals: true,
        only_globals: false,
        is_active_skill: false,
        selected_globals: BTreeSet::new(),
        setup,
    }
}

#[test]
fn the_value_of_a_stat_replaces_the_number_of_its_template() -> Result<(), String> {
    let set = stat_set().map_err(|e| e.to_string())?;
    let constants = pob_fixtures::poe2_constants_with(json!({})).map_err(|e| e.to_string())?;
    let stats = BTreeMap::from([(
        "support_deceleration_projectile_damage_+%_final".to_owned(),
        10.0,
    )]);
    let types = BTreeSet::new();
    let mut setup = SkillSetup::default();
    merge_stats(&set, &stats, &constants, &mut sink(&types, &mut setup));
    let values: Vec<&ModValue> = setup.mods.iter().map(|m| &m.value).collect();
    assert_eq!(values, [&ModValue::Number(10.0)]);
    Ok(())
}

#[test]
fn a_base_modifier_keeps_the_number_of_its_template() -> Result<(), String> {
    let set = stat_set().map_err(|e| e.to_string())?;
    let types = BTreeSet::new();
    let mut setup = SkillSetup::default();
    merge_base_mods(&set, &mut sink(&types, &mut setup));
    let values: Vec<&ModValue> = setup.mods.iter().map(|m| &m.value).collect();
    assert_eq!(values, [&ModValue::Number(1024.0)]);
    Ok(())
}

/// A stat mapping with one modifier `name` and the skill flag `flag`.
fn mapping(name: &str, flag: Option<&str>, ailment: Option<&str>) -> serde_json::Value {
    json!({ "mods": [{ "name": name, "mod_type": "BASE", "value": null, "flags": 0,
        "keyword_flags": 0, "tags": [] }], "groups": [], "div": null, "mult": null,
        "value": null, "base": null, "skill_flag": flag, "fake_hit_ailment": ailment })
}

/// What an active skill gets from the stat `gas_cloud` when the shared map has `shared` and the
/// stat set map has `own`.
fn active_skill_stat(
    shared: &serde_json::Value,
    own: &serde_json::Value,
) -> Result<SkillSetup, String> {
    let mut set = stat_set().map_err(|e| e.to_string())?;
    set.stat_map =
        serde_json::from_value(json!({ "gas_cloud": own })).map_err(|e| e.to_string())?;
    let constants =
        pob_fixtures::poe2_constants_with(json!({ "skill_stat_map": { "gas_cloud": shared } }))
            .map_err(|e| e.to_string())?;
    let stats = BTreeMap::from([("gas_cloud".to_owned(), 1.0)]);
    let types = BTreeSet::new();
    let mut setup = SkillSetup::default();
    let mut sink = sink(&types, &mut setup);
    sink.is_active_skill = true;
    merge_stats(&set, &stats, &constants, &mut sink);
    Ok(setup)
}

/// Decompose maps a stat of the shared map in its stat set. Its modifiers come from the stat set,
/// and its skill flags from the shared map (`CalcActiveSkill.lua:603-612`).
#[test]
fn a_stat_set_map_keeps_the_skill_flags_of_the_shared_map() -> Result<(), String> {
    let setup = active_skill_stat(
        &mapping("Damage", Some("gasCloudPoison"), Some("Poison")),
        &mapping("PoisonChance", None, None),
    )?;
    let names: Vec<&str> = setup.mods.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["PoisonChance"]);
    let flags: Vec<&str> = setup.skill_flags.iter().map(String::as_str).collect();
    assert_eq!(flags, ["fakeHit", "gasCloudPoison"]);
    assert_eq!(
        setup.text_data.get("fakeHitAilment").map(String::as_str),
        Some("Poison")
    );
    Ok(())
}

/// Upstream reads skill flags from the empty map of the granted effect, which falls back to the
/// shared map, so the stat set map gives none.
#[test]
fn a_stat_set_map_gives_no_skill_flags() -> Result<(), String> {
    let setup = active_skill_stat(
        &mapping("Damage", None, None),
        &mapping("PoisonChance", Some("gasCloudPoison"), Some("Poison")),
    )?;
    assert!(setup.skill_flags.is_empty());
    assert!(setup.text_data.is_empty());
    Ok(())
}
