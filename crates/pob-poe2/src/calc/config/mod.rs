//! Config set inputs (`ConfigOptions.lua` upstream): options, custom mods, charges, enemy
//! defaults, and common `PoE` 2 buff effects.

mod charges;
mod combat_buffs;
pub(super) mod condition_effects;
pub(super) mod curses;
pub(super) mod effects;
mod enemy;
pub(super) mod equipment;
mod flasks;
mod mageblood;
mod minions;
#[cfg(test)]
mod placeholder_tests;
mod self_slows;
pub(super) mod usage;
mod view;

use pob_core::mod_db::{EvalConfig, Mod, ModFlags, ModStore, ModTag, ModType, ModValue};
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::ConfigMods;

pub(super) use self::charges::calculate as calculate_charges;
pub(super) use self::enemy::abyssal_wasting;
pub(super) use self::enemy::exposure::{record_config_exposure_effect, record_exposure_effect};
pub(super) use self::enemy::modifiers::apply_enemy_modifiers;
pub(super) use self::enemy::{
    CurrentAilments, boss_skill, boss_tier, defense_level as enemy_defense_level, shock_stack_count,
};
pub(super) use self::minions::apply_minion_effects;
pub(in crate::calc) use self::view::ConfigView;
use super::setup::Env;

/// Normalizes legacy `enemyIsBoss` names (`ConfigTab.lua:892-894`).
fn normalize_boss_tier(raw: &str) -> &str {
    let trimmed = raw.trim();
    match trimmed.to_ascii_lowercase().as_str() {
        "none" => "None",
        "boss" | "uber atziri" => "Boss",
        "pinnacle" | "shaper" | "sirus" => "Pinnacle",
        "uber" => "Uber",
        _ => trimmed,
    }
}

/// Applies the config inputs (options, enemy defaults, and charges).
pub(super) fn apply_config(env: &mut Env, mods: &ConfigMods, constants: &Poe2Constants) {
    effects::apply(env, mods);
    enemy::apply_enemy_config(env, constants);
    charges::calculate_early(env);
}

/// Merges Mageblood, flask, and charm buffs before auras and Onslaught read their conditions
/// (`CalcPerform.lua:1861-1862`).
pub(super) fn apply_consumable_buffs(env: &mut Env) {
    env.loot_rarity_inc =
        env.with_enemy()
            .sum(ModType::Inc, &["LootRarity"], &EvalConfig::default());
    flasks::apply_alchemists_genius(env);
    mageblood::apply_mageblood(env);
    if !env.mode.combat() {
        return;
    }
    flasks::apply_active_flasks_buffs(env);
    flasks::apply_active_charms(env);
}

/// Applies buff and enemy debuff effects after passive, item, custom, and persistent skill mods.
pub(super) fn apply_buff_effects(env: &mut Env, skill_mods: &[Mod], skill_cfg: &EvalConfig) {
    if env.mode.combat() {
        apply_fortification(env);
        apply_onslaught(env);
        apply_unholy_might(env);
        combat_buffs::apply(env);
        apply_rage(env);
        flasks::apply_active_flasks_recovery(env);
    }
    enemy::apply_enemy_debuffs(env, skill_mods, skill_cfg);
}

/// Adds the modifiers that the user writes in the config.
pub(super) fn apply_custom_mods(env: &mut Env) {
    for (source, text) in env.config.custom_mods.clone() {
        for line in text
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with('#') && !line.starts_with('/'))
        {
            env.add_line(line, &source);
        }
    }
}

pub(super) fn has_condition(env: &Env, name: &str, cfg: &EvalConfig) -> bool {
    env.db.get_condition(name, cfg)
}

fn apply_onslaught(env: &mut Env) {
    let cfg = EvalConfig::default();
    if !(env.db.flag(&["Onslaught"], &cfg) || has_condition(env, "Onslaught", &cfg)) {
        return;
    }
    let effect_inc = env
        .db
        .sum(ModType::Inc, &["OnslaughtEffect", "BuffEffectOnSelf"], &cfg)
        / 100.0;
    let effect = (10.0 * (1.0 + effect_inc)).floor();
    env.db.add_list(&[
        Mod::number("Speed", ModType::Inc, 2.0 * effect)
            .with_source("Onslaught")
            .with_flags(ModFlags::ATTACK),
        Mod::number("Speed", ModType::Inc, 2.0 * effect)
            .with_source("Onslaught")
            .with_flags(ModFlags::CAST),
        Mod::number("WarcrySpeed", ModType::Inc, 2.0 * effect).with_source("Onslaught"),
        Mod::number("MovementSpeed", ModType::Inc, effect).with_source("Onslaught"),
    ]);
}

