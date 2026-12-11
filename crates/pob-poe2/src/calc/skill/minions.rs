//! Minions that active skills summon (`CalcActiveSkill.lua:955-1010` and `CalcPerform.lua`
//! `initMinionModDB`).

use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType, ModValue};
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::{GameDataBundle, MinionDef};

use super::super::offence::skill_setup_and_level;
use super::super::setup::Env;
use super::super::stat_map;
use super::{SkillSetup, enabled_groups, group_active_skills, skill_type_id};

/// Fixed innate modifiers of `minion` (`Data/Minions.lua`, `CalcPerform.lua:1094-1096`).
pub(in crate::calc) fn innate_mods(minion: &MinionDef) -> Vec<Mod> {
    stat_map::convert_static_mods(&minion.mod_list, "Minion")
}

/// Level of the minions that a skill of level `skill_level` summons, between 1 and 100.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "The minion level is a small positive whole number."
)]
pub(in crate::calc) fn minion_level(
    setup: &SkillSetup,
    skill_level: u32,
    constants: &Poe2Constants,
) -> u32 {
    let level = setup
        .data
        .get("minionLevel")
        .copied()
        .unwrap_or_else(|| constants.monster_tables.minion_level.at_level(skill_level));
    level.clamp(1.0, 100.0) as u32
}

/// Extracts the modifier a player list entry gives to the minion and applies outer tags
/// to its value (`ModStore.lua:490-707`).
pub(in crate::calc) fn list_entry_mod(
    db: &dyn ModStore,
    mut entry: Mod,
    cfg: &EvalConfig,
    minion_id: &str,
) -> Option<Mod> {
    let ModValue::ListEntry(outer) = &entry.value else {
        return None;
    };
    if let Some(ModValue::Text(wanted)) = outer.get("type")
        && wanted != minion_id
    {
        return None;
    }
    let mut inner = decode_list_mod(outer.get("mod")?)?;
    if !entry.tags.is_empty() {
        entry.value = inner.value;
        inner.value = db.eval_mod(&entry, cfg)?;
    }
    Some(inner)
}

/// The modifiers in the list entries `name` of the player, such as `EnemyModifier`. Entries that
/// only affect allies are left out.
pub(in crate::calc) fn listed_mods(env: &Env, name: &str) -> Vec<Mod> {
    inner_mods(env, name, |entry| !only_affects_allies(entry))
}

/// Returns the modifiers inside the list modifiers of the player that `keeps` accepts.
pub(in crate::calc) fn inner_mods(env: &Env, name: &str, keeps: impl Fn(&Mod) -> bool) -> Vec<Mod> {
    let cfg = EvalConfig::default();
    let db = env.with_enemy();
    db.tabulate(Some(ModType::List), &[name], &cfg)
        .into_iter()
        .filter(|entry| keeps(&entry.source_mod))
        .filter_map(|entry| {
            let source = entry.source_mod.source.clone();
            let mut inner = list_entry_mod(&db, entry.source_mod, &cfg, "")?;
            inner.source = inner.source.or(source);
            Some(inner)
        })
        .collect()
}

fn only_affects_allies(entry: &Mod) -> bool {
    matches!(&entry.value, ModValue::ListEntry(fields)
        if fields.get("onlyAllies") == Some(&ModValue::Bool(true)))
}

fn decode_list_mod(value: &ModValue) -> Option<Mod> {
    let inner = match value {
        ModValue::Text(json) => return serde_json::from_str(json).ok(),
        ModValue::ListEntry(inner) => inner,
        _ => return None,
    };
    let text = |key: &str| match inner.get(key) {
        Some(ModValue::Text(t)) => Some(t.as_str()),
        _ => None,
    };
    let kind = ModType::from_pob_name(text("type")?)?;
    let value = inner.get("value")?.clone();
    let mut m = Mod::new(text("name")?, kind, value);
    if let Some(source) = text("source") {
        m = m.with_source(source);
    }
    Some(m)
}

/// Modifiers that the player and the skill give to the minion `minion_id` of the skill
/// (`addMinionModifiers`).
pub(in crate::calc) fn minion_modifiers(
    env: &Env,
    minion_id: &str,
    setup: &SkillSetup,
) -> Vec<Mod> {
    let cfg = EvalConfig {
        skill_types: setup.types.iter().map(|t| skill_type_id(t)).collect(),
        ..EvalConfig::default()
    };
    let mut db = env.with_enemy();
    db.add_list(&setup.mods);
    db.add_list(&setup.minion_mods);
    db.tabulate(Some(ModType::List), &["MinionModifier"], &cfg)
        .into_iter()
        .filter_map(|entry| list_entry_mod(&db, entry.source_mod, &cfg, minion_id))
        .collect()
}

