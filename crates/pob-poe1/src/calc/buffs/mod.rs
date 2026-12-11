//! Gem effects: auras, reservation, `SkillStatMap` conversion, and flasks.

use std::collections::BTreeMap;

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModTag, ModType, ModValue};

use crate::calc::modlib::scale_mod_in_place;
use crate::calc::output::Poe1CalcOutput;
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

pub use supports::compatible_support_skill_ids;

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

/// The player store with the enemy, for tags that read enemy conditions such as `Ignited`.
fn player_store<'a>(env: &'a Env<'_>) -> ModDB<'a> {
    let mut player = ModDB::with_parent(&env.db);
    player
        .state
        .actors
        .insert("enemy".to_owned(), &env.enemy_db);
    player
}

/// Adds the `EnemyModifier` modifiers of the player to the enemy (`applyEnemyModifiers`). A
/// second call adds only the modifiers whose conditions were not met before.
pub(super) fn apply_enemy_modifiers(env: &mut Env<'_>) {
    let names = ["EnemyModifier"];
    let found = player_store(env).tabulate(Some(ModType::List), &names, &EvalConfig::default());
    let mut applied = env.applied_enemy_modifiers.clone();
    for entry in found {
        if let Some(at) = applied.iter().position(|m| *m == entry.source_mod) {
            applied.swap_remove(at);
        } else if let Some((m, _, _)) = decode_aura_entry(&entry.value) {
            env.enemy_db.add_mod(m);
            env.applied_enemy_modifiers.push(entry.source_mod);
        }
    }
}

/// Applies the effects on the enemy that depend on buffs and on the ailments of skills, in the
/// order of `CalcPerform.lua:3603-3775`.
pub(super) fn apply_enemy_effects(env: &mut Env<'_>, out: &mut Poe1CalcOutput) {
    if env.mode.combat() {
        apply_covered_effects(env);
    }
    apply_enemy_modifiers(env);
    enemy_ailments::apply(env, out);
    if env.mode.combat() {
        apply_malediction(env);
    }
    apply_exposures(env);
    named::consecrated_ground_on_enemy(env);
}

/// Applies the buff effects of a minion (`doActorMisc`).
pub(super) fn apply_minion_effects(env: &mut Env<'_>, out: &mut Poe1CalcOutput) {
    if env.mode.combat() {
        named::consecrated_ground_curse_effect(env);
    }
    named::apply_named_buffs(env, out);
    if env.mode.combat() {
        apply_covered_effects(env);
    }
    apply_enemy_modifiers(env);
}

/// Covered in Ash and Covered in Frost (`CalcPerform.lua:965-972`).
fn apply_covered_effects(env: &mut Env<'_>) {
    let cfg = EvalConfig::default();
    for (effect, damage_taken, source) in [
        ("CoveredInAshEffect", "FireDamageTaken", "Covered in Ash"),
        (
            "CoveredInFrostEffect",
            "ColdDamageTaken",
            "Covered in Frost",
        ),
    ] {
        let effect = player_store(env).sum(ModType::Base, &[effect], &cfg);
        if effect > 0.0 {
            env.enemy_db.add_mod(
                Mod::number(damage_taken, ModType::Inc, effect.min(20.0)).with_source(source),
            );
        }
    }
}

/// Malediction makes the enemy deal less and take more damage (`CalcPerform.lua:973`).
fn apply_malediction(env: &mut Env<'_>) {
    if env
        .enemy_db
        .flag(&["HasMalediction"], &EvalConfig::default())
    {
        env.enemy_db
            .add_mod(Mod::number("DamageTaken", ModType::Inc, 10.0).with_source("Malediction"));
        env.enemy_db
            .add_mod(Mod::number("Damage", ModType::Inc, -10.0).with_source("Malediction"));
    }
}

/// Lowers enemy resistances by the strongest (most negative) exposure of each element
/// (`CalcPerform.lua:3739`).
fn apply_exposures(env: &mut Env<'_>) {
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

/// Adds the configured impale stacks on the enemy, capped at the maximum, or the maximum when
/// the config is blank (`CalcPerform.lua:3483-3491`). The capped value replaces the configured
/// value, like `ReplaceMod`, so a huge configured count cannot cancel the cap.
pub(super) fn normalize_impale_stacks(env: &mut Env<'_>) {
    let cfg = EvalConfig::default();
    let extra_chance = env
        .db
        .sum(ModType::Base, &["ImpaleAdditionalDurationChance"], &cfg);
    let max = env.db.sum(ModType::Base, &["ImpaleStacksMax"], &cfg) * (1.0 + extra_chance / 100.0);
    let stacks = env
        .config
        .number("multiplierImpalesOnEnemy")
        .map_or(max, |configured| configured.min(max));
    env.enemy_db.add_mod(
        Mod::number("Multiplier:ImpaleStacks", ModType::Base, stacks)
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