pub(super) fn apply_arcane_surge(env: &mut Env) {
    let cfg = EvalConfig::default();
    if !(has_condition(env, "ArcaneSurge", &cfg)
        || has_condition(env, "AffectedByArcaneSurge", &cfg))
    {
        return;
    }
    env.db.state.set_condition("AffectedByArcaneSurge", true);
    let effect = 1.0
        + env.db.sum(
            ModType::Inc,
            &["ArcaneSurgeEffect", "BuffEffectOnSelf"],
            &cfg,
        ) / 100.0;
    let regen_stat = if env.db.flag(&["ArcaneSurgeLifeRegen"], &cfg) {
        "LifeRegen"
    } else {
        "ManaRegen"
    };
    let regen_base = env
        .db
        .max_val(&["ArcaneSurgeManaRegen"], &cfg)
        .unwrap_or(20.0);
    let cast_base = env
        .db
        .max_val(&["ArcaneSurgeCastSpeed"], &cfg)
        .unwrap_or(15.0);
    env.db.add_list(&[
        Mod::number(regen_stat, ModType::More, regen_base * effect).with_source("Arcane Surge"),
        Mod::number("Speed", ModType::Inc, cast_base * effect)
            .with_source("Arcane Surge")
            .with_flags(ModFlags::CAST),
    ]);
    let spell_dmg = env.db.max_val(&["ArcaneSurgeDamage"], &cfg).unwrap_or(0.0);
    if spell_dmg != 0.0 {
        env.db.add_mod(
            Mod::number("Damage", ModType::More, spell_dmg * effect)
                .with_source("Arcane Surge")
                .with_flags(ModFlags::SPELL),
        );
    }
}

/// Adds the effects of Consecrated Ground. Upstream adds them before the buffs of the skills, so a
/// buff that changes the effect has no influence (`CalcPerform.lua:2061`).
pub(super) fn apply_consecrated_ground(env: &mut Env) {
    let cfg = EvalConfig::default();
    if !has_condition(env, "OnConsecratedGround", &cfg) {
        return;
    }
    let effect = 1.0 + env.db.sum(ModType::Inc, &["ConsecratedGroundEffect"], &cfg) / 100.0;
    env.db.add_list(&[
        Mod::number("LifeRegenPercent", ModType::Base, 5.0 * effect)
            .with_source("Consecrated Ground"),
        Mod::number("CurseEffectOnSelf", ModType::Inc, -50.0 * effect)
            .with_source("Consecrated Ground"),
    ]);
}

/// Fortification (`CalcPerform.lua:667-686`). A minimum Fortification, or the Fortification that
/// a party member shares, makes the actor Fortified. The stacks reduce the damage of hits.
pub(super) fn apply_fortification(env: &mut Env) {
    let cfg = EvalConfig::default();
    let parent = env
        .db
        .flag(&["YourFortifyEqualToParent"], &cfg)
        .then(|| env.db.state.actors.get("parent"))
        .flatten()
        .and_then(|parent| parent.state().stats.get("FortificationStacks").copied());
    let allied = parent
        .or_else(|| {
            env.party_member
                .shared_stat("PartyMemberFortifyEqualToYours", "FortificationStacks")
        })
        .unwrap_or_default();
    let min_sum = env.db.sum(ModType::Base, &["MinimumFortification"], &cfg);
    if min_sum > 0.0 || allied > 0.0 {
        env.db.state.set_condition("Fortified", true);
    }
    let fortified = env.db.flag(&["Fortified"], &cfg)
        || has_condition(env, "Fortified", &cfg)
        || env
            .db
            .sum(ModType::Base, &["Multiplier:Fortification"], &cfg)
            > 0.0;
    if !fortified {
        return;
    }
    let number = |env: &Env, name: &str| match env.db.override_val(&[name], &cfg) {
        Some(ModValue::Number(n)) => Some(n),
        _ => None,
    };
    let max_stacks = number(env, "MaximumFortification")
        .unwrap_or_else(|| env.db.sum(ModType::Base, &["MaximumFortification"], &cfg));
    let min_stacks = min_sum.min(max_stacks);
    let stacks = number(env, "FortificationStacks").unwrap_or(if allied > 0.0 {
        allied
    } else if min_stacks > 0.0 {
        min_stacks
    } else {
        max_stacks
    });
    env.db.state.set_stat("FortificationStacks", stacks);
    if !env.db.flag(&["Condition:NoFortificationMitigation"], &cfg) {
        let scale = 1.0 + env.db.sum(ModType::Inc, &["BuffEffectOnSelf"], &cfg) / 100.0;
        env.db.add_mod(
            Mod::number(
                "DamageTakenWhenHit",
                ModType::More,
                -(scale * stacks).floor(),
            )
            .with_source("Fortification"),
        );
    }
    if stacks >= max_stacks {
        env.db
            .add_mod(Mod::flag("Condition:HaveMaximumFortification"));
    }
    let buffs = env
        .db
        .state
        .multipliers
        .get("BuffOnSelf")
        .copied()
        .unwrap_or(0.0);
    env.db.state.set_multiplier("BuffOnSelf", buffs + 1.0);
}