/// Maximum life of one minion (`initMinionModDB` and `calcs.doActorLifeManaSpirit`).
pub(in crate::calc) fn minion_life(
    minion: &MinionDef,
    level: u32,
    mods: &[Mod],
    constants: &Poe2Constants,
) -> f64 {
    let table = constants.monster_tables.ally_life.at_level(level);
    let mut db = ModDB::new();
    db.add_mod(
        Mod::number("Life", ModType::Base, (table * minion.life).floor()).with_source("Base"),
    );
    if let Some(share) = minion.energy_shield {
        db.add_mod(Mod::number(
            "LifeConvertToEnergyShield",
            ModType::Base,
            share * 100.0,
        ));
    }
    db.add_list(&innate_mods(minion));
    db.add_list(mods);
    let cfg = EvalConfig::default();
    if let Some(ModValue::Number(value)) = db.override_val(&["Life"], &cfg) {
        return value;
    }
    let base = db.sum(ModType::Base, &["Life"], &cfg);
    let extra = db.sum(ModType::Base, &["ExtraLife"], &cfg);
    let total = db.sum(ModType::Base, &["LifeTotal"], &cfg);
    let inc = db.sum(ModType::Inc, &["Life"], &cfg);
    let more = db.more(&["Life"], &cfg);
    let conv = db
        .sum(
            ModType::Base,
            &[
                "LifeConvertToEnergyShield",
                "LifeConvertToArmour",
                "LifeConvertToEvasion",
            ],
            &cfg,
        )
        .min(100.0);
    ((base * (1.0 - conv / 100.0) + extra) * (1.0 + inc / 100.0) * more + total)
        .round()
        .max(1.0)
}

/// Adds `TotalCompanionLife`: the life of the damageable companions, which take a part of the
/// hits before the player (`CalcPerform.lua:3391-3438`).
pub(in crate::calc) fn add_companion_life(
    env: &mut Env,
    doc: &BuildDocument,
    data: &GameDataBundle,
    constants: &Poe2Constants,
) {
    let cfg = EvalConfig::default();
    let names = [
        "TakenFromCompanionBeforeYou",
        "TakenFromCompanionBeforeYouFromDeflected",
    ];
    if !env.db.has_mod(ModType::Base, &names, &cfg)
        || env.db.override_val(&["TotalCompanionLife"], &cfg).is_some()
    {
        return;
    }
    let mut total = 0.0;
    for group in enabled_groups(doc) {
        let env = env.of_group(doc, group);
        for entry in group_active_skills(group, data) {
            let Some(minion_id) = entry.skill.minion_list.first() else {
                continue;
            };
            let Some(minion) = data.minions.get(minion_id) else {
                continue;
            };
            let (setup, level) =
                skill_setup_and_level(env, &entry, group.slot.as_deref(), data, constants);
            if !setup.types.contains("Companion") || setup.types.contains("MinionsAreUndamagable") {
                continue;
            }
            let mods = minion_modifiers(env, minion_id, &setup);
            let level = minion_level(&setup, level, constants);
            total += minion_life(minion, level, &mods, constants);
        }
    }
    env.db
        .add_mod(Mod::number("TotalCompanionLife", ModType::Base, total).with_source("Companions"));
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use pob_core::mod_db::{Mod, ModStore, ModType, ModValue};
    use pob_data_gen::game_data::MinionDef;
    use serde_json::json;

    use super::{minion_life, minion_modifiers};
    use crate::calc::setup::Env;
    use crate::calc::skill::SkillSetup;

    #[test]
    fn minion_life_applies_innate_mod_list() -> Result<(), String> {
        let constants = pob_fixtures::poe2_constants_with(json!({
            "monster_tables": { "monsterAllyLifeTable": [500.0] }
        }))
        .map_err(|e| e.to_string())?;
        let minion: MinionDef = serde_json::from_value(json!({
            "fire_resist": 0, "cold_resist": 0, "lightning_resist": 0, "chaos_resist": 0, "damage_spread": 0, "base_damage_ignores_attack_speed": false, "hostile": false, "skill_list": [],
            "name": "Living Lightning",
            "life": 1.0,
            "damage": 1.0,
            "attack_time": 1.0,
            "mod_list": [
                {"name": "Life", "mod_type": "OVERRIDE", "value": 1.0, "flags": 0, "keyword_flags": 0, "tags": []}
            ]
        }))
        .map_err(|e| e.to_string())?;
        assert_eq!(minion_life(&minion, 1, &[], &constants), 1.0);
        Ok(())
    }

    #[test]
    fn minion_modifiers_filters_entries_by_minion_type() -> Result<(), String> {
        let constants = pob_fixtures::poe2_constants().map_err(|e| e.to_string())?;
        let mut env = Env::new(&constants);
        let make_entry =
            |name: &str, value: f64, minion_type: Option<&str>| -> Result<Mod, String> {
                let json = serde_json::to_string(&Mod::number(name, ModType::Inc, value))
                    .map_err(|e| e.to_string())?;
                let mut map = BTreeMap::from([("mod".to_owned(), ModValue::Text(json))]);
                if let Some(kind) = minion_type {
                    map.insert("type".to_owned(), ModValue::Text(kind.to_owned()));
                }
                Ok(Mod::new(
                    "MinionModifier",
                    ModType::List,
                    ModValue::ListEntry(map),
                ))
            };
        env.db
            .add_mod(make_entry("Life", 20.0, Some("RaisedSkeleton"))?);
        env.db.add_mod(make_entry("Damage", 15.0, None)?);
        let setup = SkillSetup::default();

        let skeleton_names: Vec<String> = minion_modifiers(&env, "RaisedSkeleton", &setup)
            .into_iter()
            .map(|m| m.name)
            .collect();
        assert_eq!(skeleton_names, vec!["Life", "Damage"]);

        let wolf_names: Vec<String> = minion_modifiers(&env, "TestWolf", &setup)
            .into_iter()
            .map(|m| m.name)
            .collect();
        assert_eq!(wolf_names, vec!["Damage"]);
        Ok(())
    }
}
