//! The exports that read the results of the calculation: the curse limit, the extra auras, the
//! enemy, and the stats of the player (`CalcPerform.lua:3316, 3522-3535, 3927-4040`).

use pob_core::build_xml::{PartyExports, lua_tostring};
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModTag, ModValue};

use super::lines::plain_line;
use super::list_mods;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

const DAMAGE_TYPES: [&str; 5] = ["Physical", "Lightning", "Cold", "Fire", "Chaos"];

/// Completes `exports` with the results of the calculation of `env`.
pub(in crate::calc) fn finish(
    env: &Env<'_>,
    out: &Poe1CalcOutput,
    mut exports: PartyExports,
) -> PartyExports {
    exports.curse_limit = out.stat("EnemyCurseLimit");
    add_extra_auras(env, &mut exports);
    add_enemy(&env.enemy_db, &mut exports);
    add_player_mods(env, out, &mut exports);
    stack_mine_auras(&mut exports);
    add_link_stats(env, out, &mut exports);
    let mut sources = super::sources::skill_sources(env);
    sources.extend(env.tree_sources.clone());
    super::sources::rewrite(&mut exports, &sources);
    exports
}

fn global(db: &dyn ModStore, name: &str) -> bool {
    db.flag(&[name], &EvalConfig::default())
}

/// `extraAura`: the auras that the modifiers of the build give (`CalcPerform.lua:3522-3535`).
fn add_extra_auras(env: &Env<'_>, exports: &mut PartyExports) {
    if global(&env.db, "SelfAurasCannotAffectAllies") {
        return;
    }
    for m in list_mods(&env.db, &EvalConfig::default(), "ExtraAura") {
        exports.extra_auras.push(plain_line(&m));
    }
}

/// The fields of a modifier line: `value|source|name|type|flags|keywordFlags|tags`.
fn mod_name(line: &str) -> &str {
    line.split('|').nth(2).unwrap_or_default()
}

/// Whether the enemy has the modifier `Condition:<var>` with a true first value.
fn has_condition_mod(db: &ModDB<'_>, var: &str) -> bool {
    let mut first = None;
    db.visit_mods(&format!("Condition:{var}"), &mut |m| {
        first.get_or_insert_with(|| m.value.clone());
    });
    first.is_some_and(|value| value.is_truthy())
}

fn has_multiplier_mod(db: &ModDB<'_>, var: &str) -> bool {
    let mut first = None;
    db.visit_mods(&format!("Multiplier:{var}"), &mut |m| {
        first.get_or_insert_with(|| m.value.clone());
    });
    first.is_some_and(|value| value.is_truthy())
}

/// Whether the enemy modifier `name` can be exported (`CalcPerform.lua:3932`).
fn exported_name(name: &str) -> bool {
    (name.contains("Resist") && !name.contains("Totem") && !name.contains("Max"))
        || name.contains("Damage")
        || name.contains("ActionSpeed")
        || name.contains("SelfCrit")
        || (name.contains("Multiplier") && !name.contains("Max") && !name.contains("Impale"))
}

/// Whether an enemy modifier is exported: not from the party, the config, or the base of the
/// enemy, not a curse or an aura debuff, and with its first condition or multiplier on the
/// enemy (`CalcPerform.lua:3933-3943`).
fn exported_mod(db: &ModDB<'_>, m: &Mod) -> bool {
    let source = m.source.as_deref().unwrap_or_default();
    if matches!(m.value, ModValue::Number(n) if n == 0.0)
        || matches!(source, "EnemyConfig" | "Base")
        || source.contains("Delirious")
        || source.starts_with("Party")
    {
        return false;
    }
    let curse_or_debuff = m.tags.iter().any(|tag| {
        matches!(tag, ModTag::GlobalEffect { effect_type, .. }
            if effect_type == "Curse" || effect_type == "AuraDebuff")
    });
    if curse_or_debuff {
        return false;
    }
    match m.tags.first() {
        Some(ModTag::Condition { var, .. }) => has_condition_mod(db, var),
        Some(ModTag::ConditionList { var_list, .. }) => var_list
            .first()
            .is_some_and(|var| has_condition_mod(db, var)),
        Some(ModTag::Multiplier(tag)) => has_multiplier_mod(db, &tag.var),
        _ => true,
    }
}

/// Whether upstream keeps the enemy condition `name` in `enemyDB.conditions`, which it does not
/// export, and not as a modifier. `pobrs` keeps both kinds as conditions.
fn kept_as_condition(name: &str) -> bool {
    matches!(
        name,
        "Buffed" | "Combat" | "Effective" | "Cursed" | "Marked" | "NearbyRareOrUniqueEnemy"
    ) || name.starts_with("AffectedBy")
}

fn add_enemy(db: &ModDB<'_>, exports: &mut PartyExports) {
    // Upstream gives every enemy these modifiers (`CalcSetup.lua:88-89, 689`).
    let conditions = &mut exports.enemy_conditions;
    for name in ["AgainstDamageOverTime", "Burning", "Poisoned"] {
        conditions.insert(format!("Condition:{name}"));
    }
    let set = db.state.conditions.iter().filter(|(_, on)| **on);
    for (name, _) in set {
        if !kept_as_condition(name) && !name.contains("Party") {
            conditions.insert(format!("Condition:{name}"));
        }
    }
    for m in db.mods() {
        let name = m.name.as_str();
        if name.contains("Condition") {
            if !name.contains("Party") {
                exports.enemy_conditions.insert(name.to_owned());
            }
        } else if exported_name(name) && exported_mod(db, m) {
            exports
                .enemy_mods
                .entry(name.to_owned())
                .or_default()
                .push(plain_line(m));
        }
    }
}

