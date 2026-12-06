//! Minions that active skills summon (`CalcActiveSkill.lua:955-1010` and `CalcPerform.lua`
//! `initMinionModDB`).

use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType, ModValue};
use pob_data_gen::constants::GameConstantsBundle;
use pob_data_gen::game_data::{GameDataBundle, MinionDef};

use super::super::offence::skill_setup_and_level;
use super::super::setup::Env;
use super::{SkillSetup, active_groups, group_active_skills, skill_type_id};

/// Level of the minions that a skill of level `skill_level` summons, between 1 and 100.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "The minion level is a small positive whole number."
)]
pub(in crate::calc) fn minion_level(
    setup: &SkillSetup,
    skill_level: u32,
    constants: &GameConstantsBundle,
) -> u32 {
    let level = setup
        .data
        .get("minionLevel")
        .copied()
        .or_else(|| constants.monster_stat_at_level("minionLevelTable", skill_level));
    level.unwrap_or(1.0).clamp(1.0, 100.0) as u32
}

/// Decodes one `MinionModifier` list entry of the player into the modifier it gives.
fn list_entry_mod(value: &ModValue) -> Option<Mod> {
    let ModValue::ListEntry(outer) = value else {
        return None;
    };
    let inner = match outer.get("mod")? {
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

/// Modifiers that the player and the skill give to the minions of the skill
/// (`addMinionModifiers`).
pub(in crate::calc) fn minion_modifiers(env: &Env, setup: &SkillSetup) -> Vec<Mod> {
    let cfg = EvalConfig {
        skill_types: setup.types.iter().map(|t| skill_type_id(t)).collect(),
        ..EvalConfig::default()
    };
    let player = env
        .db
        .tabulate(Some(ModType::List), &["MinionModifier"], &cfg);
    player
        .iter()
        .filter_map(|entry| list_entry_mod(&entry.value))
        .chain(setup.minion_mods.iter().cloned())
        .collect()
}

/// Maximum life of one minion (`initMinionModDB` and `calcs.doActorLifeManaSpirit`).
pub(in crate::calc) fn minion_life(
    minion: &MinionDef,
    level: u32,
    mods: &[Mod],
    constants: &GameConstantsBundle,
) -> f64 {
    let table = constants
        .monster_stat_at_level("monsterAllyLifeTable", level)
        .unwrap_or(0.0);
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
    constants: Option<&GameConstantsBundle>,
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
    let Some(constants) = constants else {
        return;
    };
    let mut total = 0.0;
    for group in active_groups(doc) {
        for entry in group_active_skills(group, data) {
            let Some(minion) = entry
                .skill
                .minion_list
                .first()
                .and_then(|id| data.minions.get(id))
            else {
                continue;
            };
            let (setup, level) =
                skill_setup_and_level(env, &entry, group.slot.as_deref(), data, Some(constants));
            if !setup.types.contains("Companion") || setup.types.contains("MinionsAreUndamagable") {
                continue;
            }
            let mods = minion_modifiers(env, &setup);
            let level = minion_level(&setup, level, constants);
            total += minion_life(minion, level, &mods, constants);
        }
    }
    env.db
        .add_mod(Mod::number("TotalCompanionLife", ModType::Base, total).with_source("Companions"));
}
