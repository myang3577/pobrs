//! Gem effects: auras, reservation, `SkillStatMap` conversion, and flasks.

use std::collections::BTreeMap;

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModTag, ModType, ModValue};

use crate::calc::modlib::scale_mod_in_place;
use crate::calc::setup::Env;

mod ailment_sources;
pub(super) mod auras;
pub(super) mod curses;
mod debuffs;
pub(super) mod enemy_ailments;
pub(super) mod flasks;
pub(super) mod gems;
mod named;
pub(super) mod reservation;
pub(super) mod skill_types;
pub(super) mod socket_quality;
pub(super) mod stat_map;
mod supports;

/// Returns true when two modifiers target the same stat, type, flags, and tags
/// (`compareModParams`).
pub(in crate::calc) fn same_mod_params(a: &Mod, b: &Mod) -> bool {
    a.name == b.name
        && a.mod_type == b.mod_type
        && a.flags == b.flags
        && a.keyword_flags == b.keyword_flags
        && a.tags == b.tags
}

/// Merges a buff's modifier list into `table` under `key`, keeping the highest numeric value for
/// matching modifiers (`mergeBuff`).
pub(in crate::calc) fn merge_mods(
    table: &mut BTreeMap<String, Vec<Mod>>,
    key: String,
    mods: Vec<Mod>,
) {
    let dest = table.entry(key).or_default();
    for m in mods {
        if m.mod_type != ModType::List
            && let Some(existing) = dest.iter_mut().find(|d| same_mod_params(d, &m))
        {
            if let (ModValue::Number(old_v), ModValue::Number(new_v)) = (&existing.value, &m.value)
                && new_v > old_v
            {
                *existing = m;
            }
            continue;
        }
        dest.push(m);
    }
}

pub(in crate::calc) fn decode_aura_entry(val: &ModValue) -> Option<(Mod, bool, bool)> {
    let ModValue::ListEntry(map) = val else {
        return None;
    };
    let only_allies = matches!(map.get("only_allies"), Some(ModValue::Bool(true)));
    let not_buff = matches!(map.get("not_buff"), Some(ModValue::Bool(true)));
    let ModValue::Text(json_str) = map.get("mod")? else {
        return None;
    };
    let mut inner: Mod = serde_json::from_str(json_str).ok()?;
    if let Some(scaled) = map.get("value")
        && matches!(inner.value, ModValue::Number(_))
    {
        inner.value = scaled.clone();
    }
    Some((inner, only_allies, not_buff))
}

/// Adds the `EnemyModifier` modifiers of the player to the enemy (`CalcPerform.lua`).
pub(super) fn apply_enemy_modifiers(env: &mut Env<'_>) {
    let cfg = EvalConfig::default();
    // Enemy conditions such as `Ignited` gate the modifiers, so the player store sees the enemy.
    let mut player = ModDB::with_parent(&env.db);
    player
        .state
        .actors
        .insert("enemy".to_owned(), &env.enemy_db);
    let mods: Vec<Mod> = player
        .list(&["EnemyModifier"], &cfg)
        .iter()
        .filter_map(|val| decode_aura_entry(val).map(|(m, _, _)| m))
        .collect();
    let effects: Vec<(f64, &str, &str)> = [
        ("CoveredInAshEffect", "FireDamageTaken", "Covered in Ash"),
        (
            "CoveredInFrostEffect",
            "ColdDamageTaken",
            "Covered in Frost",
        ),
    ]
    .into_iter()
    .map(|(effect, damage_taken, source)| {
        let effect = player.sum(ModType::Base, &[effect], &cfg);
        (effect, damage_taken, source)
    })
    .collect();
    for m in mods {
        env.enemy_db.add_mod(m);
    }
    for (effect, damage_taken, source) in effects {
        if effect > 0.0 {
            env.enemy_db.add_mod(
                Mod::number(damage_taken, ModType::Inc, effect.min(20.0)).with_source(source),
            );
        }
    }
    // Malediction makes the enemy deal less and take more damage (`CalcPerform.lua:973`).
    if env.enemy_db.flag(&["HasMalediction"], &cfg) {
        env.enemy_db
            .add_mod(Mod::number("DamageTaken", ModType::Inc, 10.0).with_source("Malediction"));
        env.enemy_db
            .add_mod(Mod::number("Damage", ModType::Inc, -10.0).with_source("Malediction"));
    }
}

