//! The boxes that the end of `calcs.perform` exports: the curse limit, the extra auras, the
//! stats of the player, and the conditions and modifiers of the enemy (`CalcPerform.lua:3094`,
//! `3260-3277`, and `3595-3700`).

use std::collections::{BTreeMap, BTreeSet};

use pob_core::build_xml::{PartyExports, lua_tostring};
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModTag, ModType, ModValue};

use super::Exported;
use super::lines::ExportMod;
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;
use crate::calc::skill::minions::list_entry_mod;

const DAMAGE_TYPES: [&str; 5] = ["Physical", "Lightning", "Cold", "Fire", "Chaos"];

/// Sets `party_exports` of `out` from the buffs that the skills of `env` exported and the end of
/// the calculation.
pub(in crate::calc) fn finish(env: &mut Env<'_>, out: &mut CalcOutput) {
    let Some(skills) = env.party_exports.take() else {
        return;
    };
    let mut player_mods = link_stats(env, out, &skills.links);
    let mut exports = skills.into_party_exports();
    exports.curse_limit = curse_limit(env, out);
    let extra = extra_auras(env);
    player_mods.extend(own_stats(env, out, &extra));
    exports.extra_auras = extra
        .iter()
        .map(|m| ExportMod::typed(m.clone()).line())
        .collect();
    exports.player_mods = player_mods;
    enemy(&env.enemy_db, &mut exports);
    out.party_exports = Some(exports);
}

fn number(out: &CalcOutput, name: &str) -> String {
    lua_tostring(out.number(name).unwrap_or(0.0))
}

/// `output.EnemyCurseLimit + output.EnemyMarkLimit`.
fn curse_limit(env: &Env<'_>, out: &CalcOutput) -> f64 {
    let cfg = EvalConfig::default();
    let curses = if env.db.flag(&["CurseLimitIsMaximumPowerCharges"], &cfg) {
        out.number("PowerChargesMax").unwrap_or(0.0)
    } else {
        env.db.sum(ModType::Base, &["EnemyCurseLimit"], &cfg)
    };
    curses + env.db.sum(ModType::Base, &["EnemyMarkLimit"], &cfg)
}

/// The modifiers of the `ExtraAura` lists of the player, unless its auras cannot affect allies.
fn extra_auras(env: &Env<'_>) -> Vec<Mod> {
    let cfg = EvalConfig::default();
    if env.db.flag(&["SelfAurasCannotAffectAllies"], &cfg) {
        return Vec::new();
    }
    let db = env.with_enemy();
    db.tabulate(Some(ModType::List), &["ExtraAura"], &cfg)
        .into_iter()
        .filter_map(|entry| list_entry_mod(&db, entry.source_mod, &cfg, ""))
        .collect()
}

/// The stats of the player that party members share (`PlayerMods`).
fn own_stats(env: &Env<'_>, out: &CalcOutput, extra: &[Mod]) -> BTreeSet<String> {
    let cfg = EvalConfig::default();
    let mut lines = BTreeSet::new();
    for kind in DAMAGE_TYPES {
        let flag = format!("Enemy{kind}ResistEqualToYours");
        let resist = format!("{kind}Resist");
        if env.db.flag(&[flag.as_str()], &cfg) && out.number(&resist).is_some() {
            lines.insert(flag);
            lines.insert(format!("{resist}={}", number(out, &resist)));
        }
    }
    let charges = "PartyMemberMaximumEnduranceChargesEqualToYours";
    if env.db.flag(&[charges], &cfg) && out.number("EnduranceChargesMax").is_some() {
        lines.insert(charges.to_owned());
        let max = number(out, "EnduranceChargesMax");
        lines.insert(format!("EnduranceChargesMax={max}"));
    }
    let speed = out.number("MovementSpeedMod").unwrap_or(0.0) * 100.0;
    lines.insert(format!(
        "MovementSpeedMod|percent|max={}",
        lua_tostring(speed)
    ));
    if extra.iter().any(|m| m.name == "YourFortifyEqualToParent") {
        lines.insert("PartyMemberFortifyEqualToYours".to_owned());
        let stacks = number(out, "FortificationStacks");
        lines.insert(format!("FortificationStacks={stacks}"));
    }
    lines
}