fn apply_unholy_might(env: &mut Env) {
    let cfg = EvalConfig::default();
    if !(env.db.flag(&["UnholyMight"], &cfg) || has_condition(env, "UnholyMight", &cfg)) {
        return;
    }
    let effect = 1.0 + env.db.sum(ModType::Inc, &["BuffEffectOnSelf"], &cfg) / 100.0;
    let base = env.game_constants.unholy_might_base_magnitude / 100.0;
    env.db.add_list(&[
        Mod::number("Multiplier:UnholyMightMagnitude", ModType::Base, 100.0)
            .with_source("Unholy Might"),
        Mod::number("DamageGainAsChaos", ModType::Base, base * effect)
            .with_source("Unholy Might")
            .with_tag(ModTag::multiplier("UnholyMightMagnitude")),
    ]);
}

/// Copies mana regeneration modifiers before buffs are applied (`CalcPerform.lua:2026`). Flask
/// buffs come first (`:1858`).
pub(super) fn apply_mana_regen_to_rage(env: &mut Env) {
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

fn apply_rage(env: &mut Env) {
    let cfg = EvalConfig::default();
    let can_gain = has_condition(env, "CanGainRage", &cfg)
        || env.db.sum(ModType::Base, &["RageRegen"], &cfg) > 0.0;
    if !can_gain {
        return;
    }
    let max_stacks = env.db.sum(ModType::Base, &["MaximumRage"], &cfg)
        * (1.0 + env.db.sum(ModType::Inc, &["MaximumRage"], &cfg) / 100.0)
        * env.db.more(&["MaximumRage"], &cfg);
    let min_stacks = env
        .db
        .sum(ModType::Base, &["MinimumRage"], &cfg)
        .min(max_stacks);
    let config_rage = env.db.sum(ModType::Base, &["Multiplier:RageStack"], &cfg);
    let floor = if min_stacks > 0.0 { min_stacks } else { 0.0 };
    let stacks = config_rage.min(max_stacks).max(floor);
    let rage_effect = if let Some(ModValue::Number(n)) = env.db.override_val(&["RageEffect"], &cfg)
    {
        n
    } else {
        let mult = (1.0 + env.db.sum(ModType::Inc, &["RageEffect"], &cfg) / 100.0)
            * env.db.more(&["RageEffect"], &cfg);
        (stacks * mult).floor()
    };
    env.db.state.set_stat("MaximumRage", max_stacks);
    env.db.state.set_multiplier("Rage", stacks);
    env.db.state.set_multiplier("RageEffect", rage_effect);
    env.db.state.set_condition(
        "HaveMaximumRage",
        (stacks - max_stacks).abs() < f64::EPSILON && max_stacks > 0.0,
    );
    let flag = if has_condition(env, "RageSpellDamage", &cfg) {
        ModFlags::SPELL
    } else {
        ModFlags::ATTACK
    };
    env.db.add_mod(
        Mod::number("Damage", ModType::More, rage_effect)
            .with_source("Rage")
            .with_flags(flag),
    );
}