/// Lowers enemy resistances by the strongest (most negative) exposure of each element
/// (`CalcPerform.lua:3739`).
pub(super) fn apply_exposures(env: &mut Env<'_>) {
    let cfg = EvalConfig::default();
    for element in ["Fire", "Cold", "Lightning"] {
        let hit_by = format!("HitBy{element}Damage");
        let removed = env.db.flag(&["ElementalEquilibrium"], &cfg)
            && env.enemy_db.get_condition(&hit_by, &cfg);
        let name = format!("{element}Exposure");
        let strongest = env
            .enemy_db
            .tabulate(Some(ModType::Base), &[&name], &cfg)
            .iter()
            .filter_map(|tab| tab.value.as_number())
            .reduce(f64::min);
        let Some(strongest) = strongest.filter(|_| !removed) else {
            continue;
        };
        let extra = env.db.sum(
            ModType::Base,
            &["ExtraExposure", &format!("Extra{element}Exposure")],
            &cfg,
        );
        let inc = env.db.sum(
            ModType::Inc,
            &["ExposureEffect", &format!("{element}ExposureEffect")],
            &cfg,
        );
        let mut value = strongest + extra;
        if inc != 0.0 {
            value *= 1.0 + inc / 100.0;
        }
        if let Some(floor) = env
            .db
            .override_val(&["ExposureMin"], &cfg)
            .and_then(|v| v.as_number())
        {
            value = value.min(floor);
        }
        env.enemy_db.add_mod(
            Mod::number(&format!("{element}Resist"), ModType::Base, value).with_source("Exposure"),
        );
        env.enemy_db
            .state
            .set_condition(&format!("Has{element}Exposure"), true);
        env.db.state.set_condition("AppliedExposureRecently", true);
    }
}

/// Sets the impale stacks on the enemy to the maximum when the config is blank, and caps them
/// at the maximum otherwise (`CalcPerform.lua:3483-3491`).
pub(super) fn normalize_impale_stacks(env: &mut Env<'_>) {
    let cfg = EvalConfig::default();
    let name = ["Multiplier:ImpaleStacks"];
    let extra_chance = env
        .db
        .sum(ModType::Base, &["ImpaleAdditionalDurationChance"], &cfg);
    let max = env.db.sum(ModType::Base, &["ImpaleStacksMax"], &cfg) * (1.0 + extra_chance / 100.0);
    let value = if env.enemy_db.has_mod(ModType::Base, &name, &cfg) {
        let configured = env.enemy_db.sum(ModType::Base, &name, &cfg);
        if configured <= max {
            return;
        }
        // `ModDB` cannot replace a modifier, so an offset brings the sum down to the maximum.
        max - configured
    } else {
        max
    };
    env.enemy_db.add_mod(
        Mod::number(name[0], ModType::Base, value)
            .with_source("Config")
            .with_tag(ModTag::condition("Combat")),
    );
}

/// Scale of buffs and auras on the player (`BuffEffectOnSelf`, `AuraEffectOnSelf`).
fn buff_effect_scale(env: &Env<'_>) -> f64 {
    let cfg = EvalConfig::default();
    let names = ["BuffEffectOnSelf", "AuraEffectOnSelf"];
    let inc = env.db.sum(ModType::Inc, &names, &cfg);
    ((1.0 + inc / 100.0) * env.db.more(&names, &cfg)).max(0.0)
}

/// Applies `ExtraAura` modifiers granted to the player and increments `BuffOnSelf`.
pub(super) fn apply_extra_auras(env: &mut Env<'_>) {
    let cfg = EvalConfig::default();
    let scale = buff_effect_scale(env);
    let mut added = Vec::new();
    let mut buff_count = 0.0;
    for val in env.db.list(&["ExtraAura"], &cfg) {
        let Some((mut inner, only_allies, not_buff)) = decode_aura_entry(&val) else {
            continue;
        };
        if only_allies {
            continue;
        }
        scale_mod_in_place(&mut inner, scale);
        added.push(inner);
        if !not_buff {
            buff_count += 1.0;
        }
    }
    for m in added {
        env.db.add_mod(m);
    }
    if buff_count > 0.0 {
        let prev = env
            .db
            .state
            .multipliers
            .get("BuffOnSelf")
            .copied()
            .unwrap_or(0.0);
        env.db.state.set_multiplier("BuffOnSelf", prev + buff_count);
    }
}

/// Collects `ExtraAuraEffect` modifiers that apply to an active aura matching `cfg`.
pub(super) fn extra_aura_effect_mods(env: &Env<'_>, cfg: &EvalConfig) -> Vec<Mod> {
    env.db
        .list(&["ExtraAuraEffect"], cfg)
        .iter()
        .filter_map(|val| decode_aura_entry(val).map(|(m, _, _)| m))
        .collect()
}

/// Selects active Guard skills (`Vaal Molten Shell` alone, else Vaal guards + one non-Vaal guard).
pub(super) fn select_guard_skills(order: &[String]) -> (Vec<String>, bool) {
    let mut selected: Vec<String> = Vec::new();
    let mut non_vaal = false;
    for name in order {
        if name == "Vaal Molten Shell" {
            return (vec![name.clone()], false);
        }
        if name.starts_with("Vaal") {
            selected.push(name.clone());
        } else if !non_vaal {
            selected.push(name.clone());
            non_vaal = true;
        }
    }
    (selected, non_vaal)
}