fn add_player_mods(env: &Env<'_>, out: &Poe1CalcOutput, exports: &mut PartyExports) {
    let mods = &mut exports.player_mods;
    for kind in DAMAGE_TYPES {
        let resist = format!("{kind}Resist");
        if global(&env.db, &format!("Enemy{kind}ResistEqualToYours"))
            && let Some(value) = out.stats.get(&resist)
        {
            mods.insert(format!("Enemy{kind}ResistEqualToYours"));
            mods.insert(format!("{resist}={}", lua_tostring(*value)));
        }
    }
    if global(&env.db, "PartyMemberMaximumEnduranceChargesEqualToYours")
        && let Some(value) = out.stats.get("EnduranceChargesMax")
    {
        mods.insert("PartyMemberMaximumEnduranceChargesEqualToYours".to_owned());
        mods.insert(format!("EnduranceChargesMax={}", lua_tostring(*value)));
    }
    let speed = out.stat("MovementSpeedMod") * 100.0;
    mods.insert(format!(
        "MovementSpeedMod|percent|max={}",
        lua_tostring(speed)
    ));
    if exports
        .extra_auras
        .iter()
        .any(|line| mod_name(line) == "YourFortifyEqualToParent")
    {
        mods.insert("PartyMemberFortifyEqualToYours".to_owned());
        let stacks = out.stat("FortificationStacks");
        mods.insert(format!("FortificationStacks={}", lua_tostring(stacks)));
    }
}

/// A mine aura has the effect of its active mines (`CalcPerform.lua:3983-4020`).
fn stack_mine_auras(exports: &mut PartyExports) {
    let names: Vec<String> = exports
        .auras
        .keys()
        .filter(|name| name.contains("Mine") && !name.contains(" Limit"))
        .cloned()
        .collect();
    for name in names {
        let stack_key = format!("Multiplier:{name}Stack");
        let stacks = exports
            .enemy_mods
            .remove(&stack_key)
            .and_then(|lines| {
                lines
                    .first()
                    .and_then(|line| line.split('|').next()?.parse().ok())
            })
            .unwrap_or(0.0);
        for key in [name.clone(), format!("{name} Limit")] {
            if stacks == 0.0 {
                exports.auras.remove(&key);
            } else if let Some(aura) = exports.auras.get_mut(&key) {
                for line in &mut aura.mods {
                    *line = stacked_line(line, stacks);
                }
            }
        }
    }
}

/// The line of a modifier whose tag has `effectStackVar=ActiveMineCount`, without the field and
/// with the value for `stacks` mines.
pub(super) fn stacked_line(line: &str, stacks: f64) -> String {
    let fields: Vec<&str> = line.splitn(7, '|').collect();
    let [value, rest @ .., tags] = fields.as_slice() else {
        return line.to_owned();
    };
    let field = "effectStackVar=ActiveMineCount";
    let Some(index) = tags
        .split(',')
        .position(|tag| tag.split('/').any(|f| f == field))
    else {
        return line.to_owned();
    };
    let tags: Vec<String> = tags
        .split(',')
        .enumerate()
        .map(|(i, tag)| {
            if i == index {
                tag.split('/')
                    .filter(|f| *f != field)
                    .collect::<Vec<_>>()
                    .join("/")
            } else {
                tag.to_owned()
            }
        })
        .collect();
    let value = value
        .parse::<f64>()
        .map_or_else(|_| (*value).to_owned(), |v| lua_tostring(v * stacks));
    let mut parts = vec![value];
    parts.extend(rest.iter().map(|part| (*part).to_owned()));
    parts.push(tags.join(","));
    parts.join("|")
}

/// The stats of the player that the links of the build read (`CalcPerform.lua:4022-4043`).
fn add_link_stats(env: &Env<'_>, out: &Poe1CalcOutput, exports: &mut PartyExports) {
    let stat = |name: &str| lua_tostring(out.stat(name));
    let mut added = Vec::new();
    for (name, link) in &exports.links {
        if name == "Flame Link" {
            added.push(format!("Life={}", stat("Life")));
        }
        for line in &link.mods {
            match mod_name(line) {
                "MaximumBlockAttackChanceIsEqualToParent" => {
                    added.push(format!("BlockChanceMax={}", stat("BlockChanceMax")));
                }
                "BlockAttackChanceIsEqualToParent" => {
                    added.push(format!("BlockChance={}", stat("BlockChance")));
                }
                "MaximumLifeLeechIsEqualToPartyMember" => {
                    let rate = stat("MaxLifeLeechRatePercent");
                    added.push(format!("MaxLifeLeechRatePercent={rate}"));
                }
                "TakenFromParentESBeforeYou" => {
                    let cap = stat("EnergyShieldRecoveryCap");
                    added.push(format!("EnergyShieldRecoveryCap={cap}"));
                }
                "MainHandCritIsEqualToParent" => {
                    if let Some(crit) = main_hand_crit(env, out) {
                        added.push(format!("MainHand.CritChance={}", lua_tostring(crit)));
                    }
                }
                _ => {}
            }
        }
    }
    exports.player_mods.extend(added);
}

/// The critical strike chance of the main hand. Upstream exports it before the offence, so it
/// reads the weapon.
fn main_hand_crit(env: &Env<'_>, out: &Poe1CalcOutput) -> Option<f64> {
    out.stats
        .get("MainHand.CritChance")
        .copied()
        .or_else(|| crate::calc::offence::skill::main_hand(env).map(|weapon| weapon.crit_chance))
}