/// The stats of the player that the links read from the party member.
fn link_stats(
    env: &Env<'_>,
    out: &CalcOutput,
    links: &BTreeMap<String, Exported>,
) -> BTreeSet<String> {
    let mut stats = BTreeSet::new();
    for (name, link) in links {
        if name == "Flame Link" {
            stats.insert(format!("Life={}", number(out, "Life")));
        }
        for m in &link.mods {
            let stat = match m.m.name.as_str() {
                "MaximumBlockAttackChanceIsEqualToParent" => "BlockChanceMax",
                "BlockAttackChanceIsEqualToParent" => "BlockChance",
                "TakenFromParentESBeforeYou" => "EnergyShieldRecoveryCap",
                "MainHandCritIsEqualToParent" => {
                    let crit = out
                        .number("MainHand.CritChance")
                        .or_else(|| env.gear.weapon.as_ref().map(|weapon| weapon.crit_chance));
                    if let Some(crit) = crit {
                        stats.insert(format!("MainHand.CritChance={}", lua_tostring(crit)));
                    }
                    continue;
                }
                _ => continue,
            };
            stats.insert(format!("{stat}={}", number(out, stat)));
        }
    }
    stats
}

/// Whether the name of an enemy modifier is one that exports.
fn exports_mod(name: &str) -> bool {
    (name.contains("Resist") && !name.contains("Totem") && !name.contains("Max"))
        || name.contains("Damage")
        || name.contains("ActionSpeed")
        || name.contains("SelfCrit")
        || (name.contains("Multiplier") && !name.contains("Max") && !name.contains("Impale"))
}

/// Whether the enemy has a modifier of the name whose first value is true.
fn first_true(db: &ModDB<'_>, name: &str) -> bool {
    let mut first = None;
    db.visit_mods(name, &mut |m| {
        first.get_or_insert_with(|| m.value.clone());
    });
    first.is_some_and(|value| value.is_truthy())
}

/// Whether an enemy modifier exports: not from the config, the base, or the party, not of a
/// curse or an aura debuff, and with its first condition or multiplier on the enemy.
fn keeps(db: &ModDB<'_>, m: &Mod) -> bool {
    let source = m.source.as_deref().unwrap_or_default();
    if matches!(m.value, ModValue::Number(n) if n == 0.0)
        || matches!(source, "EnemyConfig" | "Base")
        || source.contains("Delirious")
        || source.starts_with("Party")
    {
        return false;
    }
    let of_curse = m.tags.iter().any(|tag| {
        matches!(tag, ModTag::GlobalEffect { effect_type, .. }
            if effect_type == "Curse" || effect_type == "AuraDebuff")
    });
    if of_curse {
        return false;
    }
    match m.tags.first() {
        Some(ModTag::Condition { var, .. }) => first_true(db, &format!("Condition:{var}")),
        Some(ModTag::ConditionList { var_list, .. }) => var_list
            .first()
            .is_some_and(|var| first_true(db, &format!("Condition:{var}"))),
        Some(ModTag::Multiplier(tag)) => first_true(db, &format!("Multiplier:{}", tag.var)),
        _ => true,
    }
}

/// The conditions and the modifiers of the enemy.
fn enemy(db: &ModDB<'_>, exports: &mut PartyExports) {
    let mut names: Vec<&str> = db.mods().map(|m| m.name.as_str()).collect();
    names.sort_unstable();
    names.dedup();
    for name in names {
        if name.contains("Condition") && !name.contains("Party") {
            exports.enemy_conditions.insert(name.to_owned());
            continue;
        }
        if !exports_mod(name) {
            continue;
        }
        let mut lines = Vec::new();
        db.visit_mods(name, &mut |m| {
            if keeps(db, m) {
                lines.push(ExportMod::typed(m.clone()).line());
            }
        });
        if !lines.is_empty() {
            exports.enemy_mods.insert(name.to_owned(), lines);
        }
    }
}
